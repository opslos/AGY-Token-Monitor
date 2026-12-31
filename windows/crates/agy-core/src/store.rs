use crate::models::{
    MenuBarSummary, MetricMode, ModelNameMapper, ModelStat, ResolvedLanguage, TimeRange,
    TokenTotals, TrendPoint, UsageSnapshot,
};
use crate::scanner::{FileState, ScanBatch, UsageDelta};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SQLiteStoreError {
    #[error("failed to create database directory: {0}")]
    Io(#[from] std::io::Error),
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub struct SQLiteStore {
    db_path: PathBuf,
    conn: Mutex<Connection>,
}

impl SQLiteStore {
    /// Default SQLite cache path on Windows: `%LOCALAPPDATA%\AgyTokenMonitor\cache.sqlite`.
    pub fn default_db_path() -> PathBuf {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            let base = PathBuf::from(local_app_data);
            if !base.as_os_str().is_empty() {
                return base.join("AgyTokenMonitor").join("cache.sqlite");
            }
        }
        if let Some(base) = dirs::data_local_dir() {
            return base.join("AgyTokenMonitor").join("cache.sqlite");
        }
        PathBuf::from(".").join("AgyTokenMonitor").join("cache.sqlite")
    }

    pub fn open_default() -> Result<Self, SQLiteStoreError> {
        Self::open(Self::default_db_path())
    }

    pub fn open(db_path: impl AsRef<Path>) -> Result<Self, SQLiteStoreError> {
        let db_path = db_path.as_ref().to_path_buf();
        if let Some(dir) = db_path.parent() {
            if !dir.as_os_str().is_empty() {
                fs::create_dir_all(dir)?;
            }
        }

        let conn = Connection::open(&db_path)?;
        Self::configure_pragmas(&conn)?;
        Self::create_schema(&conn)?;

        Ok(Self {
            db_path,
            conn: Mutex::new(conn),
        })
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    fn configure_pragmas(conn: &Connection) -> Result<(), rusqlite::Error> {
        conn.execute_batch(
            "PRAGMA cache_size = -512;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA temp_store = FILE;
             PRAGMA busy_timeout = 5000;",
        )
    }

    fn create_schema(conn: &Connection) -> Result<(), rusqlite::Error> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS file_state (
                path TEXT PRIMARY KEY,
                conv_id TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                last_offset INTEGER NOT NULL,
                mtime REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS models (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT UNIQUE NOT NULL
            );
            CREATE TABLE IF NOT EXISTS usage_hourly (
                hour_ts INTEGER NOT NULL,
                model_id INTEGER NOT NULL,
                calls INTEGER NOT NULL,
                input_tokens INTEGER NOT NULL,
                cache_read_tokens INTEGER NOT NULL,
                output_tokens INTEGER NOT NULL,
                PRIMARY KEY(hour_ts, model_id)
            );
            CREATE TABLE IF NOT EXISTS conv_hourly (
                hour_ts INTEGER NOT NULL,
                conv_id TEXT NOT NULL,
                PRIMARY KEY(hour_ts, conv_id)
            );",
        )
    }

    pub fn reset_all(&self) -> Result<(), SQLiteStoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute_batch(
            "BEGIN IMMEDIATE;
             DELETE FROM file_state;
             DELETE FROM usage_hourly;
             DELETE FROM conv_hourly;
             DELETE FROM models;
             COMMIT;",
        )?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        Ok(())
    }

    pub fn load_file_states(&self) -> Result<HashMap<String, FileState>, SQLiteStoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare(
            "SELECT path, conv_id, file_size, last_offset, mtime FROM file_state;",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(FileState {
                path: row.get(0)?,
                conv_id: row.get(1)?,
                file_size: row.get(2)?,
                last_offset: row.get(3)?,
                mtime: row.get(4)?,
            })
        })?;

        let mut states = HashMap::new();
        for row in rows {
            let state = row?;
            states.insert(state.path.clone(), state);
        }
        Ok(states)
    }

    pub fn apply_batch(&self, batch: &ScanBatch) -> Result<(), SQLiteStoreError> {
        if batch.is_empty() {
            return Ok(());
        }

        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;

        let mut model_cache = Self::load_model_ids_unlocked(&tx)?;

        if !batch.deltas.is_empty() {
            {
                let mut insert_model_stmt =
                    tx.prepare("INSERT OR IGNORE INTO models(name) VALUES(?1);")?;
                let mut select_model_stmt =
                    tx.prepare("SELECT id FROM models WHERE name = ?1;")?;

                for key in batch.deltas.keys() {
                    if model_cache.contains_key(&key.model) {
                        continue;
                    }
                    insert_model_stmt.execute(params![key.model])?;
                    if let Some(id) = select_model_stmt
                        .query_row(params![key.model], |r| r.get::<_, i64>(0))
                        .optional()?
                    {
                        model_cache.insert(key.model.clone(), id);
                    }
                }
            }

            {
                let mut usage_stmt = tx.prepare(
                    "INSERT INTO usage_hourly(hour_ts, model_id, calls, input_tokens, cache_read_tokens, output_tokens)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(hour_ts, model_id) DO UPDATE SET
                         calls = calls + excluded.calls,
                         input_tokens = input_tokens + excluded.input_tokens,
                         cache_read_tokens = cache_read_tokens + excluded.cache_read_tokens,
                         output_tokens = output_tokens + excluded.output_tokens;",
                )?;

                for (key, delta) in &batch.deltas {
                    if let Some(&model_id) = model_cache.get(&key.model) {
                        usage_stmt.execute(params![
                            key.hour_ts,
                            model_id,
                            delta.calls,
                            delta.input_tokens,
                            delta.cache_read_tokens,
                            delta.output_tokens
                        ])?;
                    }
                }
            }
        }

        if !batch.conv_hours.is_empty() {
            let mut conv_stmt =
                tx.prepare("INSERT OR IGNORE INTO conv_hourly(hour_ts, conv_id) VALUES(?1, ?2);")?;
            for item in &batch.conv_hours {
                conv_stmt.execute(params![item.hour_ts, item.conv_id])?;
            }
        }

        if !batch.updated_files.is_empty() {
            let mut file_stmt = tx.prepare(
                "INSERT INTO file_state(path, conv_id, file_size, last_offset, mtime)
                 VALUES(?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(path) DO UPDATE SET
                     conv_id = excluded.conv_id,
                     file_size = excluded.file_size,
                     last_offset = excluded.last_offset,
                     mtime = excluded.mtime;",
            )?;
            for state in &batch.updated_files {
                file_stmt.execute(params![
                    state.path,
                    state.conv_id,
                    state.file_size,
                    state.last_offset,
                    state.mtime
                ])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    fn load_model_ids_unlocked(
        conn: &Connection,
    ) -> Result<HashMap<String, i64>, rusqlite::Error> {
        let mut stmt = conn.prepare("SELECT id, name FROM models;")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, i64>(0)?)))?;
        let mut map = HashMap::new();
        for row in rows {
            let (name, id) = row?;
            map.insert(name, id);
        }
        Ok(map)
    }

    pub fn cache_file_size_bytes(&self) -> i64 {
        let base = self.db_path.to_string_lossy();
        let candidates = [
            self.db_path.clone(),
            PathBuf::from(format!("{base}-wal")),
            PathBuf::from(format!("{base}-shm")),
        ];
        let mut total: i64 = 0;
        for path in &candidates {
            if let Ok(meta) = fs::metadata(path) {
                total += meta.len() as i64;
            }
        }
        total
    }

    pub fn fetch_menu_bar_summary(&self) -> MenuBarSummary {
        self.fetch_menu_bar_summary_at(Local::now())
    }

    pub fn fetch_menu_bar_summary_at(&self, now: DateTime<Local>) -> MenuBarSummary {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let today_date = now.date_naive();
        let today_start = local_start_of_day(today_date);
        let current_hour = now.hour();
        let today_end_exclusive = local_hour_start_plus(today_date, current_hour + 1);
        let tomorrow_start = local_start_of_day(today_date + Duration::days(1));
        let days7_start = local_start_of_day(today_date - Duration::days(6));

        let today_totals = Self::query_totals_unlocked(
            &conn,
            Some(today_start.timestamp()),
            Some(today_end_exclusive.timestamp()),
        );
        let days7_totals = Self::query_totals_unlocked(
            &conn,
            Some(days7_start.timestamp()),
            Some(tomorrow_start.timestamp()),
        );
        let indexed_count = Self::query_indexed_conversation_count_unlocked(&conn);

        MenuBarSummary {
            today_with_cache: today_totals.total_with_cache(),
            today_net: today_totals.net_total(),
            today_input: today_totals.input_tokens,
            today_output: today_totals.output_tokens,
            days7_with_cache: days7_totals.total_with_cache(),
            days7_net: days7_totals.net_total(),
            days7_input: days7_totals.input_tokens,
            days7_output: days7_totals.output_tokens,
            indexed_conversations: indexed_count,
            last_sync_duration_ms: 0.0,
        }
    }

    pub fn fetch_snapshot(&self, range: TimeRange) -> UsageSnapshot {
        self.fetch_snapshot_at(range, Local::now())
    }

    pub fn fetch_snapshot_at(&self, range: TimeRange, now: DateTime<Local>) -> UsageSnapshot {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let today_date = now.date_naive();
        let today_start = local_start_of_day(today_date);
        let current_hour = now.hour();
        let today_end_hour_label = format!("00:00 – {:02}:00", current_hour);
        let indexed_count = Self::query_indexed_conversation_count_unlocked(&conn);
        let cache_size = self.cache_file_size_bytes();

        let (start_ts, end_exclusive_ts) = match range {
            TimeRange::Today => {
                let end_dt = local_hour_start_plus(today_date, current_hour + 1);
                (Some(today_start.timestamp()), Some(end_dt.timestamp()))
            }
            TimeRange::Days7 => {
                let start_dt = local_start_of_day(today_date - Duration::days(6));
                let end_dt = local_start_of_day(today_date + Duration::days(1));
                (Some(start_dt.timestamp()), Some(end_dt.timestamp()))
            }
            TimeRange::Days30 => {
                let start_dt = local_start_of_day(today_date - Duration::days(29));
                let end_dt = local_start_of_day(today_date + Duration::days(1));
                (Some(start_dt.timestamp()), Some(end_dt.timestamp()))
            }
            TimeRange::All => (None, None),
        };

        let totals = Self::query_totals_unlocked(&conn, start_ts, end_exclusive_ts);
        let models = Self::query_model_stats_unlocked(&conn, start_ts, end_exclusive_ts);
        let hourly_rows = Self::query_hourly_rows_unlocked(&conn, start_ts, end_exclusive_ts);
        let trend = Self::build_trend(range, today_date, current_hour, &hourly_rows);

        UsageSnapshot {
            range,
            generated_at: now.timestamp(),
            totals,
            trend,
            models,
            indexed_conversation_count: indexed_count,
            cache_file_size_bytes: cache_size,
            today_end_hour_label,
        }
    }

    /// Exports CSV matching macOS `SQLiteStore.exportCSV` (no BOM prefix).
    pub fn export_csv(&self, range: TimeRange, metric_mode: MetricMode) -> String {
        self.export_csv_at_localized(range, metric_mode, Local::now(), ResolvedLanguage::ZhCn)
    }

    pub fn export_csv_localized(
        &self,
        range: TimeRange,
        metric_mode: MetricMode,
        lang: ResolvedLanguage,
    ) -> String {
        self.export_csv_at_localized(range, metric_mode, Local::now(), lang)
    }

    pub fn export_csv_at(
        &self,
        range: TimeRange,
        metric_mode: MetricMode,
        now: DateTime<Local>,
    ) -> String {
        self.export_csv_at_localized(range, metric_mode, now, ResolvedLanguage::ZhCn)
    }

    pub fn export_csv_at_localized(
        &self,
        range: TimeRange,
        metric_mode: MetricMode,
        now: DateTime<Local>,
        lang: ResolvedLanguage,
    ) -> String {
        let snapshot = self.fetch_snapshot_at(range, now);
        let mut lines = Vec::with_capacity(snapshot.trend.len() + 1);
        let header = match lang {
            ResolvedLanguage::ZhCn => format!(
                "时间,调用次数,新增输入,缓存读取,模型输出,净消耗,含缓存总计,当前口径({})",
                metric_mode.label_for(ResolvedLanguage::ZhCn)
            ),
            ResolvedLanguage::EnUs => format!(
                "Time,Calls,New Input,Cache Read,Output,Net Total,Total (w/ Cache),Active Metric ({})",
                metric_mode.label_for(ResolvedLanguage::EnUs)
            ),
        };
        lines.push(header);
        for point in &snapshot.trend {
            lines.push(format!(
                "{},{},{},{},{},{},{},{}",
                point.label,
                point.calls,
                point.input_tokens,
                point.cache_read_tokens,
                point.output_tokens,
                point.net_total(),
                point.total_with_cache(),
                point.value_for(metric_mode)
            ));
        }
        let mut out = lines.join("\n");
        out.push('\n');
        out
    }

    /// Exports CSV prefixed with UTF-8 BOM (`\u{FEFF}`) so Chinese headers render cleanly in Excel.
    pub fn export_csv_with_bom(&self, range: TimeRange, metric_mode: MetricMode) -> String {
        self.export_csv_with_bom_at_localized(
            range,
            metric_mode,
            Local::now(),
            ResolvedLanguage::ZhCn,
        )
    }

    pub fn export_csv_with_bom_localized(
        &self,
        range: TimeRange,
        metric_mode: MetricMode,
        lang: ResolvedLanguage,
    ) -> String {
        self.export_csv_with_bom_at_localized(range, metric_mode, Local::now(), lang)
    }

    pub fn export_csv_with_bom_at(
        &self,
        range: TimeRange,
        metric_mode: MetricMode,
        now: DateTime<Local>,
    ) -> String {
        self.export_csv_with_bom_at_localized(range, metric_mode, now, ResolvedLanguage::ZhCn)
    }

    pub fn export_csv_with_bom_at_localized(
        &self,
        range: TimeRange,
        metric_mode: MetricMode,
        now: DateTime<Local>,
        lang: ResolvedLanguage,
    ) -> String {
        let csv = self.export_csv_at_localized(range, metric_mode, now, lang);
        let mut out = String::with_capacity(csv.len() + 3);
        out.push('\u{FEFF}');
        out.push_str(&csv);
        out
    }

    fn build_trend(
        range: TimeRange,
        today_date: NaiveDate,
        current_hour: u32,
        hourly_rows: &[(i64, UsageDelta)],
    ) -> Vec<TrendPoint> {
        match range {
            TimeRange::Today => {
                // Strictly 00:00 through current_hour (inclusive); NEVER emit future hours.
                let mut by_hour: HashMap<i64, UsageDelta> = HashMap::with_capacity(hourly_rows.len());
                for &(hour_ts, delta) in hourly_rows {
                    by_hour.insert(hour_ts, delta);
                }
                let mut points = Vec::with_capacity((current_hour + 1) as usize);
                for h in 0..=current_hour {
                    let bucket_dt = local_hour_start_plus(today_date, h);
                    let bucket_ts = bucket_dt.timestamp();
                    let delta = by_hour.get(&bucket_ts).copied().unwrap_or_default();
                    points.push(TrendPoint::new(
                        bucket_ts,
                        bucket_ts,
                        format!("{:02}:00", h),
                        delta.calls,
                        delta.input_tokens,
                        delta.cache_read_tokens,
                        delta.output_tokens,
                    ));
                }
                points
            }
            TimeRange::Days7 => {
                let start_day = today_date - Duration::days(6);
                Self::build_daily_trend(start_day, today_date, hourly_rows)
            }
            TimeRange::Days30 => {
                let start_day = today_date - Duration::days(29);
                Self::build_daily_trend(start_day, today_date, hourly_rows)
            }
            TimeRange::All => {
                if let Some(&(first_hour_ts, _)) = hourly_rows.first() {
                    let earliest_day = epoch_to_local_date(first_hour_ts);
                    let last_hour_ts = hourly_rows
                        .last()
                        .map(|&(ts, _)| ts)
                        .unwrap_or(first_hour_ts);
                    let latest_data_day = epoch_to_local_date(last_hour_ts);
                    let end_day = today_date.max(latest_data_day);
                    Self::build_daily_trend(earliest_day, end_day, hourly_rows)
                } else {
                    Self::build_daily_trend(today_date, today_date, &[])
                }
            }
        }
    }

    fn build_daily_trend(
        start_day: NaiveDate,
        end_day: NaiveDate,
        hourly_rows: &[(i64, UsageDelta)],
    ) -> Vec<TrendPoint> {
        let mut by_day: HashMap<NaiveDate, UsageDelta> = HashMap::new();
        for &(hour_ts, delta) in hourly_rows {
            let day = epoch_to_local_date(hour_ts);
            by_day
                .entry(day)
                .and_modify(|e| e.add(delta))
                .or_insert(delta);
        }

        let mut points = Vec::new();
        let mut cursor = start_day;
        while cursor <= end_day {
            let day_ts = local_start_of_day(cursor).timestamp();
            let label = format!("{:02}-{:02}", cursor.month(), cursor.day());
            let delta = by_day.get(&cursor).copied().unwrap_or_default();
            points.push(TrendPoint::new(
                day_ts,
                day_ts,
                label,
                delta.calls,
                delta.input_tokens,
                delta.cache_read_tokens,
                delta.output_tokens,
            ));
            match cursor.succ_opt() {
                Some(next) if next > cursor => cursor = next,
                _ => break,
            }
        }
        points
    }

    fn query_indexed_conversation_count_unlocked(conn: &Connection) -> usize {
        conn.query_row(
            "SELECT COUNT(DISTINCT conv_id) FROM file_state;",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        .max(0) as usize
    }

    fn query_totals_unlocked(
        conn: &Connection,
        start_ts: Option<i64>,
        end_exclusive_ts: Option<i64>,
    ) -> TokenTotals {
        let (calls, input, cache_read, output) = match (start_ts, end_exclusive_ts) {
            (Some(s), Some(e)) => conn
                .query_row(
                    "SELECT COALESCE(SUM(calls), 0),
                            COALESCE(SUM(input_tokens), 0),
                            COALESCE(SUM(cache_read_tokens), 0),
                            COALESCE(SUM(output_tokens), 0)
                     FROM usage_hourly
                     WHERE hour_ts >= ?1 AND hour_ts < ?2;",
                    params![s, e],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .unwrap_or((0, 0, 0, 0)),
            _ => conn
                .query_row(
                    "SELECT COALESCE(SUM(calls), 0),
                            COALESCE(SUM(input_tokens), 0),
                            COALESCE(SUM(cache_read_tokens), 0),
                            COALESCE(SUM(output_tokens), 0)
                     FROM usage_hourly;",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .unwrap_or((0, 0, 0, 0)),
        };

        let conv_count: i64 = match (start_ts, end_exclusive_ts) {
            (Some(s), Some(e)) => conn
                .query_row(
                    "SELECT COUNT(DISTINCT conv_id)
                     FROM conv_hourly
                     WHERE hour_ts >= ?1 AND hour_ts < ?2;",
                    params![s, e],
                    |row| row.get(0),
                )
                .unwrap_or(0),
            _ => conn
                .query_row("SELECT COUNT(DISTINCT conv_id) FROM conv_hourly;", [], |row| {
                    row.get(0)
                })
                .unwrap_or(0),
        };

        TokenTotals::new(calls, conv_count.max(0) as usize, input, cache_read, output)
    }

    fn query_model_stats_unlocked(
        conn: &Connection,
        start_ts: Option<i64>,
        end_exclusive_ts: Option<i64>,
    ) -> Vec<ModelStat> {
        let mut results = Vec::new();
        let mapper = |row: &rusqlite::Row<'_>| -> rusqlite::Result<ModelStat> {
            let raw_name: String = row.get(0)?;
            Ok(ModelStat::new(
                raw_name.clone(),
                ModelNameMapper::display_name(&raw_name),
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        };

        if let (Some(s), Some(e)) = (start_ts, end_exclusive_ts) {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT m.name,
                        SUM(u.calls),
                        SUM(u.input_tokens),
                        SUM(u.cache_read_tokens),
                        SUM(u.output_tokens)
                 FROM usage_hourly u
                 JOIN models m ON m.id = u.model_id
                 WHERE u.hour_ts >= ?1 AND u.hour_ts < ?2
                 GROUP BY m.id
                 ORDER BY (SUM(u.input_tokens) + SUM(u.cache_read_tokens) + SUM(u.output_tokens)) DESC, m.name ASC;",
            ) {
                if let Ok(rows) = stmt.query_map(params![s, e], mapper) {
                    for stat in rows.flatten() {
                        results.push(stat);
                    }
                }
            }
        } else if let Ok(mut stmt) = conn.prepare(
            "SELECT m.name,
                    SUM(u.calls),
                    SUM(u.input_tokens),
                    SUM(u.cache_read_tokens),
                    SUM(u.output_tokens)
             FROM usage_hourly u
             JOIN models m ON m.id = u.model_id
             GROUP BY m.id
             ORDER BY (SUM(u.input_tokens) + SUM(u.cache_read_tokens) + SUM(u.output_tokens)) DESC, m.name ASC;",
        ) {
            if let Ok(rows) = stmt.query_map([], mapper) {
                for stat in rows.flatten() {
                    results.push(stat);
                }
            }
        }

        results
    }

    fn query_hourly_rows_unlocked(
        conn: &Connection,
        start_ts: Option<i64>,
        end_exclusive_ts: Option<i64>,
    ) -> Vec<(i64, UsageDelta)> {
        let mut rows_out = Vec::new();
        let mapper = |row: &rusqlite::Row<'_>| -> rusqlite::Result<(i64, UsageDelta)> {
            Ok((
                row.get(0)?,
                UsageDelta::new(row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?),
            ))
        };

        if let (Some(s), Some(e)) = (start_ts, end_exclusive_ts) {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT hour_ts,
                        SUM(calls),
                        SUM(input_tokens),
                        SUM(cache_read_tokens),
                        SUM(output_tokens)
                 FROM usage_hourly
                 WHERE hour_ts >= ?1 AND hour_ts < ?2
                 GROUP BY hour_ts
                 ORDER BY hour_ts ASC;",
            ) {
                if let Ok(rows) = stmt.query_map(params![s, e], mapper) {
                    for row in rows.flatten() {
                        rows_out.push(row);
                    }
                }
            }
        } else if let Ok(mut stmt) = conn.prepare(
            "SELECT hour_ts,
                    SUM(calls),
                    SUM(input_tokens),
                    SUM(cache_read_tokens),
                    SUM(output_tokens)
             FROM usage_hourly
             GROUP BY hour_ts
             ORDER BY hour_ts ASC;",
        ) {
            if let Ok(rows) = stmt.query_map([], mapper) {
                for row in rows.flatten() {
                    rows_out.push(row);
                }
            }
        }

        rows_out
    }
}

fn local_start_of_day(date: NaiveDate) -> DateTime<Local> {
    let naive = date
        .and_hms_opt(0, 0, 0)
        .expect("00:00:00 is always valid");
    Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| Local.from_local_datetime(&naive).latest())
        .unwrap_or_else(Local::now)
}

fn local_hour_start_plus(date: NaiveDate, hour: u32) -> DateTime<Local> {
    if hour < 24 {
        let naive = date
            .and_hms_opt(hour, 0, 0)
            .expect("valid hour 0..24");
        Local
            .from_local_datetime(&naive)
            .earliest()
            .or_else(|| Local.from_local_datetime(&naive).latest())
            .unwrap_or_else(|| local_start_of_day(date) + Duration::hours(hour as i64))
    } else {
        let extra_days = (hour / 24) as i64;
        let rem_hour = hour % 24;
        local_hour_start_plus(date + Duration::days(extra_days), rem_hour)
    }
}

fn epoch_to_local_date(epoch_seconds: i64) -> NaiveDate {
    DateTime::from_timestamp(epoch_seconds, 0)
        .map(|dt| dt.with_timezone(&Local).date_naive())
        .unwrap_or_else(|| Local::now().date_naive())
}
