import Foundation
import SQLite3

public enum SQLiteStoreError: Error, Sendable {
    case openFailed(String)
    case executeFailed(String)
    case prepareFailed(String)
}

public final class SQLiteStore: @unchecked Sendable {
    public static var defaultDBPath: String {
        let base = NSSearchPathForDirectoriesInDomains(.applicationSupportDirectory, .userDomainMask, true).first
            ?? (NSHomeDirectory() + "/Library/Application Support")
        return base + "/AgyTokenMonitor/cache.sqlite"
    }

    public let dbPath: String
    private var db: OpaquePointer?
    private let lock = NSLock()
    private static let transient = unsafeBitCast(-1, to: sqlite3_destructor_type.self)

    public init(dbPath: String = SQLiteStore.defaultDBPath) {
        self.dbPath = dbPath
        let dir = (dbPath as NSString).deletingLastPathComponent
        if !dir.isEmpty && dir != "." {
            try? FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        }

        var handle: OpaquePointer?
        let rc = sqlite3_open_v2(
            dbPath,
            &handle,
            SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_FULLMUTEX,
            nil
        )
        guard rc == SQLITE_OK, let opened = handle else {
            if let handle { sqlite3_close(handle) }
            self.db = nil
            return
        }
        self.db = opened

        try? configurePragmas()
        try? createSchema()
    }

    deinit {
        lock.lock()
        if let db {
            sqlite3_close_v2(db)
            self.db = nil
        }
        lock.unlock()
    }

    private func configurePragmas() throws {
        try execUnlocked("PRAGMA cache_size = -512;")
        try execUnlocked("PRAGMA journal_mode = WAL;")
        try execUnlocked("PRAGMA synchronous = NORMAL;")
        try execUnlocked("PRAGMA temp_store = FILE;")
        try execUnlocked("PRAGMA busy_timeout = 5000;")
    }

    private func createSchema() throws {
        let sql = """
        CREATE TABLE IF NOT EXISTS file_state (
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
        );
        """
        try execUnlocked(sql)
    }

    private func execUnlocked(_ sql: String) throws {
        guard let db else { throw SQLiteStoreError.executeFailed("Database closed") }
        var errPtr: UnsafeMutablePointer<CChar>?
        let rc = sqlite3_exec(db, sql, nil, nil, &errPtr)
        if rc != SQLITE_OK {
            let msg = errPtr.map { String(cString: $0) } ?? "SQLite error \(rc)"
            if let errPtr { sqlite3_free(errPtr) }
            throw SQLiteStoreError.executeFailed(msg)
        }
    }

    public func resetAll() {
        lock.lock()
        defer { lock.unlock() }
        try? execUnlocked("""
            BEGIN IMMEDIATE;
            DELETE FROM file_state;
            DELETE FROM usage_hourly;
            DELETE FROM conv_hourly;
            DELETE FROM models;
            COMMIT;
            """)
        try? execUnlocked("PRAGMA wal_checkpoint(TRUNCATE);")
    }

    public func loadFileStates() -> [String: FileState] {
        lock.lock()
        defer { lock.unlock() }
        guard let db else { return [:] }

        let sql = "SELECT path, conv_id, file_size, last_offset, mtime FROM file_state;"
        var stmt: OpaquePointer?
        guard sqlite3_prepare_v2(db, sql, -1, &stmt, nil) == SQLITE_OK else { return [:] }
        defer { sqlite3_finalize(stmt) }

        var states: [String: FileState] = [:]
        while sqlite3_step(stmt) == SQLITE_ROW {
            guard let pathCStr = sqlite3_column_text(stmt, 0),
                  let convCStr = sqlite3_column_text(stmt, 1) else { continue }
            let path = String(cString: pathCStr)
            let convId = String(cString: convCStr)
            let fileSize = sqlite3_column_int64(stmt, 2)
            let lastOffset = sqlite3_column_int64(stmt, 3)
            let mtime = sqlite3_column_double(stmt, 4)
            states[path] = FileState(
                path: path,
                convId: convId,
                fileSize: fileSize,
                lastOffset: lastOffset,
                mtime: mtime
            )
        }
        return states
    }

    public func applyBatch(_ batch: ScanBatch) throws {
        if batch.isEmpty { return }
        lock.lock()
        defer { lock.unlock() }
        guard let db else { throw SQLiteStoreError.executeFailed("Database closed") }

        try execUnlocked("BEGIN IMMEDIATE;")
        do {
            var modelCache = loadModelIDsUnlocked()

            // Upsert models first
            if !batch.deltas.isEmpty {
                var insertModelStmt: OpaquePointer?
                guard sqlite3_prepare_v2(db, "INSERT OR IGNORE INTO models(name) VALUES(?);", -1, &insertModelStmt, nil) == SQLITE_OK else {
                    throw SQLiteStoreError.prepareFailed("insertModelStmt")
                }
                defer { sqlite3_finalize(insertModelStmt) }

                var selectModelStmt: OpaquePointer?
                guard sqlite3_prepare_v2(db, "SELECT id FROM models WHERE name = ?;", -1, &selectModelStmt, nil) == SQLITE_OK else {
                    throw SQLiteStoreError.prepareFailed("selectModelStmt")
                }
                defer { sqlite3_finalize(selectModelStmt) }

                for key in batch.deltas.keys {
                    if modelCache[key.model] != nil { continue }
                    sqlite3_reset(insertModelStmt)
                    sqlite3_clear_bindings(insertModelStmt)
                    sqlite3_bind_text(insertModelStmt, 1, key.model, -1, Self.transient)
                    sqlite3_step(insertModelStmt)

                    sqlite3_reset(selectModelStmt)
                    sqlite3_clear_bindings(selectModelStmt)
                    sqlite3_bind_text(selectModelStmt, 1, key.model, -1, Self.transient)
                    if sqlite3_step(selectModelStmt) == SQLITE_ROW {
                        modelCache[key.model] = sqlite3_column_int64(selectModelStmt, 0)
                    }
                }

                // Atomic incremental upsert into usage_hourly
                let upsertUsageSQL = """
                    INSERT INTO usage_hourly(hour_ts, model_id, calls, input_tokens, cache_read_tokens, output_tokens)
                    VALUES(?, ?, ?, ?, ?, ?)
                    ON CONFLICT(hour_ts, model_id) DO UPDATE SET
                        calls = calls + excluded.calls,
                        input_tokens = input_tokens + excluded.input_tokens,
                        cache_read_tokens = cache_read_tokens + excluded.cache_read_tokens,
                        output_tokens = output_tokens + excluded.output_tokens;
                    """
                var usageStmt: OpaquePointer?
                guard sqlite3_prepare_v2(db, upsertUsageSQL, -1, &usageStmt, nil) == SQLITE_OK else {
                    throw SQLiteStoreError.prepareFailed("usageStmt")
                }
                defer { sqlite3_finalize(usageStmt) }

                for (key, delta) in batch.deltas {
                    guard let modelId = modelCache[key.model] else { continue }
                    sqlite3_reset(usageStmt)
                    sqlite3_clear_bindings(usageStmt)
                    sqlite3_bind_int64(usageStmt, 1, key.hourTs)
                    sqlite3_bind_int64(usageStmt, 2, modelId)
                    sqlite3_bind_int64(usageStmt, 3, delta.calls)
                    sqlite3_bind_int64(usageStmt, 4, delta.inputTokens)
                    sqlite3_bind_int64(usageStmt, 5, delta.cacheReadTokens)
                    sqlite3_bind_int64(usageStmt, 6, delta.outputTokens)
                    let stepRc = sqlite3_step(usageStmt)
                    if stepRc != SQLITE_DONE {
                        throw SQLiteStoreError.executeFailed("usage_hourly upsert failed: \(stepRc)")
                    }
                }
            }

            // Upsert conv_hourly
            if !batch.convHours.isEmpty {
                var convStmt: OpaquePointer?
                guard sqlite3_prepare_v2(db, "INSERT OR IGNORE INTO conv_hourly(hour_ts, conv_id) VALUES(?, ?);", -1, &convStmt, nil) == SQLITE_OK else {
                    throw SQLiteStoreError.prepareFailed("convStmt")
                }
                defer { sqlite3_finalize(convStmt) }

                for item in batch.convHours {
                    sqlite3_reset(convStmt)
                    sqlite3_clear_bindings(convStmt)
                    sqlite3_bind_int64(convStmt, 1, item.hourTs)
                    sqlite3_bind_text(convStmt, 2, item.convId, -1, Self.transient)
                    sqlite3_step(convStmt)
                }
            }

            // Upsert file_state
            if !batch.updatedFiles.isEmpty {
                let fileSQL = """
                    INSERT INTO file_state(path, conv_id, file_size, last_offset, mtime)
                    VALUES(?, ?, ?, ?, ?)
                    ON CONFLICT(path) DO UPDATE SET
                        conv_id = excluded.conv_id,
                        file_size = excluded.file_size,
                        last_offset = excluded.last_offset,
                        mtime = excluded.mtime;
                    """
                var fileStmt: OpaquePointer?
                guard sqlite3_prepare_v2(db, fileSQL, -1, &fileStmt, nil) == SQLITE_OK else {
                    throw SQLiteStoreError.prepareFailed("fileStmt")
                }
                defer { sqlite3_finalize(fileStmt) }

                for state in batch.updatedFiles {
                    sqlite3_reset(fileStmt)
                    sqlite3_clear_bindings(fileStmt)
                    sqlite3_bind_text(fileStmt, 1, state.path, -1, Self.transient)
                    sqlite3_bind_text(fileStmt, 2, state.convId, -1, Self.transient)
                    sqlite3_bind_int64(fileStmt, 3, state.fileSize)
                    sqlite3_bind_int64(fileStmt, 4, state.lastOffset)
                    sqlite3_bind_double(fileStmt, 5, state.mtime)
                    let stepRc = sqlite3_step(fileStmt)
                    if stepRc != SQLITE_DONE {
                        throw SQLiteStoreError.executeFailed("file_state upsert failed: \(stepRc)")
                    }
                }
            }

            try execUnlocked("COMMIT;")
        } catch {
            try? execUnlocked("ROLLBACK;")
            throw error
        }
    }

    private func loadModelIDsUnlocked() -> [String: Int64] {
        guard let db else { return [:] }
        var stmt: OpaquePointer?
        guard sqlite3_prepare_v2(db, "SELECT id, name FROM models;", -1, &stmt, nil) == SQLITE_OK else { return [:] }
        defer { sqlite3_finalize(stmt) }
        var map: [String: Int64] = [:]
        while sqlite3_step(stmt) == SQLITE_ROW {
            let id = sqlite3_column_int64(stmt, 0)
            if let namePtr = sqlite3_column_text(stmt, 1) {
                map[String(cString: namePtr)] = id
            }
        }
        return map
    }

    public func cacheFileSizeBytes() -> Int64 {
        let fm = FileManager.default
        let paths = [dbPath, dbPath + "-wal", dbPath + "-shm"]
        var total: Int64 = 0
        for p in paths {
            if let attrs = try? fm.attributesOfItem(atPath: p),
               let size = attrs[.size] as? NSNumber {
                total += size.int64Value
            }
        }
        return total
    }

    public func fetchMenuBarSummary(now: Date = Date()) -> MenuBarSummary {
        lock.lock()
        defer { lock.unlock() }
        guard db != nil else { return .empty }

        let cal = Calendar.current
        let todayStart = cal.startOfDay(for: now)
        let currentHour = cal.component(.hour, from: now)
        let todayEndExclusive = cal.date(byAdding: .hour, value: currentHour + 1, to: todayStart)
            ?? todayStart.addingTimeInterval(Double((currentHour + 1) * 3600))
        let tomorrowStart = cal.date(byAdding: .day, value: 1, to: todayStart)
            ?? todayStart.addingTimeInterval(86400)
        let days7Start = cal.date(byAdding: .day, value: -6, to: todayStart)
            ?? todayStart.addingTimeInterval(-6 * 86400)

        let todayTotals = queryTotalsUnlocked(
            startTs: Int64(todayStart.timeIntervalSince1970),
            endExclusiveTs: Int64(todayEndExclusive.timeIntervalSince1970)
        )
        let days7Totals = queryTotalsUnlocked(
            startTs: Int64(days7Start.timeIntervalSince1970),
            endExclusiveTs: Int64(tomorrowStart.timeIntervalSince1970)
        )
        let indexedCount = queryIndexedConversationCountUnlocked()

        return MenuBarSummary(
            todayWithCache: todayTotals.totalWithCache,
            todayNet: todayTotals.netTotal,
            todayInput: todayTotals.inputTokens,
            todayOutput: todayTotals.outputTokens,
            days7WithCache: days7Totals.totalWithCache,
            days7Net: days7Totals.netTotal,
            days7Input: days7Totals.inputTokens,
            days7Output: days7Totals.outputTokens,
            indexedConversations: indexedCount,
            lastSyncDurationMs: 0
        )
    }

    public func fetchSnapshot(
        range: TimeRange,
        language: ResolvedLanguage = .zhHans,
        now: Date = Date()
    ) -> UsageSnapshot {
        lock.lock()
        defer { lock.unlock() }

        let cal = Calendar.current
        let todayStart = cal.startOfDay(for: now)
        let currentHour = cal.component(.hour, from: now)
        let todayEndHourLabel = String(format: "00:00 – %02d:00", currentHour)
        let indexedCount = queryIndexedConversationCountUnlocked()
        let cacheSize = cacheFileSizeBytes()

        let startTs: Int64?
        let endExclusiveTs: Int64?

        switch range {
        case .today:
            let endDate = cal.date(byAdding: .hour, value: currentHour + 1, to: todayStart)
                ?? todayStart.addingTimeInterval(Double((currentHour + 1) * 3600))
            startTs = Int64(todayStart.timeIntervalSince1970)
            endExclusiveTs = Int64(endDate.timeIntervalSince1970)

        case .days7:
            let startDate = cal.date(byAdding: .day, value: -6, to: todayStart) ?? todayStart
            let endDate = cal.date(byAdding: .day, value: 1, to: todayStart) ?? todayStart.addingTimeInterval(86400)
            startTs = Int64(startDate.timeIntervalSince1970)
            endExclusiveTs = Int64(endDate.timeIntervalSince1970)

        case .days30:
            let startDate = cal.date(byAdding: .day, value: -29, to: todayStart) ?? todayStart
            let endDate = cal.date(byAdding: .day, value: 1, to: todayStart) ?? todayStart.addingTimeInterval(86400)
            startTs = Int64(startDate.timeIntervalSince1970)
            endExclusiveTs = Int64(endDate.timeIntervalSince1970)

        case .all:
            startTs = nil
            endExclusiveTs = nil
        }

        let totals = queryTotalsUnlocked(startTs: startTs, endExclusiveTs: endExclusiveTs)
        let models = queryModelStatsUnlocked(startTs: startTs, endExclusiveTs: endExclusiveTs, language: language)
        let hourlyRows = queryHourlyRowsUnlocked(startTs: startTs, endExclusiveTs: endExclusiveTs)
        let trend = buildTrend(
            range: range,
            now: now,
            todayStart: todayStart,
            currentHour: currentHour,
            hourlyRows: hourlyRows,
            calendar: cal
        )

        return UsageSnapshot(
            range: range,
            generatedAt: now,
            totals: totals,
            trend: trend,
            models: models,
            indexedConversationCount: indexedCount,
            cacheFileSizeBytes: cacheSize,
            todayEndHourLabel: todayEndHourLabel
        )
    }

    public func exportCSV(
        range: TimeRange,
        metricMode: MetricMode,
        language: ResolvedLanguage = .zhHans,
        now: Date = Date()
    ) -> String {
        let snapshot = fetchSnapshot(range: range, language: language, now: now)
        var lines: [String] = []
        lines.reserveCapacity(snapshot.trend.count + 2)
        lines.append(L10n.csvHeader(metricMode: metricMode, in: language))
        for point in snapshot.trend {
            lines.append("\(point.label),\(point.calls),\(point.inputTokens),\(point.cacheReadTokens),\(point.outputTokens),\(point.netTotal),\(point.totalWithCache),\(point.value(for: metricMode))")
        }
        return lines.joined(separator: "\n") + "\n"
    }

    private func buildTrend(
        range: TimeRange,
        now: Date,
        todayStart: Date,
        currentHour: Int,
        hourlyRows: [(hourTs: Int64, delta: UsageDelta)],
        calendar: Calendar
    ) -> [TrendPoint] {
        switch range {
        case .today:
            // Strictly 00:00 through currentHour (inclusive); NEVER emit future hours.
            var byHour: [Int64: UsageDelta] = [:]
            for row in hourlyRows {
                byHour[row.hourTs] = row.delta
            }
            var points: [TrendPoint] = []
            points.reserveCapacity(currentHour + 1)
            for h in 0...currentHour {
                let bucketDate = calendar.date(byAdding: .hour, value: h, to: todayStart)
                    ?? todayStart.addingTimeInterval(Double(h * 3600))
                let bucketTs = Int64(bucketDate.timeIntervalSince1970)
                let delta = byHour[bucketTs] ?? UsageDelta()
                points.append(TrendPoint(
                    id: bucketTs,
                    date: bucketDate,
                    label: String(format: "%02d:00", h),
                    calls: delta.calls,
                    inputTokens: delta.inputTokens,
                    cacheReadTokens: delta.cacheReadTokens,
                    outputTokens: delta.outputTokens
                ))
            }
            return points

        case .days7:
            let startDay = calendar.date(byAdding: .day, value: -6, to: todayStart) ?? todayStart
            return buildDailyTrend(startDay: startDay, endDay: todayStart, hourlyRows: hourlyRows, calendar: calendar)

        case .days30:
            let startDay = calendar.date(byAdding: .day, value: -29, to: todayStart) ?? todayStart
            return buildDailyTrend(startDay: startDay, endDay: todayStart, hourlyRows: hourlyRows, calendar: calendar)

        case .all:
            if let firstHourTs = hourlyRows.first?.hourTs {
                let earliestDate = Date(timeIntervalSince1970: TimeInterval(firstHourTs))
                let startDay = calendar.startOfDay(for: earliestDate)
                let lastHourTs = hourlyRows.last?.hourTs ?? firstHourTs
                let latestDataDay = calendar.startOfDay(for: Date(timeIntervalSince1970: TimeInterval(lastHourTs)))
                let endDay = max(todayStart, latestDataDay)
                return buildDailyTrend(startDay: startDay, endDay: endDay, hourlyRows: hourlyRows, calendar: calendar)
            } else {
                return buildDailyTrend(startDay: todayStart, endDay: todayStart, hourlyRows: [], calendar: calendar)
            }
        }
    }

    private func buildDailyTrend(
        startDay: Date,
        endDay: Date,
        hourlyRows: [(hourTs: Int64, delta: UsageDelta)],
        calendar: Calendar
    ) -> [TrendPoint] {
        var byDay: [Int64: UsageDelta] = [:]
        for row in hourlyRows {
            let d = calendar.startOfDay(for: Date(timeIntervalSince1970: TimeInterval(row.hourTs)))
            let dayTs = Int64(d.timeIntervalSince1970)
            if var existing = byDay[dayTs] {
                existing.add(row.delta)
                byDay[dayTs] = existing
            } else {
                byDay[dayTs] = row.delta
            }
        }

        var points: [TrendPoint] = []
        var cursor = startDay
        while cursor <= endDay {
            let dayTs = Int64(cursor.timeIntervalSince1970)
            let comps = calendar.dateComponents([.month, .day], from: cursor)
            let label = String(format: "%02d-%02d", comps.month ?? 1, comps.day ?? 1)
            let delta = byDay[dayTs] ?? UsageDelta()
            points.append(TrendPoint(
                id: dayTs,
                date: cursor,
                label: label,
                calls: delta.calls,
                inputTokens: delta.inputTokens,
                cacheReadTokens: delta.cacheReadTokens,
                outputTokens: delta.outputTokens
            ))
            guard let nextDay = calendar.date(byAdding: .day, value: 1, to: cursor), nextDay > cursor else {
                break
            }
            cursor = nextDay
        }
        return points
    }

    private func queryIndexedConversationCountUnlocked() -> Int {
        guard let db else { return 0 }
        var stmt: OpaquePointer?
        guard sqlite3_prepare_v2(db, "SELECT COUNT(DISTINCT conv_id) FROM file_state;", -1, &stmt, nil) == SQLITE_OK else {
            return 0
        }
        defer { sqlite3_finalize(stmt) }
        if sqlite3_step(stmt) == SQLITE_ROW {
            return Int(sqlite3_column_int64(stmt, 0))
        }
        return 0
    }

    private func queryTotalsUnlocked(startTs: Int64?, endExclusiveTs: Int64?) -> TokenTotals {
        guard let db else { return .zero }

        let whereClause: String
        if startTs != nil && endExclusiveTs != nil {
            whereClause = "WHERE hour_ts >= ? AND hour_ts < ?"
        } else {
            whereClause = ""
        }

        let usageSQL = """
            SELECT COALESCE(SUM(calls), 0),
                   COALESCE(SUM(input_tokens), 0),
                   COALESCE(SUM(cache_read_tokens), 0),
                   COALESCE(SUM(output_tokens), 0)
            FROM usage_hourly \(whereClause);
            """

        var calls: Int64 = 0
        var input: Int64 = 0
        var cacheRead: Int64 = 0
        var output: Int64 = 0

        var usageStmt: OpaquePointer?
        if sqlite3_prepare_v2(db, usageSQL, -1, &usageStmt, nil) == SQLITE_OK {
            defer { sqlite3_finalize(usageStmt) }
            if let s = startTs, let e = endExclusiveTs {
                sqlite3_bind_int64(usageStmt, 1, s)
                sqlite3_bind_int64(usageStmt, 2, e)
            }
            if sqlite3_step(usageStmt) == SQLITE_ROW {
                calls = sqlite3_column_int64(usageStmt, 0)
                input = sqlite3_column_int64(usageStmt, 1)
                cacheRead = sqlite3_column_int64(usageStmt, 2)
                output = sqlite3_column_int64(usageStmt, 3)
            }
        }

        let convSQL = "SELECT COUNT(DISTINCT conv_id) FROM conv_hourly \(whereClause);"
        var convCount = 0
        var convStmt: OpaquePointer?
        if sqlite3_prepare_v2(db, convSQL, -1, &convStmt, nil) == SQLITE_OK {
            defer { sqlite3_finalize(convStmt) }
            if let s = startTs, let e = endExclusiveTs {
                sqlite3_bind_int64(convStmt, 1, s)
                sqlite3_bind_int64(convStmt, 2, e)
            }
            if sqlite3_step(convStmt) == SQLITE_ROW {
                convCount = Int(sqlite3_column_int64(convStmt, 0))
            }
        }

        return TokenTotals(
            calls: calls,
            conversations: convCount,
            inputTokens: input,
            cacheReadTokens: cacheRead,
            outputTokens: output
        )
    }

    private func queryModelStatsUnlocked(
        startTs: Int64?,
        endExclusiveTs: Int64?,
        language: ResolvedLanguage
    ) -> [ModelStat] {
        guard let db else { return [] }
        let whereClause = (startTs != nil && endExclusiveTs != nil) ? "WHERE u.hour_ts >= ? AND u.hour_ts < ?" : ""
        let sql = """
            SELECT m.name,
                   SUM(u.calls),
                   SUM(u.input_tokens),
                   SUM(u.cache_read_tokens),
                   SUM(u.output_tokens)
            FROM usage_hourly u
            JOIN models m ON m.id = u.model_id
            \(whereClause)
            GROUP BY m.id
            ORDER BY (SUM(u.input_tokens) + SUM(u.cache_read_tokens) + SUM(u.output_tokens)) DESC, m.name ASC;
            """
        var stmt: OpaquePointer?
        guard sqlite3_prepare_v2(db, sql, -1, &stmt, nil) == SQLITE_OK else { return [] }
        defer { sqlite3_finalize(stmt) }
        if let s = startTs, let e = endExclusiveTs {
            sqlite3_bind_int64(stmt, 1, s)
            sqlite3_bind_int64(stmt, 2, e)
        }

        var results: [ModelStat] = []
        while sqlite3_step(stmt) == SQLITE_ROW {
            guard let namePtr = sqlite3_column_text(stmt, 0) else { continue }
            let rawName = String(cString: namePtr)
            results.append(ModelStat(
                id: rawName,
                displayName: ModelNameMapper.displayName(for: rawName, language: language),
                calls: sqlite3_column_int64(stmt, 1),
                inputTokens: sqlite3_column_int64(stmt, 2),
                cacheReadTokens: sqlite3_column_int64(stmt, 3),
                outputTokens: sqlite3_column_int64(stmt, 4)
            ))
        }
        return results
    }

    private func queryHourlyRowsUnlocked(startTs: Int64?, endExclusiveTs: Int64?) -> [(hourTs: Int64, delta: UsageDelta)] {
        guard let db else { return [] }
        let whereClause = (startTs != nil && endExclusiveTs != nil) ? "WHERE hour_ts >= ? AND hour_ts < ?" : ""
        let sql = """
            SELECT hour_ts,
                   SUM(calls),
                   SUM(input_tokens),
                   SUM(cache_read_tokens),
                   SUM(output_tokens)
            FROM usage_hourly
            \(whereClause)
            GROUP BY hour_ts
            ORDER BY hour_ts ASC;
            """
        var stmt: OpaquePointer?
        guard sqlite3_prepare_v2(db, sql, -1, &stmt, nil) == SQLITE_OK else { return [] }
        defer { sqlite3_finalize(stmt) }
        if let s = startTs, let e = endExclusiveTs {
            sqlite3_bind_int64(stmt, 1, s)
            sqlite3_bind_int64(stmt, 2, e)
        }

        var rows: [(hourTs: Int64, delta: UsageDelta)] = []
        while sqlite3_step(stmt) == SQLITE_ROW {
            let hourTs = sqlite3_column_int64(stmt, 0)
            let delta = UsageDelta(
                calls: sqlite3_column_int64(stmt, 1),
                inputTokens: sqlite3_column_int64(stmt, 2),
                cacheReadTokens: sqlite3_column_int64(stmt, 3),
                outputTokens: sqlite3_column_int64(stmt, 4)
            )
            rows.append((hourTs: hourTs, delta: delta))
        }
        return rows
    }
}
