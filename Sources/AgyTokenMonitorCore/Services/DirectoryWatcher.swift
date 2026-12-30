import AppKit
import CoreServices
import Foundation

public final class DirectoryWatcher: @unchecked Sendable {
    private let watchPath: String
    private let queue = DispatchQueue(label: "com.agytoken.monitor.fsevents", qos: .utility)

    private var stream: FSEventStreamRef?
    private var hourTimer: DispatchSourceTimer?
    private var wakeObserver: NSObjectProtocol?
    private var onFileChange: (@Sendable () -> Void)?
    private var onHourOrWake: (@Sendable () -> Void)?
    private var isRunning = false

    public init(path: String) {
        self.watchPath = path
    }

    deinit {
        stop()
    }

    public func start(
        onFileChange: @escaping @Sendable () -> Void,
        onHourOrWake: @escaping @Sendable () -> Void
    ) {
        queue.sync {
            if isRunning { return }
            isRunning = true
            self.onFileChange = onFileChange
            self.onHourOrWake = onHourOrWake

            startFSEventsUnlocked()
            scheduleNextHourTimerUnlocked()
            registerWakeObserverUnlocked()
        }
    }

    public func stop() {
        queue.sync {
            if !isRunning { return }
            isRunning = false

            if let stream {
                FSEventStreamStop(stream)
                FSEventStreamSetDispatchQueue(stream, nil)
                FSEventStreamInvalidate(stream)
                FSEventStreamRelease(stream)
                self.stream = nil
            }

            if let hourTimer {
                hourTimer.cancel()
                self.hourTimer = nil
            }

            if let wakeObserver {
                NSWorkspace.shared.notificationCenter.removeObserver(wakeObserver)
                self.wakeObserver = nil
            }

            self.onFileChange = nil
            self.onHourOrWake = nil
        }
    }

    private func startFSEventsUnlocked() {
        let pathsToWatch = [watchPath] as CFArray
        var context = FSEventStreamContext(
            version: 0,
            info: Unmanaged.passUnretained(self).toOpaque(),
            retain: nil,
            release: nil,
            copyDescription: nil
        )

        let flags = FSEventStreamCreateFlags(
            kFSEventStreamCreateFlagFileEvents | kFSEventStreamCreateFlagIgnoreSelf
        )

        guard let created = FSEventStreamCreate(
            kCFAllocatorDefault,
            DirectoryWatcher.fsEventsCallback,
            &context,
            pathsToWatch,
            FSEventStreamEventId(kFSEventStreamEventIdSinceNow),
            2.0,
            flags
        ) else {
            return
        }

        FSEventStreamSetDispatchQueue(created, queue)
        FSEventStreamStart(created)
        self.stream = created
    }

    private func scheduleNextHourTimerUnlocked() {
        hourTimer?.cancel()
        hourTimer = nil
        guard isRunning else { return }

        let now = Date()
        let cal = Calendar.current
        let nextHour: Date
        if let truncated = cal.dateInterval(of: .hour, for: now)?.end {
            nextHour = truncated.addingTimeInterval(0.5)
        } else {
            let nowEpoch = now.timeIntervalSince1970
            let remaining = 3600.0 - nowEpoch.truncatingRemainder(dividingBy: 3600.0)
            nextHour = now.addingTimeInterval(max(1.0, remaining) + 0.5)
        }

        let delay = max(1.0, nextHour.timeIntervalSince(now))
        let timer = DispatchSource.makeTimerSource(flags: [], queue: queue)
        timer.schedule(deadline: .now() + delay, repeating: .never, leeway: .seconds(1))
        timer.setEventHandler { [weak self] in
            guard let self, self.isRunning else { return }
            let callback = self.onHourOrWake
            self.scheduleNextHourTimerUnlocked()
            callback?()
        }
        timer.resume()
        self.hourTimer = timer
    }

    private func registerWakeObserverUnlocked() {
        wakeObserver = NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didWakeNotification,
            object: nil,
            queue: nil
        ) { [weak self] _ in
            guard let self else { return }
            self.queue.async {
                guard self.isRunning else { return }
                self.scheduleNextHourTimerUnlocked()
                self.onHourOrWake?()
            }
        }
    }

    private static let fsEventsCallback: FSEventStreamCallback = { _, clientCallBackInfo, numEvents, eventPaths, eventFlags, _ in
        guard let info = clientCallBackInfo else { return }
        let watcher = Unmanaged<DirectoryWatcher>.fromOpaque(info).takeUnretainedValue()
        guard watcher.isRunning else { return }

        let pathsPtr = eventPaths.assumingMemoryBound(to: UnsafeMutablePointer<CChar>.self)
        let suffix = "/transcript.jsonl"
        let suffixLen = suffix.utf8.count
        var relevant = false

        for idx in 0..<numEvents {
            let flag = eventFlags[idx]
            if (flag & FSEventStreamEventFlags(kFSEventStreamEventFlagMustScanSubDirs | kFSEventStreamEventFlagRootChanged)) != 0 {
                relevant = true
                break
            }
            let cPath = pathsPtr[idx]
            let pathLen = strlen(cPath)
            if pathLen >= suffixLen {
                let tail = cPath.advanced(by: pathLen - suffixLen)
                if strcmp(tail, suffix) == 0 {
                    relevant = true
                    break
                }
            }
            // Also catch newly created/removed conversation folders or logs folders.
            if (flag & FSEventStreamEventFlags(kFSEventStreamEventFlagItemIsDir)) != 0,
               (flag & FSEventStreamEventFlags(kFSEventStreamEventFlagItemCreated | kFSEventStreamEventFlagItemRemoved | kFSEventStreamEventFlagItemRenamed)) != 0 {
                relevant = true
                break
            }
        }

        if relevant {
            watcher.onFileChange?()
        }
    }
}
