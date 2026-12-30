import Darwin
import Foundation

public struct FileState: Sendable, Equatable {
    public let path: String
    public let convId: String
    public let fileSize: Int64
    public let lastOffset: Int64
    public let mtime: Double

    public init(path: String, convId: String, fileSize: Int64, lastOffset: Int64, mtime: Double) {
        self.path = path
        self.convId = convId
        self.fileSize = fileSize
        self.lastOffset = lastOffset
        self.mtime = mtime
    }
}

public struct HourModelKey: Hashable, Sendable {
    public let hourTs: Int64
    public let model: String

    public init(hourTs: Int64, model: String) {
        self.hourTs = hourTs
        self.model = model
    }
}

public struct UsageDelta: Sendable, Equatable {
    public var calls: Int64
    public var inputTokens: Int64
    public var cacheReadTokens: Int64
    public var outputTokens: Int64

    public init(
        calls: Int64 = 0,
        inputTokens: Int64 = 0,
        cacheReadTokens: Int64 = 0,
        outputTokens: Int64 = 0
    ) {
        self.calls = calls
        self.inputTokens = inputTokens
        self.cacheReadTokens = cacheReadTokens
        self.outputTokens = outputTokens
    }

    public mutating func add(_ other: UsageDelta) {
        calls += other.calls
        inputTokens += other.inputTokens
        cacheReadTokens += other.cacheReadTokens
        outputTokens += other.outputTokens
    }
}

public struct HourConvKey: Hashable, Sendable {
    public let hourTs: Int64
    public let convId: String

    public init(hourTs: Int64, convId: String) {
        self.hourTs = hourTs
        self.convId = convId
    }
}

public struct FileScanResult: Sendable {
    public let fileState: FileState
    public let deltas: [HourModelKey: UsageDelta]
    public let convHours: Set<HourConvKey>
    public let wasTruncated: Bool
    public let bytesScanned: Int64

    public init(
        fileState: FileState,
        deltas: [HourModelKey: UsageDelta],
        convHours: Set<HourConvKey>,
        wasTruncated: Bool,
        bytesScanned: Int64
    ) {
        self.fileState = fileState
        self.deltas = deltas
        self.convHours = convHours
        self.wasTruncated = wasTruncated
        self.bytesScanned = bytesScanned
    }
}

public struct ScanBatch: Sendable {
    public var updatedFiles: [FileState]
    public var deltas: [HourModelKey: UsageDelta]
    public var convHours: Set<HourConvKey>
    public var requiresRebuild: Bool

    public init(
        updatedFiles: [FileState] = [],
        deltas: [HourModelKey: UsageDelta] = [:],
        convHours: Set<HourConvKey> = [],
        requiresRebuild: Bool = false
    ) {
        self.updatedFiles = updatedFiles
        self.deltas = deltas
        self.convHours = convHours
        self.requiresRebuild = requiresRebuild
    }

    public var isEmpty: Bool {
        updatedFiles.isEmpty && deltas.isEmpty && convHours.isEmpty
    }
}

public enum TranscriptScanner {
    public static let readBufferSize: Int = 65536
    private static let maxReusableLineCapacity: Int = 262_144

    private static let needleInputTokens: [UInt8] = Array("input_tokens".utf8)
    private static let needleOutputTokens: [UInt8] = Array("output_tokens".utf8)

    private static let keyCreatedAt: [UInt8] = Array("created_at".utf8)
    private static let keyModel: [UInt8] = Array("model".utf8)
    private static let keyInputTokens: [UInt8] = Array("input_tokens".utf8)
    private static let keyCacheReadTokens: [UInt8] = Array("cache_read_tokens".utf8)
    private static let keyOutputTokens: [UInt8] = Array("output_tokens".utf8)
    private static let keyUsage: [UInt8] = Array("usage".utf8)

    private struct ParsedUsageLine {
        var timestamp: Int64
        var model: String
        var inputTokens: Int64
        var cacheReadTokens: Int64
        var outputTokens: Int64
    }

    /// Discovers all `<brainRoot>/*/.system_generated/logs/transcript.jsonl` files.
    public static func discoverTranscriptFiles(brainRoot: String) -> [(path: String, convId: String)] {
        guard let dir = opendir(brainRoot) else { return [] }
        defer { closedir(dir) }

        var results: [(path: String, convId: String)] = []
        let basePath = brainRoot.hasSuffix("/") ? String(brainRoot.dropLast()) : brainRoot

        while let entryPtr = readdir(dir) {
            let entry = entryPtr.pointee
            let nameLen = Int(entry.d_namlen)
            if nameLen == 0 { continue }

            let name: String = withUnsafePointer(to: entry.d_name) { ptr in
                ptr.withMemoryRebound(to: UInt8.self, capacity: nameLen) { u8Ptr in
                    String(decoding: UnsafeBufferPointer(start: u8Ptr, count: nameLen), as: UTF8.self)
                }
            }

            if name == "." || name == ".." || name.hasPrefix(".") { continue }

            let transcriptPath = "\(basePath)/\(name)/.system_generated/logs/transcript.jsonl"
            var st = stat()
            if stat(transcriptPath, &st) == 0 && (st.st_mode & S_IFMT) == S_IFREG {
                results.append((path: transcriptPath, convId: name))
            }
        }
        return results
    }

    /// Incrementally scans all transcripts under `brainRoot` using `existingStates`.
    public static func scanAll(
        brainRoot: String,
        existingStates: [String: FileState]
    ) -> ScanBatch {
        let discovered = discoverTranscriptFiles(brainRoot: brainRoot)
        let discoveredPaths = Set(discovered.map(\.path))

        // If any previously indexed file was deleted from disk, request a clean rebuild.
        for oldPath in existingStates.keys where !discoveredPaths.contains(oldPath) {
            return ScanBatch(requiresRebuild: true)
        }

        var batch = ScanBatch()
        var readBuf = [UInt8](repeating: 0, count: readBufferSize)
        var lineBuf: [UInt8] = []
        lineBuf.reserveCapacity(readBufferSize)

        for item in discovered {
            let prev = existingStates[item.path]
            var st = stat()
            guard stat(item.path, &st) == 0 else { continue }

            let currentSize = Int64(st.st_size)
            let currentMtime = Double(st.st_mtimespec.tv_sec) + Double(st.st_mtimespec.tv_nsec) / 1_000_000_000.0

            if let prev {
                if currentSize < prev.lastOffset {
                    // File shrank or was rewritten; signal full rebuild to avoid stale aggregates.
                    return ScanBatch(requiresRebuild: true)
                }
                if currentSize == prev.lastOffset && currentMtime == prev.mtime {
                    continue
                }
            }

            let startOffset = prev?.lastOffset ?? 0
            let fileResult: FileScanResult? = autoreleasepool {
                scanFile(
                    path: item.path,
                    convId: item.convId,
                    startOffset: startOffset,
                    readBuf: &readBuf,
                    lineBuf: &lineBuf
                )
            }

            guard let result = fileResult else { continue }
            if result.wasTruncated {
                return ScanBatch(requiresRebuild: true)
            }

            batch.updatedFiles.append(result.fileState)
            for (k, v) in result.deltas {
                if var existing = batch.deltas[k] {
                    existing.add(v)
                    batch.deltas[k] = existing
                } else {
                    batch.deltas[k] = v
                }
            }
            batch.convHours.formUnion(result.convHours)
        }

        return batch
    }

    /// Scans a single `transcript.jsonl` file starting from `startOffset` using a fixed 64KB `pread` buffer.
    public static func scanFile(
        path: String,
        convId: String,
        startOffset: Int64 = 0
    ) -> FileScanResult? {
        var readBuf = [UInt8](repeating: 0, count: readBufferSize)
        var lineBuf: [UInt8] = []
        lineBuf.reserveCapacity(readBufferSize)
        return autoreleasepool {
            scanFile(
                path: path,
                convId: convId,
                startOffset: startOffset,
                readBuf: &readBuf,
                lineBuf: &lineBuf
            )
        }
    }

    private static func scanFile(
        path: String,
        convId: String,
        startOffset: Int64,
        readBuf: inout [UInt8],
        lineBuf: inout [UInt8]
    ) -> FileScanResult? {
        let fd = open(path, O_RDONLY | O_CLOEXEC)
        guard fd >= 0 else { return nil }
        defer { close(fd) }

        var st = stat()
        guard fstat(fd, &st) == 0 else { return nil }

        let fileSize = Int64(st.st_size)
        let mtime = Double(st.st_mtimespec.tv_sec) + Double(st.st_mtimespec.tv_nsec) / 1_000_000_000.0

        var wasTruncated = false
        var effectiveStartOffset = max(Int64(0), startOffset)
        if fileSize < effectiveStartOffset {
            wasTruncated = true
            effectiveStartOffset = 0
        }

        var deltas: [HourModelKey: UsageDelta] = [:]
        var convHours: Set<HourConvKey> = []

        var readOffset = effectiveStartOffset
        var committedOffset = effectiveStartOffset
        lineBuf.removeAll(keepingCapacity: true)

        let fallbackTimestamp = Int64(st.st_mtimespec.tv_sec)
        let tzOffsetSeconds = Int64(TimeZone.current.secondsFromGMT())

        while readOffset < fileSize {
            let bytesRead = readBuf.withUnsafeMutableBytes { rawBuf -> Int in
                guard let base = rawBuf.baseAddress else { return -1 }
                return pread(fd, base, readBufferSize, off_t(readOffset))
            }
            if bytesRead <= 0 { break }

            readBuf.withUnsafeBufferPointer { chunkPtr in
                guard let base = chunkPtr.baseAddress else { return }
                var pos = 0
                while pos < bytesRead {
                    let remaining = bytesRead - pos
                    if let nlRaw = memchr(base.advanced(by: pos), 0x0A, remaining) {
                        let nlIdx = base.distance(to: nlRaw.assumingMemoryBound(to: UInt8.self))
                        let segLen = nlIdx - pos

                        if lineBuf.isEmpty {
                            // Zero-copy fast path: entire line resides inside the 64KB read buffer.
                            processRawLine(
                                ptr: base.advanced(by: pos),
                                len: segLen,
                                fallbackTimestamp: fallbackTimestamp,
                                tzOffsetSeconds: tzOffsetSeconds,
                                convId: convId,
                                deltas: &deltas,
                                convHours: &convHours
                            )
                        } else {
                            if segLen > 0 {
                                lineBuf.append(contentsOf: UnsafeBufferPointer(start: base.advanced(by: pos), count: segLen))
                            }
                            lineBuf.withUnsafeBufferPointer { lPtr in
                                if let lBase = lPtr.baseAddress {
                                    processRawLine(
                                        ptr: lBase,
                                        len: lPtr.count,
                                        fallbackTimestamp: fallbackTimestamp,
                                        tzOffsetSeconds: tzOffsetSeconds,
                                        convId: convId,
                                        deltas: &deltas,
                                        convHours: &convHours
                                    )
                                }
                            }
                            if lineBuf.capacity > maxReusableLineCapacity {
                                lineBuf = []
                                lineBuf.reserveCapacity(readBufferSize)
                            } else {
                                lineBuf.removeAll(keepingCapacity: true)
                            }
                        }

                        pos = nlIdx + 1
                        committedOffset = readOffset + Int64(pos)
                    } else {
                        // Partial line spanning chunk boundary or EOF without trailing newline.
                        lineBuf.append(contentsOf: UnsafeBufferPointer(start: base.advanced(by: pos), count: remaining))
                        pos = bytesRead
                    }
                }
            }

            readOffset += Int64(bytesRead)
        }

        // Handle EOF without trailing newline: only commit if it is a complete JSON object.
        if !lineBuf.isEmpty {
            let isCompleteObject = lineBuf.withUnsafeBufferPointer { lPtr -> Bool in
                guard let base = lPtr.baseAddress else { return false }
                return isCompleteJSONLine(ptr: base, len: lPtr.count)
            }
            if isCompleteObject {
                lineBuf.withUnsafeBufferPointer { lPtr in
                    if let base = lPtr.baseAddress {
                        processRawLine(
                            ptr: base,
                            len: lPtr.count,
                            fallbackTimestamp: fallbackTimestamp,
                            tzOffsetSeconds: tzOffsetSeconds,
                            convId: convId,
                            deltas: &deltas,
                            convHours: &convHours
                        )
                    }
                }
                committedOffset = readOffset
            }
            if lineBuf.capacity > maxReusableLineCapacity {
                lineBuf = []
                lineBuf.reserveCapacity(readBufferSize)
            } else {
                lineBuf.removeAll(keepingCapacity: true)
            }
        }

        let state = FileState(
            path: path,
            convId: convId,
            fileSize: fileSize,
            lastOffset: committedOffset,
            mtime: mtime
        )
        return FileScanResult(
            fileState: state,
            deltas: deltas,
            convHours: convHours,
            wasTruncated: wasTruncated,
            bytesScanned: max(Int64(0), committedOffset - effectiveStartOffset)
        )
    }

    private static func processRawLine(
        ptr: UnsafePointer<UInt8>,
        len: Int,
        fallbackTimestamp: Int64,
        tzOffsetSeconds: Int64,
        convId: String,
        deltas: inout [HourModelKey: UsageDelta],
        convHours: inout Set<HourConvKey>
    ) {
        if len < 16 { return }

        // Fast-path byte pruning with memmem BEFORE any String/JSON allocation.
        let hasNeedle = needleInputTokens.withUnsafeBufferPointer { inPtr -> Bool in
            if memmem(ptr, len, inPtr.baseAddress, inPtr.count) != nil { return true }
            return needleOutputTokens.withUnsafeBufferPointer { outPtr -> Bool in
                memmem(ptr, len, outPtr.baseAddress, outPtr.count) != nil
            }
        }
        guard hasNeedle else { return }

        guard let parsed = parseTopLevelUsage(
            ptr: ptr,
            len: len,
            fallbackTimestamp: fallbackTimestamp
        ) else {
            return
        }

        let hourTs = floorToLocalHour(epochSeconds: parsed.timestamp, tzOffsetSeconds: tzOffsetSeconds)
        let key = HourModelKey(hourTs: hourTs, model: parsed.model)
        let delta = UsageDelta(
            calls: 1,
            inputTokens: parsed.inputTokens,
            cacheReadTokens: parsed.cacheReadTokens,
            outputTokens: parsed.outputTokens
        )
        if var existing = deltas[key] {
            existing.add(delta)
            deltas[key] = existing
        } else {
            deltas[key] = delta
        }
        convHours.insert(HourConvKey(hourTs: hourTs, convId: convId))
    }

    private static func floorToLocalHour(epochSeconds: Int64, tzOffsetSeconds: Int64) -> Int64 {
        let local = epochSeconds + tzOffsetSeconds
        var rem = local % 3600
        if rem < 0 { rem += 3600 }
        return epochSeconds - rem
    }

    private static func isCompleteJSONLine(ptr: UnsafePointer<UInt8>, len: Int) -> Bool {
        var end = len
        while end > 0 {
            let b = ptr[end - 1]
            if b == 0x20 || b == 0x09 || b == 0x0D || b == 0x0A {
                end -= 1
            } else {
                break
            }
        }
        var start = 0
        while start < end {
            let b = ptr[start]
            if b == 0x20 || b == 0x09 || b == 0x0D || b == 0x0A {
                start += 1
            } else {
                break
            }
        }
        guard start < end, ptr[start] == 0x7B, ptr[end - 1] == 0x7D else { return false }

        // Verify balanced braces outside strings.
        var depth = 0
        var inString = false
        var i = start
        while i < end {
            let b = ptr[i]
            if inString {
                if b == 0x5C {
                    i += 2
                    continue
                }
                if b == 0x22 { inString = false }
            } else {
                if b == 0x22 {
                    inString = true
                } else if b == 0x7B {
                    depth += 1
                } else if b == 0x7D {
                    depth -= 1
                    if depth == 0 && i == end - 1 { return true }
                }
            }
            i += 1
        }
        return false
    }

    /// Lightweight byte-level top-level JSON object scanner that extracts only the 5 scalar fields
    /// without allocating large string fields (`content`, `thinking`, etc.).
    private static func parseTopLevelUsage(
        ptr: UnsafePointer<UInt8>,
        len: Int,
        fallbackTimestamp: Int64
    ) -> ParsedUsageLine? {
        var i = 0
        skipWS(ptr, len, &i)
        guard i < len, ptr[i] == 0x7B else { return nil } // '{'
        i += 1

        var createdAt: Int64?
        var modelStart = 0
        var modelEnd = 0
        var modelHasEscape = false
        var hasModel = false

        var inputTokens: Int64 = 0
        var cacheReadTokens: Int64 = 0
        var outputTokens: Int64 = 0
        var hasInput = false
        var hasCacheRead = false
        var hasOutput = false

        while i < len {
            skipWS(ptr, len, &i)
            if i >= len { break }
            if ptr[i] == 0x7D { break } // '}'
            if ptr[i] == 0x2C { // ','
                i += 1
                continue
            }
            guard ptr[i] == 0x22 else { return nil } // '"'
            i += 1
            let keyStart = i
            while i < len {
                let b = ptr[i]
                if b == 0x5C {
                    i += 2
                    continue
                }
                if b == 0x22 { break }
                i += 1
            }
            guard i < len else { return nil }
            let keyEnd = i
            i += 1 // closing '"'

            skipWS(ptr, len, &i)
            guard i < len, ptr[i] == 0x3A else { return nil } // ':'
            i += 1
            skipWS(ptr, len, &i)
            guard i < len else { return nil }

            let keyLen = keyEnd - keyStart
            let keyPtr = ptr.advanced(by: keyStart)

            if bytesEqual(keyPtr, keyLen, keyInputTokens) {
                if let val = parseInt64Value(ptr, len, &i) {
                    inputTokens = val
                    hasInput = true
                } else {
                    skipJSONValue(ptr, len, &i)
                }
            } else if bytesEqual(keyPtr, keyLen, keyOutputTokens) {
                if let val = parseInt64Value(ptr, len, &i) {
                    outputTokens = val
                    hasOutput = true
                } else {
                    skipJSONValue(ptr, len, &i)
                }
            } else if bytesEqual(keyPtr, keyLen, keyCacheReadTokens) {
                if let val = parseInt64Value(ptr, len, &i) {
                    cacheReadTokens = val
                    hasCacheRead = true
                } else {
                    skipJSONValue(ptr, len, &i)
                }
            } else if bytesEqual(keyPtr, keyLen, keyCreatedAt) {
                if ptr[i] == 0x22 {
                    i += 1
                    let vStart = i
                    while i < len && ptr[i] != 0x22 {
                        if ptr[i] == 0x5C { i += 2 } else { i += 1 }
                    }
                    let vEnd = i
                    if i < len { i += 1 }
                    if let ts = parseISO8601EpochSeconds(ptr.advanced(by: vStart), vEnd - vStart) {
                        createdAt = ts
                    }
                } else if let numericTs = parseInt64Value(ptr, len, &i) {
                    createdAt = numericTs > 10_000_000_000 ? numericTs / 1000 : numericTs
                } else {
                    skipJSONValue(ptr, len, &i)
                }
            } else if bytesEqual(keyPtr, keyLen, keyModel) {
                if ptr[i] == 0x22 {
                    i += 1
                    modelStart = i
                    modelHasEscape = false
                    while i < len {
                        let b = ptr[i]
                        if b == 0x5C {
                            modelHasEscape = true
                            i += 2
                            continue
                        }
                        if b == 0x22 { break }
                        i += 1
                    }
                    modelEnd = i
                    hasModel = modelEnd > modelStart
                    if i < len { i += 1 }
                } else {
                    skipJSONValue(ptr, len, &i)
                }
            } else if bytesEqual(keyPtr, keyLen, keyUsage), ptr[i] == 0x7B {
                // Support nested "usage": {"input_tokens": ..., "cache_read_tokens": ..., "output_tokens": ...}
                parseUsageSubObject(
                    ptr: ptr,
                    len: len,
                    i: &i,
                    inputTokens: &inputTokens,
                    cacheReadTokens: &cacheReadTokens,
                    outputTokens: &outputTokens,
                    hasInput: &hasInput,
                    hasCacheRead: &hasCacheRead,
                    hasOutput: &hasOutput
                )
            } else {
                skipJSONValue(ptr, len, &i)
            }
        }

        guard hasInput || hasOutput else { return nil }
        _ = hasCacheRead

        let modelName: String
        if hasModel {
            let slice = UnsafeBufferPointer(start: ptr.advanced(by: modelStart), count: modelEnd - modelStart)
            if modelHasEscape {
                modelName = decodeEscapedJSONString(slice)
            } else {
                modelName = String(decoding: slice, as: UTF8.self)
            }
        } else {
            modelName = "unknown"
        }

        return ParsedUsageLine(
            timestamp: createdAt ?? fallbackTimestamp,
            model: modelName.isEmpty ? "unknown" : modelName,
            inputTokens: max(Int64(0), inputTokens),
            cacheReadTokens: max(Int64(0), cacheReadTokens),
            outputTokens: max(Int64(0), outputTokens)
        )
    }

    private static func parseUsageSubObject(
        ptr: UnsafePointer<UInt8>,
        len: Int,
        i: inout Int,
        inputTokens: inout Int64,
        cacheReadTokens: inout Int64,
        outputTokens: inout Int64,
        hasInput: inout Bool,
        hasCacheRead: inout Bool,
        hasOutput: inout Bool
    ) {
        guard i < len, ptr[i] == 0x7B else { return }
        i += 1
        while i < len {
            skipWS(ptr, len, &i)
            if i >= len { break }
            if ptr[i] == 0x7D {
                i += 1
                break
            }
            if ptr[i] == 0x2C {
                i += 1
                continue
            }
            guard ptr[i] == 0x22 else {
                skipJSONValue(ptr, len, &i)
                continue
            }
            i += 1
            let kStart = i
            while i < len {
                let b = ptr[i]
                if b == 0x5C { i += 2; continue }
                if b == 0x22 { break }
                i += 1
            }
            let kEnd = i
            if i < len { i += 1 }
            skipWS(ptr, len, &i)
            guard i < len, ptr[i] == 0x3A else { break }
            i += 1
            skipWS(ptr, len, &i)
            guard i < len else { break }

            let kLen = kEnd - kStart
            let kPtr = ptr.advanced(by: kStart)
            if !hasInput && bytesEqual(kPtr, kLen, keyInputTokens) {
                if let val = parseInt64Value(ptr, len, &i) {
                    inputTokens = val
                    hasInput = true
                } else {
                    skipJSONValue(ptr, len, &i)
                }
            } else if !hasOutput && bytesEqual(kPtr, kLen, keyOutputTokens) {
                if let val = parseInt64Value(ptr, len, &i) {
                    outputTokens = val
                    hasOutput = true
                } else {
                    skipJSONValue(ptr, len, &i)
                }
            } else if !hasCacheRead && bytesEqual(kPtr, kLen, keyCacheReadTokens) {
                if let val = parseInt64Value(ptr, len, &i) {
                    cacheReadTokens = val
                    hasCacheRead = true
                } else {
                    skipJSONValue(ptr, len, &i)
                }
            } else {
                skipJSONValue(ptr, len, &i)
            }
        }
    }

    @inline(__always)
    private static func skipWS(_ ptr: UnsafePointer<UInt8>, _ len: Int, _ i: inout Int) {
        while i < len {
            let b = ptr[i]
            if b == 0x20 || b == 0x09 || b == 0x0D || b == 0x0A {
                i += 1
            } else {
                break
            }
        }
    }

    @inline(__always)
    private static func bytesEqual(_ ptr: UnsafePointer<UInt8>, _ len: Int, _ target: [UInt8]) -> Bool {
        guard len == target.count else { return false }
        return target.withUnsafeBufferPointer { tBuf in
            memcmp(ptr, tBuf.baseAddress, len) == 0
        }
    }

    @inline(__always)
    private static func parseInt64Value(_ ptr: UnsafePointer<UInt8>, _ len: Int, _ i: inout Int) -> Int64? {
        guard i < len else { return nil }
        let saved = i
        var negative = false
        if ptr[i] == 0x2D { // '-'
            negative = true
            i += 1
        }
        guard i < len else {
            i = saved
            return nil
        }
        let first = ptr[i]
        guard first >= 0x30 && first <= 0x39 else {
            i = saved
            return nil
        }
        var value: Int64 = 0
        while i < len {
            let b = ptr[i]
            if b >= 0x30 && b <= 0x39 {
                value = value &* 10 &+ Int64(b - 0x30)
                i += 1
            } else {
                break
            }
        }
        // Skip optional fractional part if any (e.g. 123.0)
        if i < len && ptr[i] == 0x2E {
            i += 1
            while i < len && ptr[i] >= 0x30 && ptr[i] <= 0x39 {
                i += 1
            }
        }
        return negative ? -value : value
    }

    /// Skips any JSON value (string, object, array, number, bool, null) with zero heap allocations.
    private static func skipJSONValue(_ ptr: UnsafePointer<UInt8>, _ len: Int, _ i: inout Int) {
        guard i < len else { return }
        let first = ptr[i]
        if first == 0x22 { // '"'
            i += 1
            while i < len {
                let b = ptr[i]
                if b == 0x5C {
                    i += 2
                    continue
                }
                if b == 0x22 {
                    i += 1
                    return
                }
                i += 1
            }
        } else if first == 0x7B || first == 0x5B { // '{' or '['
            var depth = 0
            var inString = false
            while i < len {
                let b = ptr[i]
                if inString {
                    if b == 0x5C {
                        i += 2
                        continue
                    }
                    if b == 0x22 { inString = false }
                } else {
                    if b == 0x22 {
                        inString = true
                    } else if b == 0x7B || b == 0x5B {
                        depth += 1
                    } else if b == 0x7D || b == 0x5D {
                        depth -= 1
                        if depth == 0 {
                            i += 1
                            return
                        }
                    }
                }
                i += 1
            }
        } else {
            while i < len {
                let b = ptr[i]
                if b == 0x2C || b == 0x7D || b == 0x5D || b == 0x20 || b == 0x09 || b == 0x0D || b == 0x0A {
                    return
                }
                i += 1
            }
        }
    }

    /// Fast zero-allocation ISO8601 UTC/offset timestamp parser.
    /// Supports `YYYY-MM-DDTHH:MM:SSZ`, fractional seconds, and `±HH:MM` offsets.
    public static func parseISO8601EpochSeconds(_ ptr: UnsafePointer<UInt8>, _ len: Int) -> Int64? {
        // Minimum: "YYYY-MM-DDTHH:MM:SS" (19 bytes)
        guard len >= 19 else { return nil }
        guard ptr[4] == 0x2D, ptr[7] == 0x2D,
              (ptr[10] == 0x54 || ptr[10] == 0x74 || ptr[10] == 0x20),
              ptr[13] == 0x3A, ptr[16] == 0x3A else {
            return nil
        }

        guard let year = parseFixedDigits(ptr, 0, 4),
              let month = parseFixedDigits(ptr, 5, 2),
              let day = parseFixedDigits(ptr, 8, 2),
              let hour = parseFixedDigits(ptr, 11, 2),
              let minute = parseFixedDigits(ptr, 14, 2),
              let second = parseFixedDigits(ptr, 17, 2) else {
            return nil
        }

        guard month >= 1 && month <= 12 && day >= 1 && day <= 31 else { return nil }

        var idx = 19
        // Skip optional fractional seconds `.123456`
        if idx < len && ptr[idx] == 0x2E {
            idx += 1
            while idx < len && ptr[idx] >= 0x30 && ptr[idx] <= 0x39 {
                idx += 1
            }
        }

        var tzOffset: Int64 = 0
        if idx < len {
            let tzChar = ptr[idx]
            if tzChar == 0x5A || tzChar == 0x7A { // 'Z' or 'z'
                tzOffset = 0
            } else if tzChar == 0x2B || tzChar == 0x2D { // '+' or '-'
                let sign: Int64 = tzChar == 0x2B ? 1 : -1
                idx += 1
                if idx + 2 <= len, let tzH = parseFixedDigits(ptr, idx, 2) {
                    idx += 2
                    if idx < len && ptr[idx] == 0x3A { idx += 1 }
                    let tzM: Int64
                    if idx + 2 <= len, let m = parseFixedDigits(ptr, idx, 2) {
                        tzM = m
                    } else {
                        tzM = 0
                    }
                    tzOffset = sign * (tzH * 3600 + tzM * 60)
                }
            }
        }

        // Howard Hinnant's exact civil-to-days algorithm (days since 1970-01-01)
        var y = year
        if month <= 2 { y -= 1 }
        let era = (y >= 0 ? y : y - 399) / 400
        let yoe = y - era * 400
        let doy = (153 * (month + (month > 2 ? -3 : 9)) + 2) / 5 + day - 1
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
        let days = era * 146097 + doe - 719468

        return days * 86400 + hour * 3600 + minute * 60 + second - tzOffset
    }

    @inline(__always)
    private static func parseFixedDigits(_ ptr: UnsafePointer<UInt8>, _ offset: Int, _ count: Int) -> Int64? {
        var result: Int64 = 0
        for j in 0..<count {
            let b = ptr[offset + j]
            guard b >= 0x30 && b <= 0x39 else { return nil }
            result = result * 10 + Int64(b - 0x30)
        }
        return result
    }

    private static func decodeEscapedJSONString(_ buf: UnsafeBufferPointer<UInt8>) -> String {
        var out: [UInt8] = []
        out.reserveCapacity(buf.count)
        var i = 0
        while i < buf.count {
            if buf[i] == 0x5C && i + 1 < buf.count {
                i += 1
                switch buf[i] {
                case 0x22: out.append(0x22)
                case 0x5C: out.append(0x5C)
                case 0x2F: out.append(0x2F)
                case 0x6E: out.append(0x0A)
                case 0x72: out.append(0x0D)
                case 0x74: out.append(0x09)
                default: out.append(buf[i])
                }
            } else {
                out.append(buf[i])
            }
            i += 1
        }
        return String(decoding: out, as: UTF8.self)
    }
}
