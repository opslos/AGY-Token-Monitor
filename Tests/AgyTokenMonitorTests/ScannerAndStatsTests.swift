import Foundation
import Testing
@testable import AgyTokenMonitorCore

@Suite("Scanner and Stats Tests")
struct ScannerAndStatsTests {
    // MARK: - Test Fixture

    private struct TempWorkspace {
        let root: URL
        let brainRoot: URL
        let dbPath: String

        init() throws {
            let base = FileManager.default.temporaryDirectory
                .appendingPathComponent("AgyTokenMonitorTests-\(UUID().uuidString)", isDirectory: true)
            try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
            self.root = base
            self.brainRoot = base.appendingPathComponent("brain", isDirectory: true)
            try FileManager.default.createDirectory(at: brainRoot, withIntermediateDirectories: true)
            self.dbPath = base.appendingPathComponent("cache.sqlite").path
        }

        func cleanup() {
            try? FileManager.default.removeItem(at: root)
        }

        func makeTranscriptURL(conversationID: String, filename: String = "transcript.jsonl") throws -> URL {
            let logsDir = brainRoot
                .appendingPathComponent(conversationID, isDirectory: true)
                .appendingPathComponent(".system_generated", isDirectory: true)
                .appendingPathComponent("logs", isDirectory: true)
            try FileManager.default.createDirectory(at: logsDir, withIntermediateDirectories: true)
            return logsDir.appendingPathComponent(filename)
        }
    }

    // MARK: - Helpers

    private func utcISO8601(_ date: Date, fractionalSeconds: Bool = false) -> String {
        let formatter = ISO8601DateFormatter()
        formatter.timeZone = TimeZone(secondsFromGMT: 0)
        formatter.formatOptions = fractionalSeconds
            ? [.withInternetDateTime, .withFractionalSeconds]
            : [.withInternetDateTime]
        return formatter.string(from: date)
    }

    private func localDate(year: Int, month: Int, day: Int, hour: Int, minute: Int, second: Int = 0) -> Date {
        var comps = DateComponents()
        comps.calendar = Calendar.current
        comps.timeZone = TimeZone.current
        comps.year = year
        comps.month = month
        comps.day = day
        comps.hour = hour
        comps.minute = minute
        comps.second = second
        return comps.date!
    }

    private func makeTokenLine(
        stepIndex: Int,
        createdAt: Date,
        model: String,
        input: Int64,
        cacheRead: Int64,
        output: Int64,
        fractionalSeconds: Bool = false,
        extraPayloadLength: Int = 0
    ) -> String {
        let ts = utcISO8601(createdAt, fractionalSeconds: fractionalSeconds)
        let padding = extraPayloadLength > 0 ? String(repeating: "x", count: extraPayloadLength) : ""
        let thinkingField = padding.isEmpty ? "" : ",\"thinking\":\"\(padding)\""
        return "{\"step_index\":\(stepIndex),\"source\":\"MODEL\",\"type\":\"PLANNER_RESPONSE\",\"status\":\"DONE\",\"created_at\":\"\(ts)\",\"model\":\"\(model)\",\"input_tokens\":\(input),\"cache_read_tokens\":\(cacheRead),\"output_tokens\":\(output)\(thinkingField)}\n"
    }

    private func makeGenericLine(stepIndex: Int, createdAt: Date, payloadLength: Int) -> String {
        let ts = utcISO8601(createdAt)
        let content = String(repeating: "A", count: max(0, payloadLength))
        return "{\"step_index\":\(stepIndex),\"source\":\"MODEL\",\"type\":\"GENERIC\",\"status\":\"DONE\",\"created_at\":\"\(ts)\",\"content\":\"\(content)\"}\n"
    }

    private func syncCoordinator(_ coordinator: UsageCoordinator, forceRebuild: Bool = false) async -> MenuBarSummary {
        await withCheckedContinuation { continuation in
            coordinator.triggerSync(forceRebuild: forceRebuild) { summary in
                continuation.resume(returning: summary)
            }
        }
    }

    // MARK: - (a) Streaming 64KB Chunk Boundary & Incremental Append

    @Test("Streaming 64KB chunk boundary & incremental append without double counting")
    func streaming64KBChunkBoundaryAndIncrementalScan() async throws {
        let ws = try TempWorkspace()
        defer { ws.cleanup() }

        let baseDate = localDate(year: 2026, month: 12, day: 29, hour: 10, minute: 0)
        let transcriptURL = try ws.makeTranscriptURL(conversationID: "conv-chunk-64k")
        let fullTranscriptURL = try ws.makeTranscriptURL(conversationID: "conv-chunk-64k", filename: "transcript_full.jsonl")

        // transcript_full.jsonl MUST be ignored by the scanner
        let ignoredLine = makeTokenLine(
            stepIndex: 999,
            createdAt: baseDate,
            model: "gemini-4-neon-high",
            input: 9_999_999,
            cacheRead: 9_999_999,
            output: 9_999_999
        )
        try Data(ignoredLine.utf8).write(to: fullTranscriptURL)

        var content = Data()

        // Turn 1: near beginning of file
        let line1 = makeTokenLine(
            stepIndex: 1,
            createdAt: baseDate,
            model: "gemini-4-neon-high",
            input: 1_200,
            cacheRead: 8_800,
            output: 350
        )
        content.append(Data(line1.utf8))

        // Pad with GENERIC tool output so Turn 2 strictly straddles the 65536-byte chunk boundary
        let targetBefore64K = 65_500
        let fillerNeeded = max(0, targetBefore64K - content.count - 120)
        let filler1 = makeGenericLine(stepIndex: 2, createdAt: baseDate, payloadLength: fillerNeeded)
        content.append(Data(filler1.utf8))

        let line2Start = content.count
        let line2 = makeTokenLine(
            stepIndex: 3,
            createdAt: baseDate.addingTimeInterval(60),
            model: "gemini-4-carbon-high",
            input: 2_500,
            cacheRead: 40_000,
            output: 620,
            fractionalSeconds: true
        )
        content.append(Data(line2.utf8))
        let line2End = content.count

        // Verify line 2 genuinely straddles 65536 bytes
        #expect(line2Start < 65_536)
        #expect(line2End > 65_536)

        // Single huge GENERIC line > 70KB (spans multiple 64KB reads)
        let hugeGeneric = makeGenericLine(stepIndex: 4, createdAt: baseDate.addingTimeInterval(120), payloadLength: 70_000)
        content.append(Data(hugeGeneric.utf8))

        // Pad up to just past 192KB so line 3 straddles 196608 = 3 * 65536
        let targetBefore192K = 196_570
        let filler2Needed = max(0, targetBefore192K - content.count - 120)
        let filler2 = makeGenericLine(stepIndex: 5, createdAt: baseDate.addingTimeInterval(180), payloadLength: filler2Needed)
        content.append(Data(filler2.utf8))

        let line3Start = content.count
        let line3 = makeTokenLine(
            stepIndex: 6,
            createdAt: baseDate.addingTimeInterval(240),
            model: "gemini-4-neon-high",
            input: 3_300,
            cacheRead: 51_200,
            output: 1_030,
            extraPayloadLength: 256
        )
        content.append(Data(line3.utf8))
        let line3End = content.count

        #expect(line3Start < 196_608)
        #expect(line3End > 196_608)
        #expect(content.count > 150_000)

        try content.write(to: transcriptURL)

        let coordinator = UsageCoordinator(brainRoot: ws.brainRoot.path, dbPath: ws.dbPath)
        _ = await syncCoordinator(coordinator)

        let store = SQLiteStore(dbPath: ws.dbPath)
        let snap1 = store.fetchSnapshot(range: .all, now: baseDate.addingTimeInterval(3600))

        #expect(snap1.totals.calls == 3)
        #expect(snap1.totals.conversations == 1)
        #expect(snap1.totals.inputTokens == 1_200 + 2_500 + 3_300)
        #expect(snap1.totals.cacheReadTokens == 8_800 + 40_000 + 51_200)
        #expect(snap1.totals.outputTokens == 350 + 620 + 1_030)

        let initialFileState = try #require(store.loadFileStates()[transcriptURL.path])
        #expect(initialFileState.lastOffset == Int64(content.count))

        // Incremental append: append 1 GENERIC line + 1 token line without double counting prior bytes
        let appendedGeneric = makeGenericLine(stepIndex: 7, createdAt: baseDate.addingTimeInterval(300), payloadLength: 4_096)
        let appendedToken = makeTokenLine(
            stepIndex: 8,
            createdAt: baseDate.addingTimeInterval(360),
            model: "gemini-4-carbon-high",
            input: 500,
            cacheRead: 10_000,
            output: 200
        )
        let appendedBytes = Data(appendedGeneric.utf8) + Data(appendedToken.utf8)
        let handle = try FileHandle(forWritingTo: transcriptURL)
        try handle.seekToEnd()
        handle.write(appendedBytes)
        try handle.close()

        _ = await syncCoordinator(coordinator)
        let snap2 = store.fetchSnapshot(range: .all, now: baseDate.addingTimeInterval(3600))

        #expect(snap2.totals.calls == 4)
        #expect(snap2.totals.inputTokens == 7_000 + 500)
        #expect(snap2.totals.cacheReadTokens == 100_000 + 10_000)
        #expect(snap2.totals.outputTokens == 2_000 + 200)

        let appendedFileState = try #require(store.loadFileStates()[transcriptURL.path])
        #expect(appendedFileState.lastOffset == Int64(content.count + appendedBytes.count))

        // Idempotent no-change sync must not double count
        _ = await syncCoordinator(coordinator)
        let snap3 = store.fetchSnapshot(range: .all, now: baseDate.addingTimeInterval(3600))
        #expect(snap3.totals == snap2.totals)
    }

    // MARK: - (b) Truncation / Rewrite Handling

    @Test("Truncation and file rewrite handled cleanly without negative offsets")
    func truncationAndRewriteHandling() async throws {
        let ws = try TempWorkspace()
        defer { ws.cleanup() }

        let baseDate = localDate(year: 2026, month: 12, day: 29, hour: 11, minute: 15)
        let transcriptURL = try ws.makeTranscriptURL(conversationID: "conv-truncate")

        var initialData = Data()
        initialData.append(Data(makeGenericLine(stepIndex: 1, createdAt: baseDate, payloadLength: 80_000).utf8))
        initialData.append(Data(makeTokenLine(
            stepIndex: 2,
            createdAt: baseDate,
            model: "gemini-4-neon-high",
            input: 5_000,
            cacheRead: 20_000,
            output: 1_000
        ).utf8))
        try initialData.write(to: transcriptURL)

        let coordinator = UsageCoordinator(brainRoot: ws.brainRoot.path, dbPath: ws.dbPath)
        _ = await syncCoordinator(coordinator)

        let store = SQLiteStore(dbPath: ws.dbPath)
        let beforeTruncate = store.fetchSnapshot(range: .all, now: baseDate.addingTimeInterval(600))
        #expect(beforeTruncate.totals.calls == 1)
        #expect(beforeTruncate.totals.inputTokens == 5_000)

        // Rewrite / shrink file to a much smaller size (< previous last_offset)
        let rewrittenLine = makeTokenLine(
            stepIndex: 1,
            createdAt: baseDate.addingTimeInterval(120),
            model: "gemini-4-neon-high",
            input: 777,
            cacheRead: 2_222,
            output: 111
        )
        let rewrittenData = Data(rewrittenLine.utf8)
        #expect(rewrittenData.count < initialData.count)
        try rewrittenData.write(to: transcriptURL, options: .atomic)

        _ = await syncCoordinator(coordinator)
        let afterRewrite = store.fetchSnapshot(range: .all, now: baseDate.addingTimeInterval(600))

        #expect(afterRewrite.totals.calls == 1)
        #expect(afterRewrite.totals.inputTokens == 777)
        #expect(afterRewrite.totals.cacheReadTokens == 2_222)
        #expect(afterRewrite.totals.outputTokens == 111)
        if let state = store.loadFileStates()[transcriptURL.path] {
            #expect(state.lastOffset >= 0)
            #expect(state.lastOffset == Int64(rewrittenData.count))
        }

        // Truncate completely to 0 bytes and verify graceful no-crash scan
        try Data().write(to: transcriptURL, options: .atomic)
        _ = await syncCoordinator(coordinator)
        let afterEmpty = store.fetchSnapshot(range: .all, now: baseDate.addingTimeInterval(600))
        #expect(afterEmpty.totals.calls == 0)
        #expect(afterEmpty.totals.inputTokens == 0)
        if let state = store.loadFileStates()[transcriptURL.path] {
            #expect(state.lastOffset == 0)
        }
    }

    // MARK: - (c) Dual Metric Semantics

    @Test("Dual metric semantics: totalWithCache, netTotal, and cacheHitRate")
    func dualMetricSemantics() async throws {
        let ws = try TempWorkspace()
        defer { ws.cleanup() }

        let baseDate = localDate(year: 2026, month: 12, day: 29, hour: 12, minute: 0)
        let transcriptURL = try ws.makeTranscriptURL(conversationID: "conv-metrics")

        let input: Int64 = 30_000_000
        let cacheRead: Int64 = 308_000_000
        let output: Int64 = 4_000_000

        let line = makeTokenLine(
            stepIndex: 1,
            createdAt: baseDate,
            model: "gemini-4-neon-high",
            input: input,
            cacheRead: cacheRead,
            output: output
        )
        try Data(line.utf8).write(to: transcriptURL)

        let coordinator = UsageCoordinator(brainRoot: ws.brainRoot.path, dbPath: ws.dbPath)
        _ = await syncCoordinator(coordinator)

        let store = SQLiteStore(dbPath: ws.dbPath)
        let snapshot = store.fetchSnapshot(range: .today, now: baseDate.addingTimeInterval(600))

        let totals = snapshot.totals
        #expect(totals.inputTokens == input)
        #expect(totals.cacheReadTokens == cacheRead)
        #expect(totals.outputTokens == output)
        #expect(totals.totalWithCache == input + cacheRead + output)
        #expect(totals.netTotal == input + output)
        #expect(totals.value(for: .withCache) == 342_000_000)
        #expect(totals.value(for: .netOnly) == 34_000_000)

        let expectedHitRate = Double(cacheRead) / Double(input + cacheRead)
        #expect(abs(totals.cacheHitRate - expectedHitRate) < 1e-9)

        let activePoint = try #require(snapshot.trend.first { $0.label == "12:00" })
        #expect(activePoint.totalWithCache == input + cacheRead + output)
        #expect(activePoint.netTotal == input + output)
        #expect(activePoint.value(for: .withCache) == 342_000_000)
        #expect(activePoint.value(for: .netOnly) == 34_000_000)

        let model = try #require(snapshot.models.first)
        #expect(model.totalWithCache == input + cacheRead + output)
        #expect(model.netTotal == input + output)
        #expect(model.value(for: .withCache) == 342_000_000)
        #expect(model.value(for: .netOnly) == 34_000_000)

        // Empty DB / zero tokens must yield 0.0 cacheHitRate (never NaN/Inf)
        store.resetAll()
        let emptySnapshot = store.fetchSnapshot(range: .today, now: baseDate)
        #expect(emptySnapshot.totals.totalWithCache == 0)
        #expect(emptySnapshot.totals.netTotal == 0)
        #expect(emptySnapshot.totals.cacheHitRate == 0.0)
        #expect(!emptySnapshot.totals.cacheHitRate.isNaN)
    }

    // MARK: - (d) CRITICAL Today X-Axis Boundary Test

    @Test("Today X-axis strictly spans 00:00 through currentHour with zero future hours")
    func todayXAxisStrictlyEndsAtCurrentHour() async throws {
        let ws = try TempWorkspace()
        defer { ws.cleanup() }

        let t00 = localDate(year: 2026, month: 12, day: 29, hour: 0, minute: 3)
        let t09 = localDate(year: 2026, month: 12, day: 29, hour: 9, minute: 20)
        let t15 = localDate(year: 2026, month: 12, day: 29, hour: 15, minute: 10)

        let transcriptURL = try ws.makeTranscriptURL(conversationID: "conv-today-axis")
        let payload = [
            makeTokenLine(stepIndex: 1, createdAt: t00, model: "gemini-4-neon-high", input: 100, cacheRead: 900, output: 50),
            makeTokenLine(stepIndex: 2, createdAt: t09, model: "gemini-4-neon-high", input: 200, cacheRead: 1_800, output: 100),
            makeTokenLine(stepIndex: 3, createdAt: t15, model: "gemini-4-neon-high", input: 300, cacheRead: 2_700, output: 150),
        ].joined()
        try Data(payload.utf8).write(to: transcriptURL)

        let coordinator = UsageCoordinator(brainRoot: ws.brainRoot.path, dbPath: ws.dbPath)
        _ = await syncCoordinator(coordinator)

        let store = SQLiteStore(dbPath: ws.dbPath)

        // 1) Fixed afternoon time: 2026-12-29 15:42:00 local -> MUST have exactly 16 buckets (00:00..15:00)
        let afternoonNow = localDate(year: 2026, month: 12, day: 29, hour: 15, minute: 42)
        let afternoonSnap = store.fetchSnapshot(range: .today, now: afternoonNow)

        #expect(afternoonSnap.trend.count == 16)
        #expect(afternoonSnap.trend.first?.label == "00:00")
        #expect(afternoonSnap.trend.last?.label == "15:00")
        #expect(afternoonSnap.todayEndHourLabel == "00:00 – 15:00")

        let expectedLabels = (0...15).map { String(format: "%02d:00", $0) }
        #expect(afternoonSnap.trend.map(\.label) == expectedLabels)

        // Strictly assert NO future hours exist (16:00..23:00)
        let futureLabels = Set((16...23).map { String(format: "%02d:00", $0) })
        for point in afternoonSnap.trend {
            #expect(!futureLabels.contains(point.label))
        }

        // Verify zero-filled gap hours and exact populated hours
        #expect(afternoonSnap.trend[0].totalWithCache == 1_050)
        #expect(afternoonSnap.trend[1].totalWithCache == 0)
        #expect(afternoonSnap.trend[9].totalWithCache == 2_100)
        #expect(afternoonSnap.trend[14].totalWithCache == 0)
        #expect(afternoonSnap.trend[15].totalWithCache == 3_150)

        // 2) Midnight boundary: 2026-12-29 00:05:00 local -> MUST have exactly 1 bucket ("00:00")
        let midnightNow = localDate(year: 2026, month: 12, day: 29, hour: 0, minute: 5)
        let midnightSnap = store.fetchSnapshot(range: .today, now: midnightNow)

        #expect(midnightSnap.trend.count == 1)
        #expect(midnightSnap.trend.first?.label == "00:00")
        #expect(midnightSnap.todayEndHourLabel == "00:00 – 00:00")

        // 3) Calendar day ranges (.days7 -> 7 points, .days30 -> 30 points)
        let days7Snap = store.fetchSnapshot(range: .days7, now: afternoonNow)
        #expect(days7Snap.trend.count == 7)

        let days30Snap = store.fetchSnapshot(range: .days30, now: afternoonNow)
        #expect(days30Snap.trend.count == 30)
    }

    // MARK: - (e) Model Name Mapper & Token Formatter

    @Test("Model name mapper and token formatter output for 亿, M, 自动, 精确值")
    func modelNameMapperAndTokenFormatter() {
        #expect(ModelNameMapper.displayName(for: "gemini-4-neon-high") == "Gemini 4 Neon (High)")
        #expect(ModelNameMapper.displayName(for: "gemini-4-carbon-high") == "Gemini 4 Carbon (High)")
        #expect(ModelNameMapper.displayName(for: "gemini-4-hydrogen-medium") == "Gemini 4 Hydrogen (Medium)")
        #expect(ModelNameMapper.displayName(for: "unknown") == "未标记模型")
        #expect(!ModelNameMapper.displayName(for: "custom-model-v1").isEmpty)

        // UnitMode.yi
        let yiStr = TokenFormatter.format(342_000_000, unit: .yi)
        #expect(yiStr == "3.42亿")

        // UnitMode.million
        let mStr = TokenFormatter.format(34_500_000, unit: .million)
        #expect(mStr == "34.50M")

        // UnitMode.auto
        let autoYi = TokenFormatter.format(250_000_000, unit: .auto)
        #expect(autoYi == "2.50亿")

        let autoM = TokenFormatter.format(12_500_000, unit: .auto)
        #expect(autoM == "12.50M")

        let autoSmall = TokenFormatter.format(512, unit: .auto)
        #expect(autoSmall == "512")

        // UnitMode.exact
        let exactStr = TokenFormatter.format(1_234_567, unit: .exact)
        #expect(exactStr == "1,234,567")

        // Bytes & Percent formatters
        #expect(TokenFormatter.formatBytes(1_536 * 1024) == "1.50 MB")
        #expect(TokenFormatter.formatPercent(0.912) == "91.2%")
    }

    // MARK: - (f) Bilingual i18n Resolution, Formatting, Model Labels & CSV Export

    @Test("AppLanguage resolution for system, zh-CN, and en-US")
    func appLanguageResolution() {
        #expect(AppLanguage.zhHans.resolved(preferredLanguages: ["en-US"]) == .zhHans)
        #expect(AppLanguage.en.resolved(preferredLanguages: ["zh-Hans-CN"]) == .en)
        #expect(AppLanguage.system.resolved(preferredLanguages: ["zh-Hans-CN", "en-US"]) == .zhHans)
        #expect(AppLanguage.system.resolved(preferredLanguages: ["zh-Hant-TW"]) == .zhHans)
        #expect(AppLanguage.system.resolved(preferredLanguages: ["en-US", "zh-Hans-CN"]) == .en)
        #expect(AppLanguage.system.resolved(preferredLanguages: ["ja-JP"]) == .en)
        #expect(AppLanguage.system.resolved(preferredLanguages: []) == .en)

        #expect(AppLanguage.system.rawValue == "auto")
        #expect(AppLanguage.zhHans.rawValue == "zh-CN")
        #expect(AppLanguage.en.rawValue == "en-US")
    }

    @Test("Bilingual TokenFormatter and ModelNameMapper for Chinese and English")
    func bilingualTokenFormatterAndModelMapper() {
        // UnitMode.yi (亿 in zhHans, B in en)
        #expect(TokenFormatter.format(342_000_000, unit: .yi, language: .zhHans) == "3.42亿")
        #expect(TokenFormatter.format(1_500_000_000, unit: .yi, language: .en) == "1.50B")
        #expect(TokenFormatter.format(342_000_000, unit: .yi, language: .en) == "0.34B")

        // UnitMode.auto
        #expect(TokenFormatter.format(250_000_000, unit: .auto, language: .zhHans) == "2.50亿")
        #expect(TokenFormatter.format(250_000_000, unit: .auto, language: .en) == "250.0M")
        #expect(TokenFormatter.format(1_250_000_000, unit: .auto, language: .en) == "1.25B")
        #expect(TokenFormatter.format(12_500_000, unit: .auto, language: .en) == "12.50M")
        #expect(TokenFormatter.format(4_200, unit: .auto, compact: false, language: .en) == "4.2K")
        #expect(TokenFormatter.format(4_200, unit: .auto, compact: true, language: .en) == "4K")
        #expect(TokenFormatter.format(512, unit: .auto, language: .en) == "512")

        // UnitMode.million & UnitMode.exact
        #expect(TokenFormatter.format(34_500_000, unit: .million, language: .en) == "34.50M")
        #expect(TokenFormatter.format(1_234_567, unit: .exact, language: .en) == "1,234,567")

        // ModelNameMapper & ModelStat localized display name
        #expect(ModelNameMapper.displayName(for: "unknown", language: .zhHans) == "未标记模型")
        #expect(ModelNameMapper.displayName(for: "unknown", language: .en) == "Unlabeled Model")
        #expect(ModelNameMapper.displayName(for: "   ", language: .en) == "Unlabeled Model")
        #expect(ModelNameMapper.displayName(for: "gemini-4-neon-high", language: .en) == "Gemini 4 Neon (High)")

        let unlabeledStat = ModelStat(id: "unknown", displayName: ModelNameMapper.displayName(for: "unknown", language: .zhHans))
        #expect(unlabeledStat.localizedDisplayName(in: .zhHans) == "未标记模型")
        #expect(unlabeledStat.localizedDisplayName(in: .en) == "Unlabeled Model")

        // Enum UI labels
        #expect(UnitMode.auto.uiLabel(in: .en) == "Auto")
        #expect(UnitMode.yi.uiLabel(in: .en) == "B")
        #expect(UnitMode.million.uiLabel(in: .en) == "M")
        #expect(UnitMode.exact.uiLabel(in: .en) == "Exact")
        #expect(UnitMode.yi.uiLabel(in: .zhHans) == "亿")
        #expect(AppLanguage.system.uiLabel(in: .zhHans) == "跟随系统")
        #expect(AppLanguage.system.uiLabel(in: .en) == "Auto")
    }

    @Test("Bilingual CSV export headers and snapshot model localization")
    func bilingualCSVExportHeaders() async throws {
        let ws = try TempWorkspace()
        defer { ws.cleanup() }

        let baseDate = localDate(year: 2026, month: 12, day: 29, hour: 10, minute: 0)
        let transcriptURL = try ws.makeTranscriptURL(conversationID: "conv-csv-i18n")
        let line = makeTokenLine(
            stepIndex: 1,
            createdAt: baseDate,
            model: "unknown",
            input: 1_000,
            cacheRead: 4_000,
            output: 250
        )
        try Data(line.utf8).write(to: transcriptURL)

        let coordinator = UsageCoordinator(brainRoot: ws.brainRoot.path, dbPath: ws.dbPath)
        _ = await syncCoordinator(coordinator)

        let store = SQLiteStore(dbPath: ws.dbPath)
        let enSnap = store.fetchSnapshot(range: .today, language: .en, now: baseDate.addingTimeInterval(600))
        #expect(enSnap.models.first?.displayName == "Unlabeled Model")

        let zhSnap = store.fetchSnapshot(range: .today, language: .zhHans, now: baseDate.addingTimeInterval(600))
        #expect(zhSnap.models.first?.displayName == "未标记模型")

        let zhCSV = store.exportCSV(range: .today, metricMode: .withCache, language: .zhHans, now: baseDate.addingTimeInterval(600))
        let zhHeader = zhCSV.split(separator: "\n", maxSplits: 1).first.map(String.init)
        #expect(zhHeader == "时间,调用次数,新增输入,缓存读取,模型输出,净消耗,含缓存总计,当前口径(含缓存)")

        let enCSV = store.exportCSV(range: .today, metricMode: .netOnly, language: .en, now: baseDate.addingTimeInterval(600))
        let enHeader = enCSV.split(separator: "\n", maxSplits: 1).first.map(String.init)
        #expect(enHeader == "Time,Calls,New Input,Cache Read,Output,Net Total,Total (w/ Cache),Active Metric(Net Only)")
    }
}
