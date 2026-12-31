use agy_core::{
    DirectoryWatcher, TimeRange, TokenFormatter, UnitMode, UsageCoordinator,
};
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let brain_root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(DirectoryWatcher::default_brain_root);

    let temp_db = std::env::temp_dir().join(format!(
        "agy-core-smoke-{}.sqlite",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&temp_db);
    let _ = std::fs::remove_file(format!("{}-wal", temp_db.display()));
    let _ = std::fs::remove_file(format!("{}-shm", temp_db.display()));

    println!("Brain root (read-only): {}", brain_root.display());
    println!("Temp SQLite cache:      {}", temp_db.display());

    let coordinator = UsageCoordinator::new(Some(brain_root), Some(temp_db.clone()));

    let t0 = Instant::now();
    let cold_summary = coordinator.trigger_sync(true);
    let cold_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let t1 = Instant::now();
    let warm_summary = coordinator.trigger_sync(false);
    let warm_ms = t1.elapsed().as_secs_f64() * 1000.0;

    println!("\n=== Sync Timing ===");
    println!(
        "Cold full scan:         {:.2} ms (internal: {:.2} ms)",
        cold_ms, cold_summary.last_sync_duration_ms
    );
    println!(
        "Warm no-op incremental: {:.2} ms (internal: {:.2} ms)",
        warm_ms, warm_summary.last_sync_duration_ms
    );
    println!("Indexed conversations:  {}", cold_summary.indexed_conversations);

    for range in TimeRange::ALL {
        let snap = coordinator.load_snapshot(*range);
        println!(
            "\n=== {} ({}) ===",
            range.label(),
            if *range == TimeRange::Today {
                snap.today_end_hour_label.as_str()
            } else {
                range.file_slug()
            }
        );
        println!(
            "Calls: {} | Convs: {} | Trend points: {}",
            snap.totals.calls,
            snap.totals.conversations,
            snap.trend.len()
        );
        println!(
            "WithCache: {} ({}) | Net: {} ({}) | CacheHit: {}",
            TokenFormatter::format(snap.totals.total_with_cache(), UnitMode::Auto, false),
            TokenFormatter::format(snap.totals.total_with_cache(), UnitMode::Exact, false),
            TokenFormatter::format(snap.totals.net_total(), UnitMode::Auto, false),
            TokenFormatter::format(snap.totals.net_total(), UnitMode::Exact, false),
            TokenFormatter::format_percent(snap.totals.cache_hit_rate()),
        );
        println!(
            "Input: {} | CacheRead: {} | Output: {}",
            TokenFormatter::format(snap.totals.input_tokens, UnitMode::Exact, false),
            TokenFormatter::format(snap.totals.cache_read_tokens, UnitMode::Exact, false),
            TokenFormatter::format(snap.totals.output_tokens, UnitMode::Exact, false),
        );
        if *range == TimeRange::All {
            println!(
                "SQLite cache size: {}",
                TokenFormatter::format_bytes(snap.cache_file_size_bytes)
            );
            println!("Models ({}):", snap.models.len());
            for m in &snap.models {
                println!(
                    "  - {} ({}): calls={}, total={}, net={}",
                    m.display_name,
                    m.id,
                    m.calls,
                    TokenFormatter::format(m.total_with_cache(), UnitMode::Auto, false),
                    TokenFormatter::format(m.net_total(), UnitMode::Auto, false),
                );
            }
        }
    }

    drop(coordinator);
    let _ = std::fs::remove_file(&temp_db);
    let _ = std::fs::remove_file(format!("{}-wal", temp_db.display()));
    let _ = std::fs::remove_file(format!("{}-shm", temp_db.display()));
}
