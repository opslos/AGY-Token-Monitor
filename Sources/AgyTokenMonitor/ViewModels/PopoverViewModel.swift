import AppKit
import Combine
import Foundation
import UniformTypeIdentifiers
import AgyTokenMonitorCore

public enum PopoverPage: Equatable, Sendable {
    case dashboard
    case settings
}

@MainActor
public final class PopoverViewModel: ObservableObject {
    @Published public var currentPage: PopoverPage
    @Published public var snapshot: UsageSnapshot?
    @Published public var isLoading: Bool = false
    @Published public var isSyncing: Bool = false
    @Published public var isRebuilding: Bool = false
    @Published public var toastMessage: String?
    @Published public var hoveredTrendIndex: Int?

    private let coordinator: UsageCoordinator
    private let preferences: AppPreferences
    private let onQuitHandler: @MainActor () -> Void
    private var rangeCancellable: AnyCancellable?
    private var toastTask: Task<Void, Never>?

    public init(
        coordinator: UsageCoordinator,
        preferences: AppPreferences,
        initialPage: PopoverPage = .dashboard,
        onQuit: @escaping @MainActor () -> Void
    ) {
        self.coordinator = coordinator
        self.preferences = preferences
        self.currentPage = initialPage
        self.onQuitHandler = onQuit

        rangeCancellable = preferences.$timeRange
            .dropFirst()
            .removeDuplicates()
            .receive(on: DispatchQueue.main)
            .sink { [weak self] range in
                Task { @MainActor [weak self] in
                    self?.loadSnapshot(for: range)
                }
            }

        refreshSnapshot()
    }

    public func cancelPendingTasks() {
        toastTask?.cancel()
        toastTask = nil
    }

    public var brainRootDisplayPath: String {
        let path = coordinator.brainRootPath
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        if path.hasPrefix(home) {
            return "~" + path.dropFirst(home.count)
        }
        return path
    }

    public func refreshSnapshot() {
        loadSnapshot(for: preferences.timeRange)
    }

    private func loadSnapshot(for range: TimeRange) {
        if snapshot == nil {
            isLoading = true
        }
        let language = preferences.resolvedLanguage
        coordinator.loadSnapshot(range: range, language: language) { [weak self] loaded in
            Task { @MainActor [weak self] in
                guard let self else { return }
                // Discard stale async results if user switched range while loading.
                guard self.preferences.timeRange == loaded.range else { return }
                self.snapshot = loaded
                self.hoveredTrendIndex = nil
                self.isLoading = false
            }
        }
    }

    public func triggerManualRefresh() {
        guard !isSyncing else { return }
        isSyncing = true
        coordinator.triggerSync(forceRebuild: false) { [weak self] _ in
            Task { @MainActor [weak self] in
                guard let self else { return }
                self.isSyncing = false
                self.refreshSnapshot()
                self.showToast(L10n.toastRefreshed(self.preferences.resolvedLanguage))
            }
        }
    }

    public func rebuildIndex() {
        guard !isRebuilding else { return }
        isRebuilding = true
        coordinator.triggerSync(forceRebuild: true) { [weak self] _ in
            Task { @MainActor [weak self] in
                guard let self else { return }
                self.isRebuilding = false
                self.refreshSnapshot()
                self.showToast(L10n.toastRebuilt(self.preferences.resolvedLanguage))
            }
        }
    }

    public func exportCSV() {
        let range = preferences.timeRange
        let metric = preferences.metricMode
        let language = preferences.resolvedLanguage
        coordinator.exportCSV(range: range, metricMode: metric, language: language) { [weak self] csvContent in
            Task { @MainActor [weak self] in
                guard let self else { return }
                self.presentSavePanel(csv: csvContent, range: range)
            }
        }
    }

    public func quitApp() {
        onQuitHandler()
    }

    private func presentSavePanel(csv: String, range: TimeRange) {
        let lang = preferences.resolvedLanguage
        let panel = NSSavePanel()
        panel.title = L10n.exportPanelTitle(lang)
        panel.nameFieldStringValue = "agy_tokens_\(range.fileSlug).csv"
        panel.allowedContentTypes = [.commaSeparatedText]
        panel.canCreateDirectories = true

        NSApp.activate(ignoringOtherApps: true)
        let response = panel.runModal()
        guard response == .OK, let url = panel.url else { return }

        do {
            // Prefix UTF-8 BOM so localized headers render cleanly in Excel/Numbers.
            let bomCSV = "\u{FEFF}" + csv
            try bomCSV.write(to: url, atomically: true, encoding: .utf8)
            showToast(L10n.toastExported(url.lastPathComponent, in: lang))
        } catch {
            showToast(L10n.toastExportFailed(error.localizedDescription, in: lang))
        }
    }

    private func showToast(_ message: String) {
        toastTask?.cancel()
        toastMessage = message
        toastTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 2_200_000_000)
            guard !Task.isCancelled else { return }
            self?.toastMessage = nil
        }
    }
}
