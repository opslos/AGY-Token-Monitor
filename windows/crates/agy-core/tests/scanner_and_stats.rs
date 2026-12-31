use agy_core::{
    AppLanguage, ChartMode, MenuBarDisplayMode, MenuBarScope, MenuBarSummary, MetricMode,
    ModelNameMapper, ModelStat, ResolvedLanguage, SQLiteStore, TimeRange, TokenFormatter,
    TranscriptScanner, UnitMode, UsageCoordinator,
};
use chrono::{DateTime, Duration, Local, NaiveDate, TimeZone, Utc};
use serde::Deserialize;
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(1);

struct TempWorkspace {
    root: PathBuf,
    brain_root: PathBuf,
    db_path: PathBuf,
}

impl TempWorkspace {
    fn new(tag: &str) -> Self {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let root = std::env::temp_dir().join(format!("agy-core-tests-{pid}-{id}-{tag}"));
        let _ = fs::remove_dir_all(&root);
        let brain_root = root.join("brain");
        fs::create_dir_all(&brain_root).expect("create temp brain_root");
        let db_path = root.join("cache.sqlite");
        Self {
            root,
            brain_root,
            db_path,
        }
    }

    fn make_transcript_path(&self, conversation_id: &str, filename: &str) -> PathBuf {
        let logs_dir = self
            .brain_root
            .join(conversation_id)
            .join(".system_generated")
            .join("logs");
        fs::create_dir_all(&logs_dir).expect("create logs dir");
        logs_dir.join(filename)
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn local_date(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> DateTime<Local> {
    let naive = NaiveDate::from_ymd_opt(year, month, day)
        .unwrap()
        .and_hms_opt(hour, minute, second)
        .unwrap();
    Local
        .from_local_datetime(&naive)
        .earliest()
        .expect("valid local datetime")
}

fn utc_iso8601(dt: DateTime<Local>, fractional_seconds: bool) -> String {
    let utc: DateTime<Utc> = dt.with_timezone(&Utc);
    if fractional_seconds {
        utc.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
    } else {
        utc.format("%Y-%m-%dT%H:%M:%SZ").to_string()
    }
}

#[allow(clippy::too_many_arguments)]
fn make_token_line(
    step_index: usize,
    created_at: DateTime<Local>,
    model: &str,
    input: i64,
    cache_read: i64,
    output: i64,
    fractional_seconds: bool,
    extra_payload_length: usize,
) -> String {
    let ts = utc_iso8601(created_at, fractional_seconds);
    let thinking_field = if extra_payload_length > 0 {
        format!(",\"thinking\":\"{}\"", "x".repeat(extra_payload_length))
    } else {
        String::new()
    };
    format!(
        "{{\"step_index\":{step_index},\"source\":\"MODEL\",\"type\":\"PLANNER_RESPONSE\",\"status\":\"DONE\",\"created_at\":\"{ts}\",\"model\":\"{model}\",\"input_tokens\":{input},\"cache_read_tokens\":{cache_read},\"output_tokens\":{output}{thinking_field}}}\n"
    )
}

fn make_generic_line(step_index: usize, created_at: DateTime<Local>, payload_length: usize) -> String {
    let ts = utc_iso8601(created_at, false);
    let content = "A".repeat(payload_length);
    format!(
        "{{\"step_index\":{step_index},\"source\":\"MODEL\",\"type\":\"GENERIC\",\"status\":\"DONE\",\"created_at\":\"{ts}\",\"content\":\"{content}\"}}\n"
    )
}

// MARK: - (a) Streaming 64KB Chunk Boundary & Incremental Append

#[test]
fn streaming_64kb_chunk_boundary_and_incremental_scan() {
    let ws = TempWorkspace::new("chunk64k");
    let base_date = local_date(2026, 12, 29, 10, 0, 0);
    let transcript_path = ws.make_transcript_path("conv-chunk-64k", "transcript.jsonl");
    let full_transcript_path = ws.make_transcript_path("conv-chunk-64k", "transcript_full.jsonl");

    // transcript_full.jsonl MUST be ignored by the scanner
    let ignored_line = make_token_line(
        999,
        base_date,
        "gemini-4-neon-high",
        9_999_999,
        9_999_999,
        9_999_999,
        false,
        0,
    );
    fs::write(&full_transcript_path, ignored_line.as_bytes()).unwrap();

    let mut content: Vec<u8> = Vec::new();

    // Turn 1: near beginning of file
    let line1 = make_token_line(1, base_date, "gemini-4-neon-high", 1_200, 8_800, 350, false, 0);
    content.extend_from_slice(line1.as_bytes());

    // Pad with GENERIC tool output so Turn 2 strictly straddles the 65536-byte chunk boundary
    let target_before_64k = 65_500usize;
    let filler_needed = target_before_64k.saturating_sub(content.len() + 120);
    let filler1 = make_generic_line(2, base_date, filler_needed);
    content.extend_from_slice(filler1.as_bytes());

    let line2_start = content.len();
    let line2 = make_token_line(
        3,
        base_date + Duration::seconds(60),
        "gemini-4-carbon-high",
        2_500,
        40_000,
        620,
        true,
        0,
    );
    content.extend_from_slice(line2.as_bytes());
    let line2_end = content.len();

    assert!(line2_start < 65_536);
    assert!(line2_end > 65_536);

    // Single huge GENERIC line > 70KB (spans multiple 64KB reads)
    let huge_generic = make_generic_line(4, base_date + Duration::seconds(120), 70_000);
    content.extend_from_slice(huge_generic.as_bytes());

    // Pad up to just past 192KB so line 3 straddles 196608 = 3 * 65536
    let target_before_192k = 196_570usize;
    let filler2_needed = target_before_192k.saturating_sub(content.len() + 120);
    let filler2 = make_generic_line(5, base_date + Duration::seconds(180), filler2_needed);
    content.extend_from_slice(filler2.as_bytes());

    let line3_start = content.len();
    let line3 = make_token_line(
        6,
        base_date + Duration::seconds(240),
        "gemini-4-neon-high",
        3_300,
        51_200,
        1_030,
        false,
        256,
    );
    content.extend_from_slice(line3.as_bytes());
    let line3_end = content.len();

    assert!(line3_start < 196_608);
    assert!(line3_end > 196_608);
    assert!(content.len() > 150_000);

    fs::write(&transcript_path, &content).unwrap();

    let coordinator = UsageCoordinator::new(Some(ws.brain_root.clone()), Some(ws.db_path.clone()));
    let _ = coordinator.trigger_sync(false);

    let store = SQLiteStore::open(&ws.db_path).unwrap();
    let snap1 = store.fetch_snapshot_at(TimeRange::All, base_date + Duration::seconds(3600));

    assert_eq!(snap1.totals.calls, 3);
    assert_eq!(snap1.totals.conversations, 1);
    assert_eq!(snap1.totals.input_tokens, 1_200 + 2_500 + 3_300);
    assert_eq!(snap1.totals.cache_read_tokens, 8_800 + 40_000 + 51_200);
    assert_eq!(snap1.totals.output_tokens, 350 + 620 + 1_030);

    let transcript_key = transcript_path.to_string_lossy().into_owned();
    let states1 = store.load_file_states().unwrap();
    let initial_state = states1.get(&transcript_key).expect("indexed file state");
    assert_eq!(initial_state.last_offset, content.len() as i64);

    // Incremental append: append 1 GENERIC line + 1 token line without double counting prior bytes
    let appended_generic = make_generic_line(7, base_date + Duration::seconds(300), 4_096);
    let appended_token = make_token_line(
        8,
        base_date + Duration::seconds(360),
        "gemini-4-carbon-high",
        500,
        10_000,
        200,
        false,
        0,
    );
    let mut appended_bytes = Vec::new();
    appended_bytes.extend_from_slice(appended_generic.as_bytes());
    appended_bytes.extend_from_slice(appended_token.as_bytes());

    {
        let mut f = OpenOptions::new().append(true).open(&transcript_path).unwrap();
        f.write_all(&appended_bytes).unwrap();
        f.flush().unwrap();
    }

    let _ = coordinator.trigger_sync(false);
    let snap2 = store.fetch_snapshot_at(TimeRange::All, base_date + Duration::seconds(3600));

    assert_eq!(snap2.totals.calls, 4);
    assert_eq!(snap2.totals.input_tokens, 7_000 + 500);
    assert_eq!(snap2.totals.cache_read_tokens, 100_000 + 10_000);
    assert_eq!(snap2.totals.output_tokens, 2_000 + 200);

    let states2 = store.load_file_states().unwrap();
    let appended_state = states2.get(&transcript_key).expect("updated file state");
    assert_eq!(
        appended_state.last_offset,
        (content.len() + appended_bytes.len()) as i64
    );

    // Idempotent no-change sync must not double count
    let _ = coordinator.trigger_sync(false);
    let snap3 = store.fetch_snapshot_at(TimeRange::All, base_date + Duration::seconds(3600));
    assert_eq!(snap3.totals, snap2.totals);
}

// MARK: - (b) Truncation / Rewrite & Deletion Handling

#[test]
fn truncation_rewrite_and_deletion_handling() {
    let ws = TempWorkspace::new("truncate");
    let base_date = local_date(2026, 12, 29, 11, 15, 0);
    let transcript_path = ws.make_transcript_path("conv-truncate", "transcript.jsonl");
    let transcript_key = transcript_path.to_string_lossy().into_owned();

    let mut initial_data = Vec::new();
    initial_data.extend_from_slice(make_generic_line(1, base_date, 80_000).as_bytes());
    initial_data.extend_from_slice(
        make_token_line(2, base_date, "gemini-4-neon-high", 5_000, 20_000, 1_000, false, 0)
            .as_bytes(),
    );
    fs::write(&transcript_path, &initial_data).unwrap();

    let coordinator = UsageCoordinator::new(Some(ws.brain_root.clone()), Some(ws.db_path.clone()));
    let _ = coordinator.trigger_sync(false);

    let store = SQLiteStore::open(&ws.db_path).unwrap();
    let before_truncate = store.fetch_snapshot_at(TimeRange::All, base_date + Duration::seconds(600));
    assert_eq!(before_truncate.totals.calls, 1);
    assert_eq!(before_truncate.totals.input_tokens, 5_000);

    // Rewrite / shrink file to a much smaller size (< previous last_offset)
    let rewritten_line = make_token_line(
        1,
        base_date + Duration::seconds(120),
        "gemini-4-neon-high",
        777,
        2_222,
        111,
        false,
        0,
    );
    let rewritten_data = rewritten_line.as_bytes();
    assert!(rewritten_data.len() < initial_data.len());
    fs::write(&transcript_path, rewritten_data).unwrap();

    let _ = coordinator.trigger_sync(false);
    let after_rewrite = store.fetch_snapshot_at(TimeRange::All, base_date + Duration::seconds(600));

    assert_eq!(after_rewrite.totals.calls, 1);
    assert_eq!(after_rewrite.totals.input_tokens, 777);
    assert_eq!(after_rewrite.totals.cache_read_tokens, 2_222);
    assert_eq!(after_rewrite.totals.output_tokens, 111);

    let states = store.load_file_states().unwrap();
    if let Some(state) = states.get(&transcript_key) {
        assert!(state.last_offset >= 0);
        assert_eq!(state.last_offset, rewritten_data.len() as i64);
    }

    // Truncate completely to 0 bytes and verify graceful no-crash scan
    fs::write(&transcript_path, b"").unwrap();
    let _ = coordinator.trigger_sync(false);
    let after_empty = store.fetch_snapshot_at(TimeRange::All, base_date + Duration::seconds(600));
    assert_eq!(after_empty.totals.calls, 0);
    assert_eq!(after_empty.totals.input_tokens, 0);
    if let Some(state) = store.load_file_states().unwrap().get(&transcript_key) {
        assert_eq!(state.last_offset, 0);
    }

    // Re-populate then delete transcript to confirm deletion triggers full rebuild
    fs::write(&transcript_path, rewritten_data).unwrap();
    let _ = coordinator.trigger_sync(false);
    assert_eq!(
        store
            .fetch_snapshot_at(TimeRange::All, base_date + Duration::seconds(600))
            .totals
            .calls,
        1
    );

    fs::remove_file(&transcript_path).unwrap();
    let _ = coordinator.trigger_sync(false);
    let after_delete = store.fetch_snapshot_at(TimeRange::All, base_date + Duration::seconds(600));
    assert_eq!(after_delete.totals.calls, 0);
    assert_eq!(after_delete.indexed_conversation_count, 0);
}

// MARK: - (c) Dual Metric Semantics

#[test]
fn dual_metric_semantics() {
    let ws = TempWorkspace::new("metrics");
    let base_date = local_date(2026, 12, 29, 12, 0, 0);
    let transcript_path = ws.make_transcript_path("conv-metrics", "transcript.jsonl");

    let input: i64 = 30_000_000;
    let cache_read: i64 = 308_000_000;
    let output: i64 = 4_000_000;

    let line = make_token_line(
        1,
        base_date,
        "gemini-4-neon-high",
        input,
        cache_read,
        output,
        false,
        0,
    );
    fs::write(&transcript_path, line.as_bytes()).unwrap();

    let coordinator = UsageCoordinator::new(Some(ws.brain_root.clone()), Some(ws.db_path.clone()));
    let _ = coordinator.trigger_sync(false);

    let store = SQLiteStore::open(&ws.db_path).unwrap();
    let snapshot = store.fetch_snapshot_at(TimeRange::Today, base_date + Duration::seconds(600));

    let totals = snapshot.totals;
    assert_eq!(totals.input_tokens, input);
    assert_eq!(totals.cache_read_tokens, cache_read);
    assert_eq!(totals.output_tokens, output);
    assert_eq!(totals.total_with_cache(), input + cache_read + output);
    assert_eq!(totals.net_total(), input + output);
    assert_eq!(totals.value_for(MetricMode::WithCache), 342_000_000);
    assert_eq!(totals.value_for(MetricMode::NetOnly), 34_000_000);

    let expected_hit_rate = cache_read as f64 / (input + cache_read) as f64;
    assert!((totals.cache_hit_rate() - expected_hit_rate).abs() < 1e-9);

    let active_point = snapshot
        .trend
        .iter()
        .find(|p| p.label == "12:00")
        .expect("12:00 trend point");
    assert_eq!(active_point.total_with_cache(), input + cache_read + output);
    assert_eq!(active_point.net_total(), input + output);
    assert_eq!(active_point.value_for(MetricMode::WithCache), 342_000_000);
    assert_eq!(active_point.value_for(MetricMode::NetOnly), 34_000_000);

    let model = snapshot.models.first().expect("model stat");
    assert_eq!(model.total_with_cache(), input + cache_read + output);
    assert_eq!(model.net_total(), input + output);
    assert_eq!(model.value_for(MetricMode::WithCache), 342_000_000);
    assert_eq!(model.value_for(MetricMode::NetOnly), 34_000_000);

    // Empty DB / zero tokens must yield 0.0 cache_hit_rate (never NaN/Inf)
    store.reset_all().unwrap();
    let empty_snapshot = store.fetch_snapshot_at(TimeRange::Today, base_date);
    assert_eq!(empty_snapshot.totals.total_with_cache(), 0);
    assert_eq!(empty_snapshot.totals.net_total(), 0);
    assert_eq!(empty_snapshot.totals.cache_hit_rate(), 0.0);
    assert!(!empty_snapshot.totals.cache_hit_rate().is_nan());
}

// MARK: - (d) CRITICAL Today X-Axis Boundary Test

#[test]
fn today_x_axis_strictly_ends_at_current_hour() {
    let ws = TempWorkspace::new("today-axis");

    let t00 = local_date(2026, 12, 29, 0, 3, 0);
    let t09 = local_date(2026, 12, 29, 9, 20, 0);
    let t15 = local_date(2026, 12, 29, 15, 10, 0);

    let transcript_path = ws.make_transcript_path("conv-today-axis", "transcript.jsonl");
    let payload = [
        make_token_line(1, t00, "gemini-4-neon-high", 100, 900, 50, false, 0),
        make_token_line(2, t09, "gemini-4-neon-high", 200, 1_800, 100, false, 0),
        make_token_line(3, t15, "gemini-4-neon-high", 300, 2_700, 150, false, 0),
    ]
    .concat();
    fs::write(&transcript_path, payload.as_bytes()).unwrap();

    let coordinator = UsageCoordinator::new(Some(ws.brain_root.clone()), Some(ws.db_path.clone()));
    let _ = coordinator.trigger_sync(false);

    let store = SQLiteStore::open(&ws.db_path).unwrap();

    // 1) Fixed afternoon time: 2026-12-29 15:42:00 local -> MUST have exactly 16 buckets (00:00..15:00)
    let afternoon_now = local_date(2026, 12, 29, 15, 42, 0);
    let afternoon_snap = store.fetch_snapshot_at(TimeRange::Today, afternoon_now);

    assert_eq!(afternoon_snap.trend.len(), 16);
    assert_eq!(afternoon_snap.trend.first().unwrap().label, "00:00");
    assert_eq!(afternoon_snap.trend.last().unwrap().label, "15:00");
    assert_eq!(afternoon_snap.today_end_hour_label, "00:00 – 15:00");

    let expected_labels: Vec<String> = (0..=15).map(|h| format!("{h:02}:00")).collect();
    let actual_labels: Vec<String> = afternoon_snap.trend.iter().map(|p| p.label.clone()).collect();
    assert_eq!(actual_labels, expected_labels);

    // Strictly assert NO future hours exist (16:00..23:00)
    let future_labels: HashSet<String> = (16..=23).map(|h| format!("{h:02}:00")).collect();
    for point in &afternoon_snap.trend {
        assert!(!future_labels.contains(&point.label));
    }

    // Verify zero-filled gap hours and exact populated hours
    assert_eq!(afternoon_snap.trend[0].total_with_cache(), 1_050);
    assert_eq!(afternoon_snap.trend[1].total_with_cache(), 0);
    assert_eq!(afternoon_snap.trend[9].total_with_cache(), 2_100);
    assert_eq!(afternoon_snap.trend[14].total_with_cache(), 0);
    assert_eq!(afternoon_snap.trend[15].total_with_cache(), 3_150);

    // 2) Midnight boundary: 2026-12-29 00:05:00 local -> MUST have exactly 1 bucket ("00:00")
    let midnight_now = local_date(2026, 12, 29, 0, 5, 0);
    let midnight_snap = store.fetch_snapshot_at(TimeRange::Today, midnight_now);

    assert_eq!(midnight_snap.trend.len(), 1);
    assert_eq!(midnight_snap.trend.first().unwrap().label, "00:00");
    assert_eq!(midnight_snap.today_end_hour_label, "00:00 – 00:00");

    // 3) Calendar day ranges (Days7 -> 7 points, Days30 -> 30 points)
    let days7_snap = store.fetch_snapshot_at(TimeRange::Days7, afternoon_now);
    assert_eq!(days7_snap.trend.len(), 7);

    let days30_snap = store.fetch_snapshot_at(TimeRange::Days30, afternoon_now);
    assert_eq!(days30_snap.trend.len(), 30);
}

// MARK: - (e) Model Name Mapper & Token Formatter

#[test]
fn model_name_mapper_and_token_formatter() {
    assert_eq!(
        ModelNameMapper::display_name("gemini-4-neon-high"),
        "Gemini 4 Neon (High)"
    );
    assert_eq!(
        ModelNameMapper::display_name("gemini-4-carbon-high"),
        "Gemini 4 Carbon (High)"
    );
    assert_eq!(
        ModelNameMapper::display_name("gemini-4-hydrogen-medium"),
        "Gemini 4 Hydrogen (Medium)"
    );
    assert_eq!(ModelNameMapper::display_name("unknown"), "未标记模型");
    assert_eq!(ModelNameMapper::display_name("  "), "未标记模型");
    assert!(!ModelNameMapper::display_name("custom-model-v1").is_empty());
    assert_eq!(ModelNameMapper::display_name("gpt-5-preview"), "GPT 5 (Preview)");

    // UnitMode::Yi
    assert_eq!(TokenFormatter::format(342_000_000, UnitMode::Yi, false), "3.42亿");

    // UnitMode::Million
    assert_eq!(
        TokenFormatter::format(34_500_000, UnitMode::Million, false),
        "34.50M"
    );
    assert_eq!(
        TokenFormatter::format(1_250_000_000, UnitMode::Million, true),
        "1250M"
    );
    assert_eq!(
        TokenFormatter::format(1_250_000_000, UnitMode::Million, false),
        "1250.0M"
    );

    // UnitMode::Auto
    assert_eq!(
        TokenFormatter::format(250_000_000, UnitMode::Auto, false),
        "2.50亿"
    );
    assert_eq!(
        TokenFormatter::format(12_500_000, UnitMode::Auto, false),
        "12.50M"
    );
    assert_eq!(TokenFormatter::format(512, UnitMode::Auto, false), "512");
    assert_eq!(TokenFormatter::format(12_340, UnitMode::Auto, false), "12.3K");
    assert_eq!(TokenFormatter::format(12_340, UnitMode::Auto, true), "12K");

    // UnitMode::Exact
    assert_eq!(
        TokenFormatter::format(1_234_567, UnitMode::Exact, false),
        "1,234,567"
    );

    // Bytes & Percent formatters
    assert_eq!(TokenFormatter::format_bytes(1_536 * 1024), "1.50 MB");
    assert_eq!(TokenFormatter::format_percent(0.912), "91.2%");

    // MenuBarSummary formatting parity
    let summary = MenuBarSummary {
        today_with_cache: 342_000_000,
        today_net: 33_000_000,
        today_input: 30_000_000,
        today_output: 4_000_000,
        ..MenuBarSummary::EMPTY
    };
    assert_eq!(
        summary.format_display_text(
            MenuBarScope::TodayWithCache,
            MenuBarDisplayMode::Minimal,
            UnitMode::Yi
        ),
        "3.42亿"
    );
    assert_eq!(
        summary.format_display_text(
            MenuBarScope::TodayWithCache,
            MenuBarDisplayMode::Net,
            UnitMode::Yi
        ),
        "净 0.33亿"
    );
    assert_eq!(
        summary.format_display_text(
            MenuBarScope::TodayWithCache,
            MenuBarDisplayMode::Dual,
            UnitMode::Yi
        ),
        "入0.30亿·出0.04亿"
    );
}

// MARK: - Additional Edge Cases & Golden Fixture

#[derive(Deserialize)]
struct ExpectedModel {
    id: String,
    display_name: String,
    calls: i64,
    input_tokens: i64,
    cache_read_tokens: i64,
    output_tokens: i64,
    total_with_cache: i64,
    net_total: i64,
}

#[derive(Deserialize)]
struct ExpectedFixture {
    calls: i64,
    conversations: usize,
    input_tokens: i64,
    cache_read_tokens: i64,
    output_tokens: i64,
    total_with_cache: i64,
    net_total: i64,
    cache_hit_rate: f64,
    models: Vec<ExpectedModel>,
}

#[test]
fn shared_golden_fixture_matches_expected_totals() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixtures_dir = manifest_dir
        .join("..")
        .join("..")
        .join("..")
        .join("shared")
        .join("fixtures");
    let sample_jsonl = fixtures_dir.join("sample_transcript.jsonl");
    let expected_json = fixtures_dir.join("sample_expected.json");

    let expected: ExpectedFixture =
        serde_json::from_str(&fs::read_to_string(&expected_json).expect("read sample_expected.json"))
            .expect("parse sample_expected.json");

    let ws = TempWorkspace::new("golden");
    let dest = ws.make_transcript_path("conv-golden", "transcript.jsonl");
    fs::copy(&sample_jsonl, &dest).expect("copy golden fixture");

    let coordinator = UsageCoordinator::new(Some(ws.brain_root.clone()), Some(ws.db_path.clone()));
    let _ = coordinator.trigger_sync(false);

    let store = SQLiteStore::open(&ws.db_path).unwrap();
    let snap = store.fetch_snapshot_at(TimeRange::All, local_date(2026, 12, 30, 12, 0, 0));

    assert_eq!(snap.totals.calls, expected.calls);
    assert_eq!(snap.totals.conversations, expected.conversations);
    assert_eq!(snap.totals.input_tokens, expected.input_tokens);
    assert_eq!(snap.totals.cache_read_tokens, expected.cache_read_tokens);
    assert_eq!(snap.totals.output_tokens, expected.output_tokens);
    assert_eq!(snap.totals.total_with_cache(), expected.total_with_cache);
    assert_eq!(snap.totals.net_total(), expected.net_total);
    assert!((snap.totals.cache_hit_rate() - expected.cache_hit_rate).abs() < 1e-9);

    assert_eq!(snap.models.len(), expected.models.len());
    for (actual, exp) in snap.models.iter().zip(expected.models.iter()) {
        assert_eq!(actual.id, exp.id);
        assert_eq!(actual.display_name, exp.display_name);
        assert_eq!(actual.calls, exp.calls);
        assert_eq!(actual.input_tokens, exp.input_tokens);
        assert_eq!(actual.cache_read_tokens, exp.cache_read_tokens);
        assert_eq!(actual.output_tokens, exp.output_tokens);
        assert_eq!(actual.total_with_cache(), exp.total_with_cache);
        assert_eq!(actual.net_total(), exp.net_total);
    }
}

#[test]
fn incomplete_eof_json_line_is_deferred_until_complete() {
    let ws = TempWorkspace::new("incomplete-eof");
    let base_date = local_date(2026, 12, 29, 14, 0, 0);
    let transcript_path = ws.make_transcript_path("conv-eof", "transcript.jsonl");

    let line1 = make_token_line(1, base_date, "gemini-4-neon-high", 100, 900, 50, false, 0);
    let line2_full = make_token_line(2, base_date, "gemini-4-neon-high", 200, 1800, 75, false, 0);
    let split_at = line2_full.len() / 2;
    let (line2_part1, line2_part2) = line2_full.split_at(split_at);

    let mut initial = Vec::new();
    initial.extend_from_slice(line1.as_bytes());
    initial.extend_from_slice(line2_part1.as_bytes());
    fs::write(&transcript_path, &initial).unwrap();

    let coordinator = UsageCoordinator::new(Some(ws.brain_root.clone()), Some(ws.db_path.clone()));
    let _ = coordinator.trigger_sync(false);

    let store = SQLiteStore::open(&ws.db_path).unwrap();
    let snap1 = store.fetch_snapshot_at(TimeRange::All, base_date + Duration::seconds(60));
    assert_eq!(snap1.totals.calls, 1);
    assert_eq!(snap1.totals.input_tokens, 100);

    let state1 = store
        .load_file_states()
        .unwrap()
        .get(&transcript_path.to_string_lossy().into_owned())
        .cloned()
        .unwrap();
    assert_eq!(state1.last_offset, line1.len() as i64);

    // Finish flushing line 2
    {
        let mut f = OpenOptions::new().append(true).open(&transcript_path).unwrap();
        f.write_all(line2_part2.as_bytes()).unwrap();
        f.flush().unwrap();
    }

    let _ = coordinator.trigger_sync(false);
    let snap2 = store.fetch_snapshot_at(TimeRange::All, base_date + Duration::seconds(60));
    assert_eq!(snap2.totals.calls, 2);
    assert_eq!(snap2.totals.input_tokens, 300);
    assert_eq!(snap2.totals.cache_read_tokens, 2700);
    assert_eq!(snap2.totals.output_tokens, 125);
}

#[test]
fn iso8601_parser_and_csv_export_and_sqlite_pragmas() {
    // ISO8601 zero-alloc parser verification
    assert_eq!(
        TranscriptScanner::parse_iso8601_epoch_seconds(b"1970-01-01T00:00:00Z"),
        Some(0)
    );
    assert_eq!(
        TranscriptScanner::parse_iso8601_epoch_seconds(b"2026-12-29T01:05:12.345Z"),
        Some(1_798_506_312)
    );
    assert_eq!(
        TranscriptScanner::parse_iso8601_epoch_seconds(b"2026-12-29T09:05:12+08:00"),
        Some(1_798_506_312)
    );

    // CSV header + BOM verification
    let ws = TempWorkspace::new("csv-pragma");
    let now = local_date(2026, 12, 29, 10, 30, 0);
    let store = SQLiteStore::open(&ws.db_path).unwrap();

    let csv = store.export_csv_at(TimeRange::Today, MetricMode::WithCache, now);
    assert!(csv.starts_with("时间,调用次数,新增输入,缓存读取,模型输出,净消耗,含缓存总计,当前口径(含缓存)\n"));
    let csv_bom = store.export_csv_with_bom_at(TimeRange::Today, MetricMode::NetOnly, now);
    assert!(csv_bom.starts_with('\u{FEFF}'));
    assert!(csv_bom.contains("当前口径(仅净消耗)"));

    // Verify SQLite WAL mode, PRAGMAs, and tables exist
    let conn = rusqlite::Connection::open(&ws.db_path).unwrap();
    let journal_mode: String = conn
        .query_row("PRAGMA journal_mode;", [], |r| r.get(0))
        .unwrap();
    assert_eq!(journal_mode.to_ascii_lowercase(), "wal");

    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name;")
        .unwrap();
    let tables: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(tables, vec!["conv_hourly", "file_state", "models", "usage_hourly"]);
}

#[test]
fn coordinator_start_stop_and_watcher_wake_trigger() {
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration as StdDuration;

    let ws = TempWorkspace::new("coord-watch");
    let base_date = local_date(2026, 12, 29, 10, 0, 0);
    let transcript_path = ws.make_transcript_path("conv-watch", "transcript.jsonl");
    fs::write(
        &transcript_path,
        make_token_line(1, base_date, "gemini-4-neon-high", 1000, 9000, 250, false, 0).as_bytes(),
    )
    .unwrap();

    let coordinator = UsageCoordinator::new(Some(ws.brain_root.clone()), Some(ws.db_path.clone()));
    assert_eq!(coordinator.brain_root_path(), ws.brain_root.as_path());

    let notified = Arc::new((Mutex::new(Vec::<MenuBarSummary>::new()), Condvar::new()));
    let notified_cb = Arc::clone(&notified);
    coordinator.start(move |summary| {
        let (lock, cvar) = &*notified_cb;
        let mut guard = lock.lock().unwrap();
        guard.push(summary);
        cvar.notify_all();
    });

    // Wait for initial sync notification
    {
        let (lock, cvar) = &*notified;
        let guard = lock.lock().unwrap();
        let (guard, _) = cvar
            .wait_timeout_while(guard, StdDuration::from_secs(5), |v| v.is_empty())
            .unwrap();
        assert!(!guard.is_empty());
        assert_eq!(guard[0].indexed_conversations, 1);
    }

    // Trigger manual wake and verify callback fires again
    coordinator.notify_wake();
    {
        let (lock, cvar) = &*notified;
        let guard = lock.lock().unwrap();
        let (guard, _) = cvar
            .wait_timeout_while(guard, StdDuration::from_secs(5), |v| v.len() < 2)
            .unwrap();
        assert!(guard.len() >= 2);
    }

    let snap = coordinator.load_snapshot(TimeRange::All);
    assert_eq!(snap.totals.calls, 1);
    assert_eq!(snap.totals.total_with_cache(), 10_250);

    let csv = coordinator.export_csv(TimeRange::All, MetricMode::WithCache);
    assert!(csv.contains("10250"));

    let csv_en = coordinator.export_csv_localized(
        TimeRange::All,
        MetricMode::NetOnly,
        ResolvedLanguage::EnUs,
    );
    assert!(csv_en.starts_with(
        "Time,Calls,New Input,Cache Read,Output,Net Total,Total (w/ Cache),Active Metric (Net Only)\n"
    ));
    assert!(csv_en.contains("1250"));

    coordinator.stop();
}

// MARK: - Bilingual i18n Tests

#[test]
fn app_language_serde_defaults_and_win32_langid_resolution() {
    assert_eq!(AppLanguage::default(), AppLanguage::Auto);
    assert_eq!(serde_json::to_string(&AppLanguage::Auto).unwrap(), "\"auto\"");
    assert_eq!(serde_json::to_string(&AppLanguage::ZhCn).unwrap(), "\"zh-CN\"");
    assert_eq!(serde_json::to_string(&AppLanguage::EnUs).unwrap(), "\"en-US\"");

    assert_eq!(
        serde_json::from_str::<AppLanguage>("\"auto\"").unwrap(),
        AppLanguage::Auto
    );
    assert_eq!(
        serde_json::from_str::<AppLanguage>("\"zh-CN\"").unwrap(),
        AppLanguage::ZhCn
    );
    assert_eq!(
        serde_json::from_str::<AppLanguage>("\"en-US\"").unwrap(),
        AppLanguage::EnUs
    );

    // Backwards-compatible default when field is missing in JSON
    #[derive(Deserialize)]
    struct DummyPrefs {
        #[serde(default)]
        language: AppLanguage,
    }
    let parsed: DummyPrefs = serde_json::from_str("{}").unwrap();
    assert_eq!(parsed.language, AppLanguage::Auto);

    // FromStr CLI & label parsing
    assert_eq!("en".parse::<AppLanguage>().unwrap(), AppLanguage::EnUs);
    assert_eq!("en-US".parse::<AppLanguage>().unwrap(), AppLanguage::EnUs);
    assert_eq!("zh".parse::<AppLanguage>().unwrap(), AppLanguage::ZhCn);
    assert_eq!("zh-CN".parse::<AppLanguage>().unwrap(), AppLanguage::ZhCn);
    assert_eq!("auto".parse::<AppLanguage>().unwrap(), AppLanguage::Auto);

    // Win32 LANGID primary language check (0x04 = LANG_CHINESE)
    assert_eq!(ResolvedLanguage::from_win32_lang_id(0x0804), ResolvedLanguage::ZhCn); // zh-CN
    assert_eq!(ResolvedLanguage::from_win32_lang_id(0x0404), ResolvedLanguage::ZhCn); // zh-TW
    assert_eq!(ResolvedLanguage::from_win32_lang_id(0x0C04), ResolvedLanguage::ZhCn); // zh-HK
    assert_eq!(ResolvedLanguage::from_win32_lang_id(0x1004), ResolvedLanguage::ZhCn); // zh-SG
    assert_eq!(ResolvedLanguage::from_win32_lang_id(0x0004), ResolvedLanguage::ZhCn); // zh
    assert_eq!(ResolvedLanguage::from_win32_lang_id(0x0409), ResolvedLanguage::EnUs); // en-US
    assert_eq!(ResolvedLanguage::from_win32_lang_id(0x0809), ResolvedLanguage::EnUs); // en-GB
    assert_eq!(ResolvedLanguage::from_win32_lang_id(0x0411), ResolvedLanguage::EnUs); // ja-JP
    assert_eq!(ResolvedLanguage::from_win32_lang_id(0x0000), ResolvedLanguage::EnUs);

    // Resolution with Auto vs explicit overrides
    assert_eq!(AppLanguage::Auto.resolve(ResolvedLanguage::ZhCn), ResolvedLanguage::ZhCn);
    assert_eq!(AppLanguage::Auto.resolve(ResolvedLanguage::EnUs), ResolvedLanguage::EnUs);
    assert_eq!(AppLanguage::ZhCn.resolve(ResolvedLanguage::EnUs), ResolvedLanguage::ZhCn);
    assert_eq!(AppLanguage::EnUs.resolve(ResolvedLanguage::ZhCn), ResolvedLanguage::EnUs);

    // Labels for Language selector
    assert_eq!(AppLanguage::Auto.label_for(ResolvedLanguage::ZhCn), "跟随系统");
    assert_eq!(AppLanguage::Auto.label_for(ResolvedLanguage::EnUs), "Auto");
    assert_eq!(AppLanguage::ZhCn.label_for(ResolvedLanguage::EnUs), "中文");
    assert_eq!(AppLanguage::EnUs.label_for(ResolvedLanguage::ZhCn), "English");
}

#[test]
fn bilingual_enum_labels_and_token_formatting() {
    // TimeRange
    assert_eq!(TimeRange::Today.label_for(ResolvedLanguage::ZhCn), "今日");
    assert_eq!(TimeRange::Today.label_for(ResolvedLanguage::EnUs), "Today");
    assert_eq!(TimeRange::Days7.label_for(ResolvedLanguage::EnUs), "7D");
    assert_eq!(TimeRange::Days30.label_for(ResolvedLanguage::EnUs), "30D");
    assert_eq!(TimeRange::All.label_for(ResolvedLanguage::EnUs), "All");
    assert_eq!(TimeRange::from_label("Today"), Some(TimeRange::Today));
    assert_eq!(TimeRange::from_label("7D"), Some(TimeRange::Days7));

    // MetricMode
    assert_eq!(MetricMode::WithCache.label_for(ResolvedLanguage::EnUs), "With Cache");
    assert_eq!(MetricMode::NetOnly.label_for(ResolvedLanguage::EnUs), "Net Only");
    assert_eq!(MetricMode::NetOnly.short_label_for(ResolvedLanguage::EnUs), "Net");
    assert_eq!(MetricMode::NetOnly.short_label_for(ResolvedLanguage::ZhCn), "净消耗");

    // UnitMode
    assert_eq!(UnitMode::Auto.label_for(ResolvedLanguage::EnUs), "Auto");
    assert_eq!(UnitMode::Yi.label_for(ResolvedLanguage::EnUs), "B");
    assert_eq!(UnitMode::Yi.label_for(ResolvedLanguage::ZhCn), "亿");
    assert_eq!(UnitMode::Million.label_for(ResolvedLanguage::EnUs), "M");
    assert_eq!(UnitMode::Exact.label_for(ResolvedLanguage::EnUs), "Exact");

    // MenuBarDisplayMode
    assert_eq!(MenuBarDisplayMode::Minimal.short_label_for(ResolvedLanguage::EnUs), "Minimal");
    assert_eq!(MenuBarDisplayMode::Net.short_label_for(ResolvedLanguage::EnUs), "Net");
    assert_eq!(MenuBarDisplayMode::Dual.short_label_for(ResolvedLanguage::EnUs), "Dual");

    // MenuBarScope
    assert_eq!(
        MenuBarScope::TodayWithCache.label_for(ResolvedLanguage::EnUs),
        "Today (w/ Cache)"
    );
    assert_eq!(MenuBarScope::TodayNet.label_for(ResolvedLanguage::EnUs), "Today Net");
    assert_eq!(
        MenuBarScope::Days7WithCache.label_for(ResolvedLanguage::EnUs),
        "Last 7D (w/ Cache)"
    );

    // ChartMode
    assert_eq!(ChartMode::Total.label_for(ResolvedLanguage::EnUs), "Total");
    assert_eq!(ChartMode::Breakdown.label_for(ResolvedLanguage::EnUs), "Breakdown");

    // TokenFormatter EnUs vs ZhCn
    assert_eq!(
        TokenFormatter::format_localized(1_500_000_000, UnitMode::Auto, false, ResolvedLanguage::EnUs),
        "1.50B"
    );
    assert_eq!(
        TokenFormatter::format_localized(342_000_000, UnitMode::Auto, false, ResolvedLanguage::EnUs),
        "342.0M"
    );
    assert_eq!(
        TokenFormatter::format_localized(342_000_000, UnitMode::Auto, false, ResolvedLanguage::ZhCn),
        "3.42亿"
    );
    assert_eq!(
        TokenFormatter::format_localized(342_000_000, UnitMode::Yi, false, ResolvedLanguage::EnUs),
        "0.34B"
    );
    assert_eq!(
        TokenFormatter::format_localized(342_000_000, UnitMode::Yi, false, ResolvedLanguage::ZhCn),
        "3.42亿"
    );
    assert_eq!(
        TokenFormatter::format_localized(12_340, UnitMode::Auto, true, ResolvedLanguage::EnUs),
        "12K"
    );

    // MenuBarSummary localized capsule display text
    let summary = MenuBarSummary {
        today_with_cache: 34_200_000,
        today_net: 3_300_000,
        today_input: 3_000_000,
        today_output: 400_000,
        ..MenuBarSummary::EMPTY
    };
    assert_eq!(
        summary.format_display_text_localized(
            MenuBarScope::TodayWithCache,
            MenuBarDisplayMode::Minimal,
            UnitMode::Auto,
            ResolvedLanguage::EnUs
        ),
        "34.20M"
    );
    assert_eq!(
        summary.format_display_text_localized(
            MenuBarScope::TodayWithCache,
            MenuBarDisplayMode::Net,
            UnitMode::Auto,
            ResolvedLanguage::EnUs
        ),
        "Net 3.30M"
    );
    assert_eq!(
        summary.format_display_text_localized(
            MenuBarScope::TodayWithCache,
            MenuBarDisplayMode::Dual,
            UnitMode::Auto,
            ResolvedLanguage::EnUs
        ),
        "In 3.00M·Out 400K"
    );

    // ModelNameMapper & ModelStat localized display name
    assert_eq!(
        ModelNameMapper::display_name_for("unknown", ResolvedLanguage::ZhCn),
        "未标记模型"
    );
    assert_eq!(
        ModelNameMapper::display_name_for("unknown", ResolvedLanguage::EnUs),
        "Unlabeled Model"
    );
    assert_eq!(
        ModelNameMapper::display_name_for("", ResolvedLanguage::EnUs),
        "Unlabeled Model"
    );
    let stat = ModelStat::new("unknown", "未标记模型", 1, 10, 0, 5);
    assert_eq!(stat.localized_display_name(ResolvedLanguage::EnUs), "Unlabeled Model");
    assert_eq!(stat.localized_display_name(ResolvedLanguage::ZhCn), "未标记模型");
}

#[test]
fn csv_headers_localized_zh_and_en() {
    let ws = TempWorkspace::new("csv-i18n");
    let now = local_date(2026, 12, 29, 10, 30, 0);
    let store = SQLiteStore::open(&ws.db_path).unwrap();

    let csv_zh = store.export_csv_at_localized(
        TimeRange::Today,
        MetricMode::WithCache,
        now,
        ResolvedLanguage::ZhCn,
    );
    assert!(csv_zh.starts_with(
        "时间,调用次数,新增输入,缓存读取,模型输出,净消耗,含缓存总计,当前口径(含缓存)\n"
    ));

    let csv_en = store.export_csv_at_localized(
        TimeRange::Today,
        MetricMode::WithCache,
        now,
        ResolvedLanguage::EnUs,
    );
    assert!(csv_en.starts_with(
        "Time,Calls,New Input,Cache Read,Output,Net Total,Total (w/ Cache),Active Metric (With Cache)\n"
    ));

    let csv_en_bom = store.export_csv_with_bom_at_localized(
        TimeRange::Today,
        MetricMode::NetOnly,
        now,
        ResolvedLanguage::EnUs,
    );
    assert!(csv_en_bom.starts_with('\u{FEFF}'));
    assert!(csv_en_bom.contains("Active Metric (Net Only)"));
}
