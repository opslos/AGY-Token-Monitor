use chrono::Local;
use memchr::{memchr, memmem};
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq)]
pub struct FileState {
    pub path: String,
    pub conv_id: String,
    pub file_size: i64,
    pub last_offset: i64,
    pub mtime: f64,
}

impl FileState {
    pub fn new(
        path: impl Into<String>,
        conv_id: impl Into<String>,
        file_size: i64,
        last_offset: i64,
        mtime: f64,
    ) -> Self {
        Self {
            path: path.into(),
            conv_id: conv_id.into(),
            file_size,
            last_offset,
            mtime,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HourModelKey {
    pub hour_ts: i64,
    pub model: String,
}

impl HourModelKey {
    pub fn new(hour_ts: i64, model: impl Into<String>) -> Self {
        Self {
            hour_ts,
            model: model.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UsageDelta {
    pub calls: i64,
    pub input_tokens: i64,
    pub cache_read_tokens: i64,
    pub output_tokens: i64,
}

impl UsageDelta {
    pub fn new(calls: i64, input_tokens: i64, cache_read_tokens: i64, output_tokens: i64) -> Self {
        Self {
            calls,
            input_tokens,
            cache_read_tokens,
            output_tokens,
        }
    }

    pub fn add(&mut self, other: UsageDelta) {
        self.calls += other.calls;
        self.input_tokens += other.input_tokens;
        self.cache_read_tokens += other.cache_read_tokens;
        self.output_tokens += other.output_tokens;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HourConvKey {
    pub hour_ts: i64,
    pub conv_id: String,
}

impl HourConvKey {
    pub fn new(hour_ts: i64, conv_id: impl Into<String>) -> Self {
        Self {
            hour_ts,
            conv_id: conv_id.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileScanResult {
    pub file_state: FileState,
    pub deltas: HashMap<HourModelKey, UsageDelta>,
    pub conv_hours: HashSet<HourConvKey>,
    pub was_truncated: bool,
    pub bytes_scanned: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ScanBatch {
    pub updated_files: Vec<FileState>,
    pub deltas: HashMap<HourModelKey, UsageDelta>,
    pub conv_hours: HashSet<HourConvKey>,
    pub requires_rebuild: bool,
}

impl ScanBatch {
    pub fn rebuild_required() -> Self {
        Self {
            requires_rebuild: true,
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.updated_files.is_empty() && self.deltas.is_empty() && self.conv_hours.is_empty()
    }
}

struct ParsedUsageLine {
    timestamp: i64,
    model: String,
    input_tokens: i64,
    cache_read_tokens: i64,
    output_tokens: i64,
}

fn input_tokens_finder() -> &'static memmem::Finder<'static> {
    static FINDER: OnceLock<memmem::Finder<'static>> = OnceLock::new();
    FINDER.get_or_init(|| memmem::Finder::new(b"input_tokens"))
}

fn output_tokens_finder() -> &'static memmem::Finder<'static> {
    static FINDER: OnceLock<memmem::Finder<'static>> = OnceLock::new();
    FINDER.get_or_init(|| memmem::Finder::new(b"output_tokens"))
}

pub struct TranscriptScanner;

impl TranscriptScanner {
    pub const READ_BUFFER_SIZE: usize = 65_536;
    const MAX_REUSABLE_LINE_CAPACITY: usize = 262_144;

    const KEY_CREATED_AT: &'static [u8] = b"created_at";
    const KEY_MODEL: &'static [u8] = b"model";
    const KEY_INPUT_TOKENS: &'static [u8] = b"input_tokens";
    const KEY_CACHE_READ_TOKENS: &'static [u8] = b"cache_read_tokens";
    const KEY_OUTPUT_TOKENS: &'static [u8] = b"output_tokens";
    const KEY_USAGE: &'static [u8] = b"usage";

    /// Discovers all `<brain_root>/*/.system_generated/logs/transcript.jsonl` files.
    /// Explicitly ignores `transcript_full.jsonl` and dot-prefixed folders.
    pub fn discover_transcript_files(brain_root: &Path) -> Vec<(PathBuf, String)> {
        let Ok(entries) = fs::read_dir(brain_root) else {
            return Vec::new();
        };

        let mut results = Vec::new();
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            if name.is_empty() || name.starts_with('.') {
                continue;
            }

            let transcript_path = entry
                .path()
                .join(".system_generated")
                .join("logs")
                .join("transcript.jsonl");
            if let Ok(meta) = fs::metadata(&transcript_path) {
                if meta.is_file() {
                    results.push((transcript_path, name.to_string()));
                }
            }
        }
        results
    }

    /// Incrementally scans all transcripts under `brain_root` using `existing_states`.
    pub fn scan_all(brain_root: &Path, existing_states: &HashMap<String, FileState>) -> ScanBatch {
        let discovered = Self::discover_transcript_files(brain_root);
        let discovered_paths: HashSet<String> = discovered
            .iter()
            .map(|(p, _)| p.to_string_lossy().into_owned())
            .collect();

        // If any previously indexed file was deleted from disk, request a clean rebuild.
        for old_path in existing_states.keys() {
            if !discovered_paths.contains(old_path) {
                return ScanBatch::rebuild_required();
            }
        }

        let mut batch = ScanBatch::default();
        let mut read_buf = vec![0u8; Self::READ_BUFFER_SIZE];
        let mut line_buf = Vec::with_capacity(Self::READ_BUFFER_SIZE);

        for (path, conv_id) in discovered {
            let path_str = path.to_string_lossy().into_owned();
            let prev = existing_states.get(&path_str);

            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let current_size = meta.len() as i64;
            let current_mtime = metadata_mtime_seconds(&meta);

            if let Some(prev) = prev {
                if current_size < prev.last_offset {
                    // File shrank or was rewritten; signal full rebuild to avoid stale aggregates.
                    return ScanBatch::rebuild_required();
                }
                if current_size == prev.last_offset && current_mtime == prev.mtime {
                    continue;
                }
            }

            let start_offset = prev.map_or(0, |p| p.last_offset);
            let Some(result) = Self::scan_file_with_buffers(
                &path,
                &path_str,
                &conv_id,
                start_offset,
                &mut read_buf,
                &mut line_buf,
            ) else {
                continue;
            };

            if result.was_truncated {
                return ScanBatch::rebuild_required();
            }

            batch.updated_files.push(result.file_state);
            for (k, v) in result.deltas {
                batch
                    .deltas
                    .entry(k)
                    .and_modify(|e| e.add(v))
                    .or_insert(v);
            }
            batch.conv_hours.extend(result.conv_hours);
        }

        batch
    }

    /// Scans a single `transcript.jsonl` file starting from `start_offset` using a fixed 64KB buffer.
    pub fn scan_file(path: &Path, conv_id: &str, start_offset: i64) -> Option<FileScanResult> {
        let mut read_buf = vec![0u8; Self::READ_BUFFER_SIZE];
        let mut line_buf = Vec::with_capacity(Self::READ_BUFFER_SIZE);
        let path_str = path.to_string_lossy().into_owned();
        Self::scan_file_with_buffers(
            path,
            &path_str,
            conv_id,
            start_offset,
            &mut read_buf,
            &mut line_buf,
        )
    }

    fn scan_file_with_buffers(
        path: &Path,
        path_str: &str,
        conv_id: &str,
        start_offset: i64,
        read_buf: &mut [u8],
        line_buf: &mut Vec<u8>,
    ) -> Option<FileScanResult> {
        // On Windows, OpenOptions::new().read(true) opens with FILE_SHARE_READ | WRITE | DELETE.
        let mut file = OpenOptions::new().read(true).open(path).ok()?;
        let meta = file.metadata().ok()?;

        let file_size = meta.len() as i64;
        let mtime = metadata_mtime_seconds(&meta);

        let mut was_truncated = false;
        let mut effective_start_offset = start_offset.max(0);
        if file_size < effective_start_offset {
            was_truncated = true;
            effective_start_offset = 0;
        }

        if effective_start_offset > 0 {
            file.seek(SeekFrom::Start(effective_start_offset as u64)).ok()?;
        }

        let mut deltas: HashMap<HourModelKey, UsageDelta> = HashMap::new();
        let mut conv_hours: HashSet<HourConvKey> = HashSet::new();

        let mut read_offset = effective_start_offset;
        let mut committed_offset = effective_start_offset;
        line_buf.clear();

        let fallback_timestamp = mtime.floor() as i64;
        let tz_offset_seconds = Local::now().offset().local_minus_utc() as i64;

        while read_offset < file_size {
            let max_to_read = read_buf
                .len()
                .min((file_size - read_offset) as usize);
            let bytes_read = match file.read(&mut read_buf[..max_to_read]) {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            };

            let chunk = &read_buf[..bytes_read];
            let mut pos = 0usize;
            while pos < bytes_read {
                if let Some(rel_nl) = memchr(b'\n', &chunk[pos..]) {
                    let nl_idx = pos + rel_nl;
                    let seg = &chunk[pos..nl_idx];

                    if line_buf.is_empty() {
                        // Zero-copy fast path: entire line resides inside the 64KB read buffer.
                        Self::process_raw_line(
                            seg,
                            fallback_timestamp,
                            tz_offset_seconds,
                            conv_id,
                            &mut deltas,
                            &mut conv_hours,
                        );
                    } else {
                        if !seg.is_empty() {
                            line_buf.extend_from_slice(seg);
                        }
                        Self::process_raw_line(
                            line_buf,
                            fallback_timestamp,
                            tz_offset_seconds,
                            conv_id,
                            &mut deltas,
                            &mut conv_hours,
                        );
                        if line_buf.capacity() > Self::MAX_REUSABLE_LINE_CAPACITY {
                            *line_buf = Vec::with_capacity(Self::READ_BUFFER_SIZE);
                        } else {
                            line_buf.clear();
                        }
                    }

                    pos = nl_idx + 1;
                    committed_offset = read_offset + pos as i64;
                } else {
                    // Partial line spanning chunk boundary or EOF without trailing newline.
                    line_buf.extend_from_slice(&chunk[pos..]);
                    pos = bytes_read;
                }
            }

            read_offset += bytes_read as i64;
        }

        // Handle EOF without trailing newline: only commit if it is a complete JSON object.
        if !line_buf.is_empty() {
            if Self::is_complete_json_line(line_buf) {
                Self::process_raw_line(
                    line_buf,
                    fallback_timestamp,
                    tz_offset_seconds,
                    conv_id,
                    &mut deltas,
                    &mut conv_hours,
                );
                committed_offset = read_offset;
            }
            if line_buf.capacity() > Self::MAX_REUSABLE_LINE_CAPACITY {
                *line_buf = Vec::with_capacity(Self::READ_BUFFER_SIZE);
            } else {
                line_buf.clear();
            }
        }

        let state = FileState::new(
            path_str.to_string(),
            conv_id.to_string(),
            file_size,
            committed_offset,
            mtime,
        );
        Some(FileScanResult {
            file_state: state,
            deltas,
            conv_hours,
            was_truncated,
            bytes_scanned: (committed_offset - effective_start_offset).max(0),
        })
    }

    fn process_raw_line(
        line: &[u8],
        fallback_timestamp: i64,
        tz_offset_seconds: i64,
        conv_id: &str,
        deltas: &mut HashMap<HourModelKey, UsageDelta>,
        conv_hours: &mut HashSet<HourConvKey>,
    ) {
        if line.len() < 16 {
            return;
        }

        // Fast-path byte pruning with memmem BEFORE any String/JSON work.
        if input_tokens_finder().find(line).is_none()
            && output_tokens_finder().find(line).is_none()
        {
            return;
        }

        let Some(parsed) = Self::parse_top_level_usage(line, fallback_timestamp) else {
            return;
        };

        let hour_ts = Self::floor_to_local_hour(parsed.timestamp, tz_offset_seconds);
        let key = HourModelKey::new(hour_ts, parsed.model);
        let delta = UsageDelta::new(
            1,
            parsed.input_tokens,
            parsed.cache_read_tokens,
            parsed.output_tokens,
        );
        deltas
            .entry(key)
            .and_modify(|e| e.add(delta))
            .or_insert(delta);
        conv_hours.insert(HourConvKey::new(hour_ts, conv_id.to_string()));
    }

    #[inline]
    pub fn floor_to_local_hour(epoch_seconds: i64, tz_offset_seconds: i64) -> i64 {
        let local = epoch_seconds + tz_offset_seconds;
        let rem = local.rem_euclid(3600);
        epoch_seconds - rem
    }

    fn is_complete_json_line(buf: &[u8]) -> bool {
        let mut end = buf.len();
        while end > 0 && matches!(buf[end - 1], b' ' | b'\t' | b'\r' | b'\n') {
            end -= 1;
        }
        let mut start = 0usize;
        while start < end && matches!(buf[start], b' ' | b'\t' | b'\r' | b'\n') {
            start += 1;
        }
        if start >= end || buf[start] != b'{' || buf[end - 1] != b'}' {
            return false;
        }

        // Verify balanced braces outside strings.
        let mut depth: i32 = 0;
        let mut in_string = false;
        let mut i = start;
        while i < end {
            let b = buf[i];
            if in_string {
                if b == b'\\' {
                    i += 2;
                    continue;
                }
                if b == b'"' {
                    in_string = false;
                }
            } else if b == b'"' {
                in_string = true;
            } else if b == b'{' {
                depth += 1;
            } else if b == b'}' {
                depth -= 1;
                if depth == 0 {
                    return i == end - 1;
                }
            }
            i += 1;
        }
        false
    }

    /// Lightweight byte-level top-level JSON object scanner that extracts only the 5 scalar fields
    /// without allocating large string fields (`content`, `thinking`, etc.).
    fn parse_top_level_usage(buf: &[u8], fallback_timestamp: i64) -> Option<ParsedUsageLine> {
        let len = buf.len();
        let mut i = 0usize;
        Self::skip_ws(buf, &mut i);
        if i >= len || buf[i] != b'{' {
            return None;
        }
        i += 1;

        let mut created_at: Option<i64> = None;
        let mut model_start = 0usize;
        let mut model_end = 0usize;
        let mut model_has_escape = false;
        let mut has_model = false;

        let mut input_tokens: i64 = 0;
        let mut cache_read_tokens: i64 = 0;
        let mut output_tokens: i64 = 0;
        let mut has_input = false;
        let mut has_cache_read = false;
        let mut has_output = false;

        while i < len {
            Self::skip_ws(buf, &mut i);
            if i >= len || buf[i] == b'}' {
                break;
            }
            if buf[i] == b',' {
                i += 1;
                continue;
            }
            if buf[i] != b'"' {
                return None;
            }
            i += 1;
            let key_start = i;
            while i < len {
                let b = buf[i];
                if b == b'\\' {
                    i += 2;
                    continue;
                }
                if b == b'"' {
                    break;
                }
                i += 1;
            }
            if i >= len {
                return None;
            }
            let key_end = i;
            i += 1; // closing '"'

            Self::skip_ws(buf, &mut i);
            if i >= len || buf[i] != b':' {
                return None;
            }
            i += 1;
            Self::skip_ws(buf, &mut i);
            if i >= len {
                return None;
            }

            let key = &buf[key_start..key_end];
            if key == Self::KEY_INPUT_TOKENS {
                if let Some(val) = Self::parse_i64_value(buf, &mut i) {
                    input_tokens = val;
                    has_input = true;
                } else {
                    Self::skip_json_value(buf, &mut i);
                }
            } else if key == Self::KEY_OUTPUT_TOKENS {
                if let Some(val) = Self::parse_i64_value(buf, &mut i) {
                    output_tokens = val;
                    has_output = true;
                } else {
                    Self::skip_json_value(buf, &mut i);
                }
            } else if key == Self::KEY_CACHE_READ_TOKENS {
                if let Some(val) = Self::parse_i64_value(buf, &mut i) {
                    cache_read_tokens = val;
                    has_cache_read = true;
                } else {
                    Self::skip_json_value(buf, &mut i);
                }
            } else if key == Self::KEY_CREATED_AT {
                if buf[i] == b'"' {
                    i += 1;
                    let v_start = i;
                    while i < len && buf[i] != b'"' {
                        if buf[i] == b'\\' {
                            i += 2;
                        } else {
                            i += 1;
                        }
                    }
                    let v_end = i.min(len);
                    if i < len {
                        i += 1;
                    }
                    if let Some(ts) = Self::parse_iso8601_epoch_seconds(&buf[v_start..v_end]) {
                        created_at = Some(ts);
                    }
                } else if let Some(numeric_ts) = Self::parse_i64_value(buf, &mut i) {
                    created_at = Some(if numeric_ts > 10_000_000_000 {
                        numeric_ts / 1000
                    } else {
                        numeric_ts
                    });
                } else {
                    Self::skip_json_value(buf, &mut i);
                }
            } else if key == Self::KEY_MODEL {
                if buf[i] == b'"' {
                    i += 1;
                    model_start = i;
                    model_has_escape = false;
                    while i < len {
                        let b = buf[i];
                        if b == b'\\' {
                            model_has_escape = true;
                            i += 2;
                            continue;
                        }
                        if b == b'"' {
                            break;
                        }
                        i += 1;
                    }
                    model_end = i.min(len);
                    has_model = model_end > model_start;
                    if i < len {
                        i += 1;
                    }
                } else {
                    Self::skip_json_value(buf, &mut i);
                }
            } else if key == Self::KEY_USAGE && buf[i] == b'{' {
                Self::parse_usage_sub_object(
                    buf,
                    &mut i,
                    &mut input_tokens,
                    &mut cache_read_tokens,
                    &mut output_tokens,
                    &mut has_input,
                    &mut has_cache_read,
                    &mut has_output,
                );
            } else {
                Self::skip_json_value(buf, &mut i);
            }
        }

        if !(has_input || has_output) {
            return None;
        }
        let _ = has_cache_read;

        let model_name = if has_model {
            let slice = &buf[model_start..model_end];
            if model_has_escape {
                Self::decode_escaped_json_string(slice)
            } else {
                String::from_utf8_lossy(slice).into_owned()
            }
        } else {
            "unknown".to_string()
        };

        Some(ParsedUsageLine {
            timestamp: created_at.unwrap_or(fallback_timestamp),
            model: if model_name.is_empty() {
                "unknown".to_string()
            } else {
                model_name
            },
            input_tokens: input_tokens.max(0),
            cache_read_tokens: cache_read_tokens.max(0),
            output_tokens: output_tokens.max(0),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn parse_usage_sub_object(
        buf: &[u8],
        i: &mut usize,
        input_tokens: &mut i64,
        cache_read_tokens: &mut i64,
        output_tokens: &mut i64,
        has_input: &mut bool,
        has_cache_read: &mut bool,
        has_output: &mut bool,
    ) {
        let len = buf.len();
        if *i >= len || buf[*i] != b'{' {
            return;
        }
        *i += 1;

        while *i < len {
            Self::skip_ws(buf, i);
            if *i >= len {
                break;
            }
            if buf[*i] == b'}' {
                *i += 1;
                break;
            }
            if buf[*i] == b',' {
                *i += 1;
                continue;
            }
            if buf[*i] != b'"' {
                Self::skip_json_value(buf, i);
                continue;
            }
            *i += 1;
            let k_start = *i;
            while *i < len {
                let b = buf[*i];
                if b == b'\\' {
                    *i += 2;
                    continue;
                }
                if b == b'"' {
                    break;
                }
                *i += 1;
            }
            let k_end = (*i).min(len);
            if *i < len {
                *i += 1;
            }
            Self::skip_ws(buf, i);
            if *i >= len || buf[*i] != b':' {
                break;
            }
            *i += 1;
            Self::skip_ws(buf, i);
            if *i >= len {
                break;
            }

            let key = &buf[k_start..k_end];
            if !*has_input && key == Self::KEY_INPUT_TOKENS {
                if let Some(val) = Self::parse_i64_value(buf, i) {
                    *input_tokens = val;
                    *has_input = true;
                } else {
                    Self::skip_json_value(buf, i);
                }
            } else if !*has_output && key == Self::KEY_OUTPUT_TOKENS {
                if let Some(val) = Self::parse_i64_value(buf, i) {
                    *output_tokens = val;
                    *has_output = true;
                } else {
                    Self::skip_json_value(buf, i);
                }
            } else if !*has_cache_read && key == Self::KEY_CACHE_READ_TOKENS {
                if let Some(val) = Self::parse_i64_value(buf, i) {
                    *cache_read_tokens = val;
                    *has_cache_read = true;
                } else {
                    Self::skip_json_value(buf, i);
                }
            } else {
                Self::skip_json_value(buf, i);
            }
        }
    }

    #[inline(always)]
    fn skip_ws(buf: &[u8], i: &mut usize) {
        let len = buf.len();
        while *i < len && matches!(buf[*i], b' ' | b'\t' | b'\r' | b'\n') {
            *i += 1;
        }
    }

    #[inline(always)]
    fn parse_i64_value(buf: &[u8], i: &mut usize) -> Option<i64> {
        let len = buf.len();
        if *i >= len {
            return None;
        }
        let saved = *i;
        let mut negative = false;
        if buf[*i] == b'-' {
            negative = true;
            *i += 1;
        }
        if *i >= len || !buf[*i].is_ascii_digit() {
            *i = saved;
            return None;
        }
        let mut value: i64 = 0;
        while *i < len {
            let b = buf[*i];
            if b.is_ascii_digit() {
                value = value.wrapping_mul(10).wrapping_add((b - b'0') as i64);
                *i += 1;
            } else {
                break;
            }
        }
        // Skip optional fractional part if any (e.g. 123.0)
        if *i < len && buf[*i] == b'.' {
            *i += 1;
            while *i < len && buf[*i].is_ascii_digit() {
                *i += 1;
            }
        }
        Some(if negative { -value } else { value })
    }

    /// Skips any JSON value (string, object, array, number, bool, null) with zero heap allocations.
    fn skip_json_value(buf: &[u8], i: &mut usize) {
        let len = buf.len();
        if *i >= len {
            return;
        }
        let first = buf[*i];
        if first == b'"' {
            *i += 1;
            while *i < len {
                let b = buf[*i];
                if b == b'\\' {
                    *i += 2;
                    continue;
                }
                if b == b'"' {
                    *i += 1;
                    return;
                }
                *i += 1;
            }
        } else if first == b'{' || first == b'[' {
            let mut depth: i32 = 0;
            let mut in_string = false;
            while *i < len {
                let b = buf[*i];
                if in_string {
                    if b == b'\\' {
                        *i += 2;
                        continue;
                    }
                    if b == b'"' {
                        in_string = false;
                    }
                } else if b == b'"' {
                    in_string = true;
                } else if b == b'{' || b == b'[' {
                    depth += 1;
                } else if b == b'}' || b == b']' {
                    depth -= 1;
                    if depth == 0 {
                        *i += 1;
                        return;
                    }
                }
                *i += 1;
            }
        } else {
            while *i < len {
                let b = buf[*i];
                if matches!(b, b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                    return;
                }
                *i += 1;
            }
        }
    }

    /// Fast zero-allocation ISO8601 UTC/offset timestamp parser.
    /// Supports `YYYY-MM-DDTHH:MM:SSZ`, fractional seconds, and `±HH:MM` offsets.
    pub fn parse_iso8601_epoch_seconds(buf: &[u8]) -> Option<i64> {
        let len = buf.len();
        if len < 19 {
            return None;
        }
        if buf[4] != b'-'
            || buf[7] != b'-'
            || !matches!(buf[10], b'T' | b't' | b' ')
            || buf[13] != b':'
            || buf[16] != b':'
        {
            return None;
        }

        let year = Self::parse_fixed_digits(buf, 0, 4)?;
        let month = Self::parse_fixed_digits(buf, 5, 2)?;
        let day = Self::parse_fixed_digits(buf, 8, 2)?;
        let hour = Self::parse_fixed_digits(buf, 11, 2)?;
        let minute = Self::parse_fixed_digits(buf, 14, 2)?;
        let second = Self::parse_fixed_digits(buf, 17, 2)?;

        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }

        let mut idx = 19usize;
        // Skip optional fractional seconds `.123456`
        if idx < len && buf[idx] == b'.' {
            idx += 1;
            while idx < len && buf[idx].is_ascii_digit() {
                idx += 1;
            }
        }

        let mut tz_offset: i64 = 0;
        if idx < len {
            let tz_char = buf[idx];
            if tz_char == b'Z' || tz_char == b'z' {
                tz_offset = 0;
            } else if tz_char == b'+' || tz_char == b'-' {
                let sign: i64 = if tz_char == b'+' { 1 } else { -1 };
                idx += 1;
                if idx + 2 <= len {
                    if let Some(tz_h) = Self::parse_fixed_digits(buf, idx, 2) {
                        idx += 2;
                        if idx < len && buf[idx] == b':' {
                            idx += 1;
                        }
                        let tz_m = if idx + 2 <= len {
                            Self::parse_fixed_digits(buf, idx, 2).unwrap_or(0)
                        } else {
                            0
                        };
                        tz_offset = sign * (tz_h * 3600 + tz_m * 60);
                    }
                }
            }
        }

        // Howard Hinnant's exact civil-to-days algorithm (days since 1970-01-01)
        let mut y = year;
        if month <= 2 {
            y -= 1;
        }
        let era = (if y >= 0 { y } else { y - 399 }) / 400;
        let yoe = y - era * 400;
        let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;

        Some(days * 86_400 + hour * 3600 + minute * 60 + second - tz_offset)
    }

    #[inline(always)]
    fn parse_fixed_digits(buf: &[u8], offset: usize, count: usize) -> Option<i64> {
        let mut result: i64 = 0;
        for j in 0..count {
            let b = *buf.get(offset + j)?;
            if !b.is_ascii_digit() {
                return None;
            }
            result = result * 10 + (b - b'0') as i64;
        }
        Some(result)
    }

    fn decode_escaped_json_string(buf: &[u8]) -> String {
        let mut out = Vec::with_capacity(buf.len());
        let mut i = 0usize;
        while i < buf.len() {
            if buf[i] == b'\\' && i + 1 < buf.len() {
                i += 1;
                match buf[i] {
                    b'"' => out.push(b'"'),
                    b'\\' => out.push(b'\\'),
                    b'/' => out.push(b'/'),
                    b'n' => out.push(b'\n'),
                    b'r' => out.push(b'\r'),
                    b't' => out.push(b'\t'),
                    other => out.push(other),
                }
            } else {
                out.push(buf[i]);
            }
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
}

fn metadata_mtime_seconds(meta: &fs::Metadata) -> f64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as f64 + d.subsec_nanos() as f64 / 1_000_000_000.0)
        .unwrap_or(0.0)
}
