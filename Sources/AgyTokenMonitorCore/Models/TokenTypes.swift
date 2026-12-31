import Foundation

public enum ResolvedLanguage: String, Sendable, Equatable {
    case zhHans
    case en
}

public enum AppLanguage: String, CaseIterable, Identifiable, Sendable {
    case system = "auto"
    case zhHans = "zh-CN"
    case en = "en-US"

    public var id: String { rawValue }

    public func resolved(preferredLanguages: [String] = Locale.preferredLanguages) -> ResolvedLanguage {
        switch self {
        case .zhHans:
            return .zhHans
        case .en:
            return .en
        case .system:
            if let first = preferredLanguages.first?.lowercased(), first.hasPrefix("zh") {
                return .zhHans
            }
            return .en
        }
    }
}

public enum TimeRange: String, CaseIterable, Identifiable, Sendable {
    case today = "今日"
    case days7 = "7天"
    case days30 = "30天"
    case all = "全部"

    public var id: String { rawValue }

    public var fileSlug: String {
        switch self {
        case .today: return "today"
        case .days7: return "7d"
        case .days30: return "30d"
        case .all: return "all"
        }
    }
}

public enum MetricMode: String, CaseIterable, Identifiable, Sendable {
    case withCache = "含缓存"
    case netOnly = "仅净消耗"

    public var id: String { rawValue }
}

public enum UnitMode: String, CaseIterable, Identifiable, Sendable {
    case auto = "自动"
    case yi = "亿"
    case million = "M"
    case exact = "精确值"

    public var id: String { rawValue }
}

public enum MenuBarDisplayMode: String, CaseIterable, Identifiable, Sendable {
    case minimal = "极简模式"
    case net = "净消耗模式"
    case dual = "双指标模式"

    public var id: String { rawValue }
}

public enum MenuBarScope: String, CaseIterable, Identifiable, Sendable {
    case todayWithCache = "今日总计 (含缓存)"
    case todayNet = "今日净消耗"
    case days7WithCache = "近 7 天 (含缓存)"

    public var id: String { rawValue }
}

public enum ChartMode: String, CaseIterable, Identifiable, Sendable {
    case total = "总计"
    case breakdown = "分项"

    public var id: String { rawValue }
}

public struct TokenTotals: Sendable, Equatable {
    public var calls: Int64
    public var conversations: Int
    public var inputTokens: Int64
    public var cacheReadTokens: Int64
    public var outputTokens: Int64

    public init(
        calls: Int64 = 0,
        conversations: Int = 0,
        inputTokens: Int64 = 0,
        cacheReadTokens: Int64 = 0,
        outputTokens: Int64 = 0
    ) {
        self.calls = calls
        self.conversations = conversations
        self.inputTokens = inputTokens
        self.cacheReadTokens = cacheReadTokens
        self.outputTokens = outputTokens
    }

    public var totalWithCache: Int64 {
        inputTokens + cacheReadTokens + outputTokens
    }

    public var netTotal: Int64 {
        inputTokens + outputTokens
    }

    public var cacheHitRate: Double {
        let denom = max(Int64(1), inputTokens + cacheReadTokens)
        return Double(cacheReadTokens) / Double(denom)
    }

    public func value(for mode: MetricMode) -> Int64 {
        switch mode {
        case .withCache: return totalWithCache
        case .netOnly: return netTotal
        }
    }

    public static let zero = TokenTotals()
}

public struct TrendPoint: Identifiable, Sendable, Equatable {
    public let id: Int64
    public let date: Date
    public let label: String
    public let calls: Int64
    public let inputTokens: Int64
    public let cacheReadTokens: Int64
    public let outputTokens: Int64

    public init(
        id: Int64,
        date: Date,
        label: String,
        calls: Int64 = 0,
        inputTokens: Int64 = 0,
        cacheReadTokens: Int64 = 0,
        outputTokens: Int64 = 0
    ) {
        self.id = id
        self.date = date
        self.label = label
        self.calls = calls
        self.inputTokens = inputTokens
        self.cacheReadTokens = cacheReadTokens
        self.outputTokens = outputTokens
    }

    public var totalWithCache: Int64 {
        inputTokens + cacheReadTokens + outputTokens
    }

    public var netTotal: Int64 {
        inputTokens + outputTokens
    }

    public func value(for mode: MetricMode) -> Int64 {
        switch mode {
        case .withCache: return totalWithCache
        case .netOnly: return netTotal
        }
    }
}

public struct ModelStat: Identifiable, Sendable, Equatable {
    public let id: String
    public let displayName: String
    public let calls: Int64
    public let inputTokens: Int64
    public let cacheReadTokens: Int64
    public let outputTokens: Int64

    public init(
        id: String,
        displayName: String,
        calls: Int64 = 0,
        inputTokens: Int64 = 0,
        cacheReadTokens: Int64 = 0,
        outputTokens: Int64 = 0
    ) {
        self.id = id
        self.displayName = displayName
        self.calls = calls
        self.inputTokens = inputTokens
        self.cacheReadTokens = cacheReadTokens
        self.outputTokens = outputTokens
    }

    public var totalWithCache: Int64 {
        inputTokens + cacheReadTokens + outputTokens
    }

    public var netTotal: Int64 {
        inputTokens + outputTokens
    }

    public func value(for mode: MetricMode) -> Int64 {
        switch mode {
        case .withCache: return totalWithCache
        case .netOnly: return netTotal
        }
    }

    public func localizedDisplayName(in language: ResolvedLanguage) -> String {
        ModelNameMapper.displayName(for: id, language: language)
    }
}

public struct UsageSnapshot: Sendable, Equatable {
    public let range: TimeRange
    public let generatedAt: Date
    public let totals: TokenTotals
    public let trend: [TrendPoint]
    public let models: [ModelStat]
    public let indexedConversationCount: Int
    public let cacheFileSizeBytes: Int64
    public let todayEndHourLabel: String

    public init(
        range: TimeRange,
        generatedAt: Date,
        totals: TokenTotals,
        trend: [TrendPoint],
        models: [ModelStat],
        indexedConversationCount: Int,
        cacheFileSizeBytes: Int64,
        todayEndHourLabel: String
    ) {
        self.range = range
        self.generatedAt = generatedAt
        self.totals = totals
        self.trend = trend
        self.models = models
        self.indexedConversationCount = indexedConversationCount
        self.cacheFileSizeBytes = cacheFileSizeBytes
        self.todayEndHourLabel = todayEndHourLabel
    }

    public static func empty(range: TimeRange, now: Date = Date()) -> UsageSnapshot {
        let hour = Calendar.current.component(.hour, from: now)
        return UsageSnapshot(
            range: range,
            generatedAt: now,
            totals: .zero,
            trend: [],
            models: [],
            indexedConversationCount: 0,
            cacheFileSizeBytes: 0,
            todayEndHourLabel: String(format: "00:00 – %02d:00", hour)
        )
    }
}

public struct MenuBarSummary: Sendable, Equatable {
    public var todayWithCache: Int64
    public var todayNet: Int64
    public var todayInput: Int64
    public var todayOutput: Int64
    public var days7WithCache: Int64
    public var days7Net: Int64
    public var days7Input: Int64
    public var days7Output: Int64
    public var indexedConversations: Int
    public var lastSyncDurationMs: Double

    public init(
        todayWithCache: Int64 = 0,
        todayNet: Int64 = 0,
        todayInput: Int64 = 0,
        todayOutput: Int64 = 0,
        days7WithCache: Int64 = 0,
        days7Net: Int64 = 0,
        days7Input: Int64 = 0,
        days7Output: Int64 = 0,
        indexedConversations: Int = 0,
        lastSyncDurationMs: Double = 0
    ) {
        self.todayWithCache = todayWithCache
        self.todayNet = todayNet
        self.todayInput = todayInput
        self.todayOutput = todayOutput
        self.days7WithCache = days7WithCache
        self.days7Net = days7Net
        self.days7Input = days7Input
        self.days7Output = days7Output
        self.indexedConversations = indexedConversations
        self.lastSyncDurationMs = lastSyncDurationMs
    }

    public static let empty = MenuBarSummary()
}

public enum ModelNameMapper {
    private static let tierSuffixes: Set<String> = [
        "high", "medium", "low", "fast", "thinking", "preview", "exp", "latest"
    ]

    public static func displayName(for raw: String, language: ResolvedLanguage = .zhHans) -> String {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty || trimmed.lowercased() == "unknown" {
            return language == .zhHans ? "未标记模型" : "Unlabeled Model"
        }

        let lower = trimmed.lowercased()
        switch lower {
        case "gemini-4-neon-high": return "Gemini 4 Neon (High)"
        case "gemini-4-neon-medium": return "Gemini 4 Neon (Medium)"
        case "gemini-4-neon-low": return "Gemini 4 Neon (Low)"
        case "gemini-4-carbon-high": return "Gemini 4 Carbon (High)"
        case "gemini-4-carbon-medium": return "Gemini 4 Carbon (Medium)"
        case "gemini-4-carbon-low": return "Gemini 4 Carbon (Low)"
        case "gemini-4-hydrogen-high": return "Gemini 4 Hydrogen (High)"
        case "gemini-4-hydrogen-medium": return "Gemini 4 Hydrogen (Medium)"
        case "gemini-4-hydrogen-low": return "Gemini 4 Hydrogen (Low)"
        default: break
        }

        let parts = trimmed.split(whereSeparator: { $0 == "-" || $0 == "_" }).map(String.init)
        guard !parts.isEmpty else { return trimmed }

        if parts.count >= 2, let last = parts.last, tierSuffixes.contains(last.lowercased()) {
            let head = parts.dropLast().map(formatTokenPart).joined(separator: " ")
            return "\(head) (\(formatTokenPart(last)))"
        }

        return parts.map(formatTokenPart).joined(separator: " ")
    }

    private static func formatTokenPart(_ part: String) -> String {
        let lower = part.lowercased()
        if lower == "gpt" { return "GPT" }
        if lower == "ai" { return "AI" }
        if lower.allSatisfy({ $0.isNumber || $0 == "." }) { return part }
        return lower.prefix(1).uppercased() + lower.dropFirst()
    }
}

public enum TokenFormatter {
    public static func format(
        _ count: Int64,
        unit: UnitMode,
        compact: Bool = false,
        language: ResolvedLanguage = .zhHans
    ) -> String {
        let isNegative = count < 0
        let absCount = isNegative ? (count == Int64.min ? Int64.max : -count) : count
        let prefix = isNegative ? "-" : ""

        switch unit {
        case .yi:
            switch language {
            case .zhHans:
                let val = Double(absCount) / 100_000_000.0
                return prefix + String(format: "%.2f亿", val)
            case .en:
                let val = Double(absCount) / 1_000_000_000.0
                return prefix + String(format: "%.2fB", val)
            }

        case .million:
            let val = Double(absCount) / 1_000_000.0
            if val >= 1000.0 {
                return prefix + String(format: compact ? "%.0fM" : "%.1fM", val)
            } else if val >= 100.0 {
                return prefix + String(format: "%.1fM", val)
            } else {
                return prefix + String(format: "%.2fM", val)
            }

        case .exact:
            return prefix + formatWithCommas(absCount)

        case .auto:
            switch language {
            case .zhHans:
                if absCount >= 100_000_000 {
                    let val = Double(absCount) / 100_000_000.0
                    return prefix + String(format: "%.2f亿", val)
                } else if absCount >= 1_000_000 {
                    let val = Double(absCount) / 1_000_000.0
                    if val >= 100.0 {
                        return prefix + String(format: "%.1fM", val)
                    } else {
                        return prefix + String(format: "%.2fM", val)
                    }
                } else if absCount >= 1_000 {
                    let val = Double(absCount) / 1_000.0
                    return prefix + String(format: compact ? "%.0fK" : "%.1fK", val)
                } else {
                    return prefix + "\(absCount)"
                }
            case .en:
                if absCount >= 1_000_000_000 {
                    let val = Double(absCount) / 1_000_000_000.0
                    return prefix + String(format: "%.2fB", val)
                } else if absCount >= 1_000_000 {
                    let val = Double(absCount) / 1_000_000.0
                    if val >= 100.0 {
                        return prefix + String(format: "%.1fM", val)
                    } else {
                        return prefix + String(format: "%.2fM", val)
                    }
                } else if absCount >= 1_000 {
                    let val = Double(absCount) / 1_000.0
                    return prefix + String(format: compact ? "%.0fK" : "%.1fK", val)
                } else {
                    return prefix + "\(absCount)"
                }
            }
        }
    }

    public static func formatBytes(_ bytes: Int64) -> String {
        let safeBytes = max(Int64(0), bytes)
        if safeBytes < 1024 {
            return "\(safeBytes) B"
        } else if safeBytes < 1024 * 1024 {
            return String(format: "%.1f KB", Double(safeBytes) / 1024.0)
        } else if safeBytes < 1024 * 1024 * 1024 {
            return String(format: "%.2f MB", Double(safeBytes) / 1_048_576.0)
        } else {
            return String(format: "%.2f GB", Double(safeBytes) / 1_073_741_824.0)
        }
    }

    public static func formatPercent(_ ratio: Double) -> String {
        let clamped = min(max(ratio, 0.0), 1.0)
        return String(format: "%.1f%%", clamped * 100.0)
    }

    private static func formatWithCommas(_ value: Int64) -> String {
        let digits = String(value)
        let count = digits.count
        if count <= 3 { return digits }
        var result = ""
        result.reserveCapacity(count + (count - 1) / 3)
        let firstGroup = count % 3 == 0 ? 3 : count % 3
        var idx = 0
        for ch in digits {
            if idx > 0 && idx >= firstGroup && (idx - firstGroup) % 3 == 0 {
                result.append(",")
            }
            result.append(ch)
            idx += 1
        }
        return result
    }
}
