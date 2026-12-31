import Foundation

public final class UsageCoordinator: @unchecked Sendable {
    public let brainRootPath: String

    private let dbPath: String
    private let engineQueue = DispatchQueue(label: "com.agytoken.monitor.engine", qos: .utility)

    private var store: SQLiteStore?
    private var watcher: DirectoryWatcher?
    private var summaryCallback: (@Sendable (MenuBarSummary) -> Void)?
    private var isStarted = false
    private var lastSummary: MenuBarSummary = .empty

    public init(brainRoot: String? = nil, dbPath: String? = nil) {
        self.brainRootPath = brainRoot ?? (NSHomeDirectory() + "/.gemini/antigravity/brain")
        self.dbPath = dbPath ?? SQLiteStore.defaultDBPath
    }

    deinit {
        stop()
    }

    public func start(onSummaryUpdate: @escaping @Sendable (MenuBarSummary) -> Void) {
        engineQueue.async { [weak self] in
            guard let self else { return }
            self.summaryCallback = onSummaryUpdate
            if self.isStarted {
                onSummaryUpdate(self.lastSummary)
                return
            }
            self.isStarted = true
            self.ensureStoreUnlocked()

            let directoryWatcher = DirectoryWatcher(path: self.brainRootPath)
            self.watcher = directoryWatcher
            directoryWatcher.start(
                onFileChange: { [weak self] in
                    guard let self else { return }
                    self.engineQueue.async {
                        self.performSyncUnlocked(forceRebuild: false, notifyEvenIfUnchanged: false, completion: nil)
                    }
                },
                onHourOrWake: { [weak self] in
                    guard let self else { return }
                    self.engineQueue.async {
                        self.performSyncUnlocked(forceRebuild: false, notifyEvenIfUnchanged: true, completion: nil)
                    }
                }
            )

            self.performSyncUnlocked(forceRebuild: false, notifyEvenIfUnchanged: true, completion: nil)
        }
    }

    public func stop() {
        engineQueue.sync {
            isStarted = false
            watcher?.stop()
            watcher = nil
            summaryCallback = nil
        }
    }

    public func triggerSync(
        forceRebuild: Bool = false,
        completion: (@Sendable (MenuBarSummary) -> Void)? = nil
    ) {
        engineQueue.async { [weak self] in
            guard let self else { return }
            self.ensureStoreUnlocked()
            self.performSyncUnlocked(
                forceRebuild: forceRebuild,
                notifyEvenIfUnchanged: true,
                completion: completion
            )
        }
    }

    public func loadSnapshot(
        range: TimeRange,
        language: ResolvedLanguage = .zhHans,
        completion: @escaping @Sendable (UsageSnapshot) -> Void
    ) {
        engineQueue.async { [weak self] in
            guard let self else { return }
            self.ensureStoreUnlocked()
            let now = Date()
            let snapshot = self.store?.fetchSnapshot(range: range, language: language, now: now)
                ?? UsageSnapshot.empty(range: range, now: now)
            completion(snapshot)
        }
    }

    public func exportCSV(
        range: TimeRange,
        metricMode: MetricMode,
        language: ResolvedLanguage = .zhHans,
        completion: @escaping @Sendable (String) -> Void
    ) {
        engineQueue.async { [weak self] in
            guard let self else { return }
            self.ensureStoreUnlocked()
            let csv = self.store?.exportCSV(range: range, metricMode: metricMode, language: language, now: Date()) ?? ""
            completion(csv)
        }
    }

    private func ensureStoreUnlocked() {
        if store != nil { return }
        store = SQLiteStore(dbPath: dbPath)
    }

    private func performSyncUnlocked(
        forceRebuild: Bool,
        notifyEvenIfUnchanged: Bool,
        completion: (@Sendable (MenuBarSummary) -> Void)?
    ) {
        let startTime = CFAbsoluteTimeGetCurrent()
        ensureStoreUnlocked()
        guard let store else {
            let empty = MenuBarSummary.empty
            completion?(empty)
            return
        }

        var didChange = false

        if forceRebuild {
            store.resetAll()
            let batch = TranscriptScanner.scanAll(brainRoot: brainRootPath, existingStates: [:])
            if !batch.isEmpty {
                try? store.applyBatch(batch)
                didChange = true
            }
        } else {
            let existing = store.loadFileStates()
            let batch = TranscriptScanner.scanAll(brainRoot: brainRootPath, existingStates: existing)
            if batch.requiresRebuild {
                store.resetAll()
                let rebuilt = TranscriptScanner.scanAll(brainRoot: brainRootPath, existingStates: [:])
                if !rebuilt.isEmpty {
                    try? store.applyBatch(rebuilt)
                }
                didChange = true
            } else if !batch.isEmpty {
                try? store.applyBatch(batch)
                didChange = true
            }
        }

        let elapsedMs = (CFAbsoluteTimeGetCurrent() - startTime) * 1000.0
        var summary = store.fetchMenuBarSummary(now: Date())
        summary.lastSyncDurationMs = elapsedMs
        self.lastSummary = summary

        if didChange || notifyEvenIfUnchanged {
            self.summaryCallback?(summary)
        }
        completion?(summary)
    }
}
