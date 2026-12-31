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
        static let language = "agy.preferences.language"
    }

    private enum LaunchAtLoginNoteKind {
        case requiresAppBundle
        case unauthorized
    }

    private let defaults: UserDefaults
    private var isSyncingLaunchAtLogin = false
    private var launchAtLoginNoteKind: LaunchAtLoginNoteKind?

    @Published public var appLanguage: AppLanguage {
        didSet {
            defaults.set(appLanguage.rawValue, forKey: Keys.language)
            updateLaunchAtLoginNoteLanguage()
        }
    }

    public var resolvedLanguage: ResolvedLanguage {
        appLanguage.resolved()
    }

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
        self.appLanguage = defaults.string(forKey: Keys.language).flatMap(AppLanguage.init(rawValue:)) ?? .system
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

    private func updateLaunchAtLoginNoteLanguage() {
        let lang = resolvedLanguage
        switch launchAtLoginNoteKind {
        case .requiresAppBundle:
            launchAtLoginNote = L10n.launchAtLoginRequiresApp(lang)
        case .unauthorized:
            launchAtLoginNote = L10n.launchAtLoginUnauthorized(lang)
        case nil:
            launchAtLoginNote = nil
        }
    }

    private func applyLaunchAtLogin(_ enabled: Bool) {
        guard isRunningFromAppBundle else {
            launchAtLoginNoteKind = .requiresAppBundle
            updateLaunchAtLoginNoteLanguage()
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
            launchAtLoginNoteKind = nil
            launchAtLoginNote = nil
        } catch {
            launchAtLoginNoteKind = .unauthorized
            updateLaunchAtLoginNoteLanguage()
            refreshLaunchAtLoginStatus()
        }
    }
}
