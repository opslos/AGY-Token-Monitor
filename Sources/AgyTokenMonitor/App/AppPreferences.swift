import Foundation
import ServiceManagement
import AgyTokenMonitorCore

@MainActor
public final class AppPreferences: ObservableObject {
    private enum Keys {
        static let timeRange = "agy.preferences.timeRange"
        static let metricMode = "agy.preferences.metricMode"
        static let unitMode = "agy.preferences.unitMode"
        static let chartMode = "agy.preferences.chartMode"
        static let menuBarDisplayMode = "agy.preferences.menuBarDisplayMode"
        static let menuBarScope = "agy.preferences.menuBarScope"
    }

    private let defaults: UserDefaults
    private var isSyncingLaunchAtLogin = false

    @Published public var timeRange: TimeRange {
        didSet { defaults.set(timeRange.rawValue, forKey: Keys.timeRange) }
    }

    @Published public var metricMode: MetricMode {
        didSet { defaults.set(metricMode.rawValue, forKey: Keys.metricMode) }
    }

    @Published public var unitMode: UnitMode {
        didSet { defaults.set(unitMode.rawValue, forKey: Keys.unitMode) }
    }

    @Published public var chartMode: ChartMode {
        didSet { defaults.set(chartMode.rawValue, forKey: Keys.chartMode) }
    }

    @Published public var menuBarDisplayMode: MenuBarDisplayMode {
        didSet { defaults.set(menuBarDisplayMode.rawValue, forKey: Keys.menuBarDisplayMode) }
    }

    @Published public var menuBarScope: MenuBarScope {
        didSet { defaults.set(menuBarScope.rawValue, forKey: Keys.menuBarScope) }
    }

    @Published public var launchAtLogin: Bool = false {
        didSet {
            guard !isSyncingLaunchAtLogin else { return }
            applyLaunchAtLogin(launchAtLogin)
        }
    }

    @Published public var launchAtLoginNote: String?

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        self.timeRange = defaults.string(forKey: Keys.timeRange).flatMap(TimeRange.init(rawValue:)) ?? .days7
        self.metricMode = defaults.string(forKey: Keys.metricMode).flatMap(MetricMode.init(rawValue:)) ?? .withCache
        self.unitMode = defaults.string(forKey: Keys.unitMode).flatMap(UnitMode.init(rawValue:)) ?? .yi
        self.chartMode = defaults.string(forKey: Keys.chartMode).flatMap(ChartMode.init(rawValue:)) ?? .total
        self.menuBarDisplayMode = defaults.string(forKey: Keys.menuBarDisplayMode).flatMap(MenuBarDisplayMode.init(rawValue:)) ?? .minimal
        self.menuBarScope = defaults.string(forKey: Keys.menuBarScope).flatMap(MenuBarScope.init(rawValue:)) ?? .todayWithCache
        refreshLaunchAtLoginStatus()
    }

    public var isRunningFromAppBundle: Bool {
        Bundle.main.bundleURL.pathExtension == "app" && Bundle.main.bundleIdentifier != nil
    }

    public func refreshLaunchAtLoginStatus() {
        isSyncingLaunchAtLogin = true
        defer { isSyncingLaunchAtLogin = false }
        guard isRunningFromAppBundle else {
            launchAtLogin = false
            return
        }
        launchAtLogin = (SMAppService.mainApp.status == .enabled)
    }

    private func applyLaunchAtLogin(_ enabled: Bool) {
        guard isRunningFromAppBundle else {
            launchAtLoginNote = "需安装为 .app 后方可启用开机自启"
            isSyncingLaunchAtLogin = true
            launchAtLogin = false
            isSyncingLaunchAtLogin = false
            return
        }
        do {
            if enabled {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
            launchAtLoginNote = nil
        } catch {
            launchAtLoginNote = "系统设置未授权自启（请在系统设置-登录项中确认）"
            refreshLaunchAtLoginStatus()
        }
    }
}

// MARK: - Simplified Chinese UI Display Labels

extension TimeRange {
    var uiLabel: String {
        switch self {
        case .today: return "今日"
        case .days7: return "7天"
        case .days30: return "30天"
        case .all: return "全部"
        }
    }
}

extension MetricMode {
    var uiShortLabel: String {
        switch self {
        case .withCache: return "含缓存"
        case .netOnly: return "净消耗"
        }
    }

    var uiSettingsLabel: String {
        switch self {
        case .withCache: return "含缓存"
        case .netOnly: return "仅净消耗"
        }
    }
}

extension UnitMode {
    var uiLabel: String {
        switch self {
        case .auto: return "自动"
        case .yi: return "亿"
        case .million: return "M"
        case .exact: return "精确值"
        }
    }
}

extension MenuBarDisplayMode {
    var uiShortLabel: String {
        switch self {
        case .minimal: return "极简"
        case .net: return "净消耗"
        case .dual: return "双指标"
        }
    }
}

extension MenuBarScope {
    var uiLabel: String {
        switch self {
        case .todayWithCache: return "今日总计 (含缓存)"
        case .todayNet: return "今日净消耗"
        case .days7WithCache: return "近 7 天 (含缓存)"
        }
    }
}

extension ChartMode {
    var uiLabel: String {
        switch self {
        case .total: return "总计"
        case .breakdown: return "分项"
        }
    }
}
