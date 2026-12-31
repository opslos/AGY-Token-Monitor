import AppKit
import Combine
import SwiftUI
import AgyTokenMonitorCore

@main
struct AgyTokenMonitorMain {
    @MainActor
    static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let delegate = AppDelegate()
        app.delegate = delegate
        withExtendedLifetime(delegate) {
            app.run()
        }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSPopoverDelegate {
    private let coordinator = UsageCoordinator()
    private let preferences = AppPreferences()

    private var statusItem: NSStatusItem?
    private var popover: NSPopover?
    private var popoverViewModel: PopoverViewModel?
    private var teardownWorkItem: DispatchWorkItem?
    private var latestSummary: MenuBarSummary?
    private var prefCancellable: AnyCancellable?

    func applicationDidFinishLaunching(_ notification: Notification) {
        setupStatusItem()
        observePreferences()
        startEngine()
    }

    func applicationWillTerminate(_ notification: Notification) {
        teardownWorkItem?.cancel()
        teardownWorkItem = nil
        popover?.contentViewController = nil
        popoverViewModel = nil
        coordinator.stop()
    }

    private func setupStatusItem() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        let lang = preferences.resolvedLanguage
        if let button = item.button {
            let symbolConfig = NSImage.SymbolConfiguration(pointSize: 13, weight: .medium)
            if let image = NSImage(systemSymbolName: "sparkles", accessibilityDescription: L10n.appTitle(lang))?
                .withSymbolConfiguration(symbolConfig) {
                image.isTemplate = true
                button.image = image
            }
            button.imagePosition = .imageLeading
            button.font = NSFont.monospacedDigitSystemFont(ofSize: 12, weight: .medium)
            button.title = " --"
            button.toolTip = L10n.appTitle(lang)
            button.target = self
            button.action = #selector(handleStatusItemClick(_:))
            button.sendAction(on: [.leftMouseUp, .rightMouseUp])
        }
        statusItem = item
    }

    private func observePreferences() {
        prefCancellable = preferences.objectWillChange
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in
                Task { @MainActor [weak self] in
                    self?.updateStatusBarTitle()
                }
            }
    }

    private func startEngine() {
        coordinator.start { [weak self] summary in
            Task { @MainActor [weak self] in
                guard let self else { return }
                self.latestSummary = summary
                self.updateStatusBarTitle()
                // Only push updates to SwiftUI when the popover is actively shown.
                if self.popover?.isShown == true {
                    self.popoverViewModel?.refreshSnapshot()
                }
            }
        }
    }

    private func updateStatusBarTitle() {
        guard let button = statusItem?.button else { return }
        let lang = preferences.resolvedLanguage
        button.toolTip = L10n.appTitle(lang)
        button.image?.accessibilityDescription = L10n.appTitle(lang)

        guard let summary = latestSummary else {
            button.title = " --"
            return
        }

        let primary: Int64
        let net: Int64
        let input: Int64
        let output: Int64

        switch preferences.menuBarScope {
        case .todayWithCache:
            primary = summary.todayWithCache
            net = summary.todayNet
            input = summary.todayInput
            output = summary.todayOutput
        case .todayNet:
            primary = summary.todayNet
            net = summary.todayNet
            input = summary.todayInput
            output = summary.todayOutput
        case .days7WithCache:
            primary = summary.days7WithCache
            net = summary.days7Net
            input = summary.days7Input
            output = summary.days7Output
        }

        let unit = preferences.unitMode
        switch preferences.menuBarDisplayMode {
        case .minimal:
            let formatted = compactToken(primary, unit: unit, language: lang)
            button.title = " \(formatted)"
        case .net:
            let formatted = compactToken(net, unit: unit, language: lang)
            button.title = L10n.statusBarNet(formatted, in: lang)
        case .dual:
            let inStr = compactToken(input, unit: unit, language: lang)
            let outStr = compactToken(output, unit: unit, language: lang)
            button.title = L10n.statusBarDual(input: inStr, output: outStr, in: lang)
        }
    }

    private func compactToken(_ value: Int64, unit: UnitMode, language: ResolvedLanguage) -> String {
        TokenFormatter.format(value, unit: unit, compact: true, language: language)
            .replacingOccurrences(of: " ", with: "")
    }

    // MARK: - Status Item Actions

    @objc private func handleStatusItemClick(_ sender: NSStatusBarButton) {
        guard let event = NSApp.currentEvent else {
            togglePopover()
            return
        }
        let isRightClick = event.type == .rightMouseUp
            || (event.type == .leftMouseUp && event.modifierFlags.contains(.control))
        if isRightClick {
            showContextMenu()
        } else {
            togglePopover()
        }
    }

    private func showContextMenu() {
        guard let statusItem else { return }
        let lang = preferences.resolvedLanguage
        let menu = NSMenu()

        let refreshItem = NSMenuItem(title: L10n.menuRefresh(lang), action: #selector(menuRefreshAction), keyEquivalent: "r")
        refreshItem.target = self
        menu.addItem(refreshItem)

        let settingsItem = NSMenuItem(title: L10n.menuPreferences(lang), action: #selector(menuOpenSettingsAction), keyEquivalent: ",")
        settingsItem.target = self
        menu.addItem(settingsItem)

        menu.addItem(.separator())

        let quitItem = NSMenuItem(title: L10n.menuQuit(lang), action: #selector(menuQuitAction), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)

        statusItem.menu = menu
        statusItem.button?.performClick(nil)
        statusItem.menu = nil
    }

    @objc private func menuRefreshAction() {
        coordinator.triggerSync(forceRebuild: false, completion: nil)
    }

    @objc private func menuOpenSettingsAction() {
        openPopover(initialPage: .settings)
    }

    @objc private func menuQuitAction() {
        NSApp.terminate(nil)
    }

    // MARK: - Lazy Popover Lifecycle & 3-Second Teardown

    private func togglePopover() {
        if let popover, popover.isShown {
            popover.performClose(nil)
        } else {
            openPopover(initialPage: .dashboard)
        }
    }

    private func openPopover(initialPage: PopoverPage) {
        guard let button = statusItem?.button else { return }

        // Cancel pending memory teardown if reopened within 3 seconds.
        teardownWorkItem?.cancel()
        teardownWorkItem = nil

        let pop: NSPopover
        if let existing = popover {
            pop = existing
        } else {
            let created = NSPopover()
            created.contentSize = NSSize(width: 420, height: 570)
            created.behavior = .transient
            created.animates = true
            created.delegate = self
            popover = created
            pop = created
        }

        if let existingVM = popoverViewModel, pop.contentViewController != nil {
            existingVM.currentPage = initialPage
            existingVM.refreshSnapshot()
        } else {
            let vm = PopoverViewModel(
                coordinator: coordinator,
                preferences: preferences,
                initialPage: initialPage,
                onQuit: { NSApp.terminate(nil) }
            )
            popoverViewModel = vm
            let rootView = PopoverRootView(viewModel: vm, preferences: preferences)
            let hosting = NSHostingController(rootView: rootView)
            hosting.view.frame = NSRect(x: 0, y: 0, width: 420, height: 570)
            pop.contentViewController = hosting
        }

        if !pop.isShown {
            pop.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
        }
        pop.contentViewController?.view.window?.makeKey()
    }

    func popoverDidClose(_ notification: Notification) {
        schedulePopoverTeardown()
    }

    private func schedulePopoverTeardown() {
        teardownWorkItem?.cancel()
        let work = DispatchWorkItem { [weak self] in
            MainActor.assumeIsolated {
                guard let self else { return }
                guard self.popover?.isShown != true else { return }
                self.popoverViewModel?.cancelPendingTasks()
                self.popover?.contentViewController = nil
                self.popoverViewModel = nil
                self.teardownWorkItem = nil
            }
        }
        teardownWorkItem = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 3.0, execute: work)
    }
}
