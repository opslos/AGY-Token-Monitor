import Foundation

// MARK: - Localized Enum Display Labels

public extension AppLanguage {
    func uiLabel(in lang: ResolvedLanguage) -> String {
        switch self {
        case .system:
            return lang == .zhHans ? "跟随系统" : "Auto"
        case .zhHans:
            return "中文"
        case .en:
            return "English"
        }
    }
}

public extension TimeRange {
    func uiLabel(in lang: ResolvedLanguage) -> String {
        switch (self, lang) {
        case (.today, .zhHans): return "今日"
        case (.today, .en): return "Today"
        case (.days7, .zhHans): return "7天"
        case (.days7, .en): return "7D"
        case (.days30, .zhHans): return "30天"
        case (.days30, .en): return "30D"
        case (.all, .zhHans): return "全部"
        case (.all, .en): return "All"
        }
    }
}

public extension MetricMode {
    func uiLabel(in lang: ResolvedLanguage) -> String {
        switch (self, lang) {
        case (.withCache, .zhHans): return "含缓存"
        case (.withCache, .en): return "With Cache"
        case (.netOnly, .zhHans): return "仅净消耗"
        case (.netOnly, .en): return "Net Only"
        }
    }

    func uiShortLabel(in lang: ResolvedLanguage) -> String {
        switch (self, lang) {
        case (.withCache, .zhHans): return "含缓存"
        case (.withCache, .en): return "With Cache"
        case (.netOnly, .zhHans): return "净消耗"
        case (.netOnly, .en): return "Net"
        }
    }

    func uiSettingsLabel(in lang: ResolvedLanguage) -> String {
        uiLabel(in: lang)
    }
}

public extension UnitMode {
    func uiLabel(in lang: ResolvedLanguage) -> String {
        switch (self, lang) {
        case (.auto, .zhHans): return "自动"
        case (.auto, .en): return "Auto"
        case (.yi, .zhHans): return "亿"
        case (.yi, .en): return "B"
        case (.million, .zhHans): return "M"
        case (.million, .en): return "M"
        case (.exact, .zhHans): return "精确值"
        case (.exact, .en): return "Exact"
        }
    }
}

public extension MenuBarDisplayMode {
    func uiLabel(in lang: ResolvedLanguage) -> String {
        switch (self, lang) {
        case (.minimal, .zhHans): return "极简"
        case (.minimal, .en): return "Minimal"
        case (.net, .zhHans): return "净消耗"
        case (.net, .en): return "Net"
        case (.dual, .zhHans): return "双指标"
        case (.dual, .en): return "Dual"
        }
    }

    func uiShortLabel(in lang: ResolvedLanguage) -> String {
        uiLabel(in: lang)
    }
}

public extension MenuBarScope {
    func uiLabel(in lang: ResolvedLanguage) -> String {
        switch (self, lang) {
        case (.todayWithCache, .zhHans): return "今日总计 (含缓存)"
        case (.todayWithCache, .en): return "Today Total (w/ Cache)"
        case (.todayNet, .zhHans): return "今日净消耗"
        case (.todayNet, .en): return "Today Net"
        case (.days7WithCache, .zhHans): return "近 7 天 (含缓存)"
        case (.days7WithCache, .en): return "Last 7 Days (w/ Cache)"
        }
    }
}

public extension ChartMode {
    func uiLabel(in lang: ResolvedLanguage) -> String {
        switch (self, lang) {
        case (.total, .zhHans): return "总计"
        case (.total, .en): return "Total"
        case (.breakdown, .zhHans): return "分项"
        case (.breakdown, .en): return "Breakdown"
        }
    }
}

// MARK: - Centralized UI & Core Strings

public enum L10n: Sendable {
    // App & Status Bar
    public static func appTitle(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "AGY Token 监控" : "AGY Token Monitor"
    }

    public static func liveMonitoring(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "实时监听" : "Live"
    }

    public static func statusBarNet(_ value: String, in lang: ResolvedLanguage) -> String {
        lang == .zhHans ? " 净 \(value)" : " Net \(value)"
    }

    public static func statusBarDual(input: String, output: String, in lang: ResolvedLanguage) -> String {
        lang == .zhHans ? " 入\(input)·出\(output)" : " In \(input)·Out \(output)"
    }

    // Context Menu & Footer Actions
    public static func menuRefresh(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "立即刷新" : "Refresh Now"
    }

    public static func menuPreferences(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "偏好设置…" : "Preferences…"
    }

    public static func menuQuit(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "退出 AGY Token 监控" : "Quit AGY Token Monitor"
    }

    public static func helpExportCSV(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "导出当前范围 CSV" : "Export Current Range CSV"
    }

    public static func preferencesTitle(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "偏好设置" : "Preferences"
    }

    public static func back(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "返回" : "Back"
    }

    public static func unitPrefix(_ unitLabel: String, in lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "单位: \(unitLabel)" : "Unit: \(unitLabel)"
    }

    public static func loadingStats(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "正在加载本地用量统计…" : "Loading local usage stats…"
    }

    public static func launchAtLoginShort(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "开机自启" : "Auto-start"
    }

    // KPI Cards
    public static func totalCardTitle(range: TimeRange, metricMode: MetricMode, in lang: ResolvedLanguage) -> String {
        switch (range, metricMode, lang) {
        case (.today, .netOnly, .zhHans): return "今日净消耗"
        case (.today, .netOnly, .en): return "Today Net"
        case (_, .netOnly, .zhHans): return "净消耗总计"
        case (_, .netOnly, .en): return "Total Net"
        case (.today, .withCache, .zhHans): return "今日总计"
        case (.today, .withCache, .en): return "Today Total"
        case (_, .withCache, .zhHans): return "全口径总计"
        case (_, .withCache, .en): return "Total (All)"
        }
    }

    public static func sessionsAndCalls(
        conversations: Int,
        calls: Int64,
        formattedCalls: String,
        in lang: ResolvedLanguage
    ) -> String {
        switch lang {
        case .zhHans:
            return "\(conversations) 会话 · \(formattedCalls) 调用"
        case .en:
            let sessionUnit = conversations == 1 ? "session" : "sessions"
            let callUnit = calls == 1 ? "call" : "calls"
            return "\(conversations) \(sessionUnit) · \(formattedCalls) \(callUnit)"
        }
    }

    public static func cacheRead(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "缓存读取" : "Cache Read"
    }

    public static func newInput(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "新增输入" : "New Input"
    }

    public static func modelOutput(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "模型输出" : "Output"
    }

    public static func outputShort(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "输出" : "Output"
    }

    public static func hitRateBadge(_ percent: String, in lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "命中率 \(percent)" : "Hit \(percent)"
    }

    public static func shareOfTotal(_ percent: String, in lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "占 \(percent)" : "\(percent) of total"
    }

    // Trend Chart
    public static func chartTitle(range: TimeRange, todayEndHourLabel: String, in lang: ResolvedLanguage) -> String {
        switch (range, lang) {
        case (.today, .zhHans):
            return "今日按小时趋势 (\(todayEndHourLabel))"
        case (.today, .en):
            return "Today Hourly Trend (\(todayEndHourLabel))"
        case (.days7, .zhHans):
            return "近 7 天消耗趋势"
        case (.days7, .en):
            return "7-Day Usage Trend"
        case (.days30, .zhHans):
            return "近 30 天消耗趋势"
        case (.days30, .en):
            return "30-Day Usage Trend"
        case (.all, .zhHans):
            return "全部历史消耗趋势"
        case (.all, .en):
            return "All-Time Usage Trend"
        }
    }

    public static func emptyTrendData(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "暂无趋势数据" : "No trend data yet"
    }

    public static func callsCount(_ calls: Int64, in lang: ResolvedLanguage) -> String {
        switch lang {
        case .zhHans:
            return "\(calls) 调用"
        case .en:
            return "\(calls) \(calls == 1 ? "call" : "calls")"
        }
    }

    public static func tooltipPrimaryLabel(metricMode: MetricMode, in lang: ResolvedLanguage) -> String {
        switch (metricMode, lang) {
        case (.withCache, .zhHans): return "总计"
        case (.withCache, .en): return "Total"
        case (.netOnly, .zhHans): return "净消耗"
        case (.netOnly, .en): return "Net"
        }
    }

    // Model Breakdown
    public static func modelBreakdownTitle(range: TimeRange, in lang: ResolvedLanguage) -> String {
        switch (range, lang) {
        case (.today, .zhHans): return "今日活跃模型"
        case (.today, .en): return "Active Models Today"
        case (_, .zhHans): return "模型分布"
        case (_, .en): return "Model Breakdown"
        }
    }

    public static func modelCount(_ count: Int, in lang: ResolvedLanguage) -> String {
        switch lang {
        case .zhHans:
            return "\(count) 个模型"
        case .en:
            return "\(count) \(count == 1 ? "model" : "models")"
        }
    }

    public static func emptyModelCalls(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "当前时间范围内暂无模型调用" : "No model calls in this time range"
    }

    // Settings
    public static func sectionMenuBarDisplay(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "状态栏显示" : "Menu Bar Display"
    }

    public static func settingMetricScope(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "展示指标" : "Metric Scope"
    }

    public static func settingDisplayMode(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "显示模式" : "Display Mode"
    }

    public static func settingUnitMode(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "数值单位" : "Unit"
    }

    public static func settingDefaultMetric(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "默认口径" : "Default Metric"
    }

    public static func sectionDataSource(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "数据源与监听" : "Data Source & Watcher"
    }

    public static func watcherStatus(sessions: Int, cacheSize: String, in lang: ResolvedLanguage) -> String {
        switch lang {
        case .zhHans:
            return "实时监听中 · 已索引 \(sessions) 个会话 · 缓存 \(cacheSize)"
        case .en:
            let sessionUnit = sessions == 1 ? "session" : "sessions"
            return "Live watching · \(sessions) \(sessionUnit) indexed · Cache \(cacheSize)"
        }
    }

    public static func rebuildingIndex(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "正在重建本地索引…" : "Rebuilding Local Index…"
    }

    public static func rebuildIndex(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "重建本地索引" : "Rebuild Local Index"
    }

    public static func sectionSystemBehavior(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "系统行为" : "System Behavior"
    }

    public static func settingInterfaceLanguage(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "界面语言" : "Language"
    }

    public static func settingLaunchAtLogin(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "登录时自动启动" : "Launch at Login"
    }

    public static func exportCSVButton(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "导出当前范围 CSV 报表" : "Export Current Range CSV"
    }

    // Launch at Login Notes
    public static func launchAtLoginRequiresApp(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans
            ? "需安装为 .app 后方可启用开机自启"
            : "Install as a .app bundle to enable Launch at Login"
    }

    public static func launchAtLoginUnauthorized(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans
            ? "系统设置未授权自启（请在系统设置-登录项中确认）"
            : "Launch at Login not authorized (check System Settings → Login Items)"
    }

    // Save Panel & Toasts
    public static func exportPanelTitle(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "导出 Token 统计报表" : "Export Token Usage Report"
    }

    public static func toastRefreshed(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "已刷新最新用量" : "Usage refreshed"
    }

    public static func toastRebuilt(_ lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "本地索引已重建" : "Local index rebuilt"
    }

    public static func toastExported(_ fileName: String, in lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "已导出至 \(fileName)" : "Exported to \(fileName)"
    }

    public static func toastExportFailed(_ reason: String, in lang: ResolvedLanguage) -> String {
        lang == .zhHans ? "导出失败：\(reason)" : "Export failed: \(reason)"
    }

    // CSV Header
    public static func csvHeader(metricMode: MetricMode, in lang: ResolvedLanguage) -> String {
        let metricLabel = metricMode.uiLabel(in: lang)
        switch lang {
        case .zhHans:
            return "时间,调用次数,新增输入,缓存读取,模型输出,净消耗,含缓存总计,当前口径(\(metricLabel))"
        case .en:
            return "Time,Calls,New Input,Cache Read,Output,Net Total,Total (w/ Cache),Active Metric(\(metricLabel))"
        }
    }
}
