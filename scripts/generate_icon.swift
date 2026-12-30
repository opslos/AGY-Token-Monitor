#!/usr/bin/env swift
import AppKit
import CoreGraphics
import Foundation

// Renders a modern macOS squircle icon with deep indigo-to-cyan gradient,
// a rising glowing chart curve, and a 4-point sparkle glyph.
func renderIcon(pixelSize: Int) -> Data? {
    let size = CGFloat(pixelSize)
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: pixelSize,
        pixelsHigh: pixelSize,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    ) else {
        return nil
    }

    rep.size = NSSize(width: size, height: size)

    guard let graphicsContext = NSGraphicsContext(bitmapImageRep: rep) else {
        return nil
    }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = graphicsContext
    defer { NSGraphicsContext.restoreGraphicsState() }

    let ctx = graphicsContext.cgContext
    ctx.setAllowsAntialiasing(true)
    ctx.setShouldAntialias(true)
    ctx.interpolationQuality = .high

    let colorSpace = CGColorSpaceCreateDeviceRGB()

    // macOS icon grid inset (~9.8% margin around 1024px canvas)
    let inset = size * 0.098
    let tileRect = CGRect(
        x: inset,
        y: inset,
        width: size - inset * 2.0,
        height: size - inset * 2.0
    )
    let cornerRadius = tileRect.width * 0.225

    // Approximate continuous squircle using NSBezierPath rounded rect
    let squirclePath = CGPath(
        roundedRect: tileRect,
        cornerWidth: cornerRadius,
        cornerHeight: cornerRadius,
        transform: nil
    )

    // 1. Subtle drop shadow underneath tile
    ctx.saveGState()
    ctx.setShadow(
        offset: CGSize(width: 0, height: -size * 0.018),
        blur: size * 0.042,
        color: CGColor(colorSpace: colorSpace, components: [0.02, 0.04, 0.14, 0.42])
    )
    ctx.addPath(squirclePath)
    ctx.setFillColor(CGColor(colorSpace: colorSpace, components: [0.08, 0.09, 0.26, 1.0])!)
    ctx.fillPath()
    ctx.restoreGState()

    // Clip all interior artwork to squircle
    ctx.saveGState()
    ctx.addPath(squirclePath)
    ctx.clip()

    // 2. Deep indigo -> royal blue -> rich teal/cyan diagonal gradient
    let bgColors: [CGColor] = [
        CGColor(colorSpace: colorSpace, components: [0.067, 0.063, 0.220, 1.0])!, // #111038
        CGColor(colorSpace: colorSpace, components: [0.118, 0.165, 0.471, 1.0])!, // #1E2A78
        CGColor(colorSpace: colorSpace, components: [0.047, 0.431, 0.620, 1.0])!, // #0C6E9E
        CGColor(colorSpace: colorSpace, components: [0.024, 0.714, 0.831, 1.0])!, // #06B6D4
    ]
    let bgLocations: [CGFloat] = [0.0, 0.38, 0.76, 1.0]
    if let bgGradient = CGGradient(colorsSpace: colorSpace, colors: bgColors as CFArray, locations: bgLocations) {
        ctx.drawLinearGradient(
            bgGradient,
            start: CGPoint(x: tileRect.minX, y: tileRect.maxY),
            end: CGPoint(x: tileRect.maxX, y: tileRect.minY),
            options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
        )
    }

    // 3. Soft radial cyan-indigo luminance glow behind glyphs
    let glowColors: [CGColor] = [
        CGColor(colorSpace: colorSpace, components: [0.40, 0.92, 1.00, 0.34])!,
        CGColor(colorSpace: colorSpace, components: [0.22, 0.60, 0.98, 0.10])!,
        CGColor(colorSpace: colorSpace, components: [0.10, 0.20, 0.60, 0.00])!,
    ]
    let glowLocations: [CGFloat] = [0.0, 0.45, 1.0]
    if let glowGradient = CGGradient(colorsSpace: colorSpace, colors: glowColors as CFArray, locations: glowLocations) {
        let glowCenter = CGPoint(x: tileRect.minX + tileRect.width * 0.62, y: tileRect.minY + tileRect.height * 0.56)
        ctx.drawRadialGradient(
            glowGradient,
            startCenter: glowCenter,
            startRadius: 0,
            endCenter: glowCenter,
            endRadius: tileRect.width * 0.62,
            options: []
        )
    }

    // Subtle faint grid baseline lines for chart depth
    if pixelSize >= 64 {
        ctx.saveGState()
        ctx.setStrokeColor(CGColor(colorSpace: colorSpace, components: [1.0, 1.0, 1.0, 0.09])!)
        ctx.setLineWidth(max(1.0, size * 0.0028))
        for factor in [0.26, 0.44, 0.62] as [CGFloat] {
            let y = tileRect.minY + tileRect.height * factor
            ctx.move(to: CGPoint(x: tileRect.minX + tileRect.width * 0.12, y: y))
            ctx.addLine(to: CGPoint(x: tileRect.maxX - tileRect.width * 0.12, y: y))
        }
        ctx.strokePath()
        ctx.restoreGState()
    }

    // 4. Rising smooth chart curve + translucent area fill
    let p0 = CGPoint(x: tileRect.minX + tileRect.width * 0.14, y: tileRect.minY + tileRect.height * 0.24)
    let p1 = CGPoint(x: tileRect.minX + tileRect.width * 0.36, y: tileRect.minY + tileRect.height * 0.38)
    let p2 = CGPoint(x: tileRect.minX + tileRect.width * 0.56, y: tileRect.minY + tileRect.height * 0.31)
    let p3 = CGPoint(x: tileRect.minX + tileRect.width * 0.84, y: tileRect.minY + tileRect.height * 0.68)

    let curvePath = CGMutablePath()
    curvePath.move(to: p0)
    curvePath.addCurve(
        to: p1,
        control1: CGPoint(x: tileRect.minX + tileRect.width * 0.23, y: tileRect.minY + tileRect.height * 0.24),
        control2: CGPoint(x: tileRect.minX + tileRect.width * 0.28, y: tileRect.minY + tileRect.height * 0.38)
    )
    curvePath.addCurve(
        to: p2,
        control1: CGPoint(x: tileRect.minX + tileRect.width * 0.44, y: tileRect.minY + tileRect.height * 0.38),
        control2: CGPoint(x: tileRect.minX + tileRect.width * 0.48, y: tileRect.minY + tileRect.height * 0.31)
    )
    curvePath.addCurve(
        to: p3,
        control1: CGPoint(x: tileRect.minX + tileRect.width * 0.67, y: tileRect.minY + tileRect.height * 0.31),
        control2: CGPoint(x: tileRect.minX + tileRect.width * 0.74, y: tileRect.minY + tileRect.height * 0.58)
    )

    // Area under chart curve
    let areaPath = curvePath.mutableCopy()!
    let baseY = tileRect.minY + tileRect.height * 0.14
    areaPath.addLine(to: CGPoint(x: p3.x, y: baseY))
    areaPath.addLine(to: CGPoint(x: p0.x, y: baseY))
    areaPath.closeSubpath()

    ctx.saveGState()
    ctx.addPath(areaPath)
    ctx.clip()
    let areaColors: [CGColor] = [
        CGColor(colorSpace: colorSpace, components: [0.30, 0.95, 0.98, 0.36])!,
        CGColor(colorSpace: colorSpace, components: [0.18, 0.80, 0.95, 0.12])!,
        CGColor(colorSpace: colorSpace, components: [0.06, 0.40, 0.70, 0.00])!,
    ]
    if let areaGradient = CGGradient(colorsSpace: colorSpace, colors: areaColors as CFArray, locations: [0.0, 0.55, 1.0]) {
        ctx.drawLinearGradient(
            areaGradient,
            start: CGPoint(x: tileRect.midX, y: p3.y),
            end: CGPoint(x: tileRect.midX, y: baseY),
            options: []
        )
    }
    ctx.restoreGState()

    // Glowing chart stroke
    let strokeWidth = max(1.6, tileRect.width * 0.056)
    ctx.saveGState()
    ctx.setShadow(
        offset: .zero,
        blur: tileRect.width * 0.055,
        color: CGColor(colorSpace: colorSpace, components: [0.32, 0.95, 1.0, 0.75])
    )
    ctx.addPath(curvePath)
    ctx.setLineCap(.round)
    ctx.setLineJoin(.round)
    ctx.setLineWidth(strokeWidth)
    ctx.replacePathWithStrokedPath()
    ctx.clip()

    let lineColors: [CGColor] = [
        CGColor(colorSpace: colorSpace, components: [0.49, 0.86, 1.00, 1.0])!,
        CGColor(colorSpace: colorSpace, components: [0.40, 0.98, 0.88, 1.0])!,
        CGColor(colorSpace: colorSpace, components: [1.00, 1.00, 1.00, 1.0])!,
    ]
    if let lineGradient = CGGradient(colorsSpace: colorSpace, colors: lineColors as CFArray, locations: [0.0, 0.55, 1.0]) {
        ctx.drawLinearGradient(
            lineGradient,
            start: p0,
            end: p3,
            options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
        )
    }
    ctx.restoreGState()

    // Peak point dot on chart
    let dotRadius = max(1.4, tileRect.width * 0.044)
    ctx.saveGState()
    ctx.setShadow(
        offset: .zero,
        blur: tileRect.width * 0.05,
        color: CGColor(colorSpace: colorSpace, components: [0.65, 0.98, 1.0, 0.95])
    )
    ctx.setFillColor(CGColor(colorSpace: colorSpace, components: [1.0, 1.0, 1.0, 1.0])!)
    ctx.fillEllipse(in: CGRect(x: p3.x - dotRadius, y: p3.y - dotRadius, width: dotRadius * 2, height: dotRadius * 2))
    ctx.restoreGState()

    // 5. Crisp 4-point glowing sparkle star (AI / Token motif)
    func makeSparklePath(center: CGPoint, radius: CGFloat, innerRatio: CGFloat = 0.24) -> CGPath {
        let path = CGMutablePath()
        let inner = radius * innerRatio
        let top = CGPoint(x: center.x, y: center.y + radius)
        let right = CGPoint(x: center.x + radius, y: center.y)
        let bottom = CGPoint(x: center.x, y: center.y - radius)
        let left = CGPoint(x: center.x - radius, y: center.y)

        path.move(to: top)
        path.addQuadCurve(to: right, control: CGPoint(x: center.x + inner * 0.55, y: center.y + inner * 0.55))
        path.addQuadCurve(to: bottom, control: CGPoint(x: center.x + inner * 0.55, y: center.y - inner * 0.55))
        path.addQuadCurve(to: left, control: CGPoint(x: center.x - inner * 0.55, y: center.y - inner * 0.55))
        path.addQuadCurve(to: top, control: CGPoint(x: center.x - inner * 0.55, y: center.y + inner * 0.55))
        path.closeSubpath()
        return path
    }

    let mainSparkleCenter = CGPoint(x: tileRect.minX + tileRect.width * 0.34, y: tileRect.minY + tileRect.height * 0.69)
    let mainSparkleRadius = tileRect.width * 0.165
    ctx.saveGState()
    ctx.setShadow(
        offset: .zero,
        blur: tileRect.width * 0.065,
        color: CGColor(colorSpace: colorSpace, components: [0.55, 0.96, 1.0, 0.95])
    )
    ctx.addPath(makeSparklePath(center: mainSparkleCenter, radius: mainSparkleRadius))
    ctx.setFillColor(CGColor(colorSpace: colorSpace, components: [0.97, 0.99, 1.0, 1.0])!)
    ctx.fillPath()
    ctx.restoreGState()

    // Secondary smaller sparkle
    let subSparkleCenter = CGPoint(x: tileRect.minX + tileRect.width * 0.55, y: tileRect.minY + tileRect.height * 0.78)
    let subSparkleRadius = tileRect.width * 0.072
    ctx.saveGState()
    ctx.setShadow(
        offset: .zero,
        blur: tileRect.width * 0.035,
        color: CGColor(colorSpace: colorSpace, components: [0.45, 0.95, 1.0, 0.85])
    )
    ctx.addPath(makeSparklePath(center: subSparkleCenter, radius: subSparkleRadius))
    ctx.setFillColor(CGColor(colorSpace: colorSpace, components: [0.76, 0.97, 1.0, 0.96])!)
    ctx.fillPath()
    ctx.restoreGState()

    // 6. Specular glass inner rim border
    ctx.saveGState()
    let rimInset = max(0.5, size * 0.004)
    let rimRect = tileRect.insetBy(dx: rimInset, dy: rimInset)
    let rimPath = CGPath(
        roundedRect: rimRect,
        cornerWidth: max(1.0, cornerRadius - rimInset),
        cornerHeight: max(1.0, cornerRadius - rimInset),
        transform: nil
    )
    ctx.addPath(rimPath)
    ctx.setLineWidth(max(1.0, size * 0.0075))
    ctx.setStrokeColor(CGColor(colorSpace: colorSpace, components: [1.0, 1.0, 1.0, 0.22])!)
    ctx.strokePath()
    ctx.restoreGState()

    ctx.restoreGState() // End squircle clip

    return rep.representation(using: .png, properties: [:])
}

// Resolve output path
let scriptURL = URL(fileURLWithPath: CommandLine.arguments[0]).standardizedFileURL
let projectRoot = scriptURL.deletingLastPathComponent().deletingLastPathComponent()
let outputURL: URL
if CommandLine.arguments.count > 1 {
    outputURL = URL(fileURLWithPath: CommandLine.arguments[1]).standardizedFileURL
} else {
    outputURL = projectRoot.appendingPathComponent("Resources/AppIcon.icns")
}

let fm = FileManager.default
try fm.createDirectory(at: outputURL.deletingLastPathComponent(), withIntermediateDirectories: true)

let tempDir = URL(fileURLWithPath: "/tmp", isDirectory: true).appendingPathComponent("AgyTokenMonitor-\(UUID().uuidString)")
let iconsetURL = tempDir.appendingPathComponent("AppIcon.iconset")
try fm.createDirectory(at: iconsetURL, withIntermediateDirectories: true)
defer { try? fm.removeItem(at: tempDir) }

let iconSpecs: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]

for (filename, px) in iconSpecs {
    guard let pngData = renderIcon(pixelSize: px) else {
        fputs("Error: failed to render \(filename)\n", stderr)
        exit(1)
    }
    try pngData.write(to: iconsetURL.appendingPathComponent(filename))
}

let process = Process()
process.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
process.arguments = ["-c", "icns", iconsetURL.path, "-o", outputURL.path]

let stderrPipe = Pipe()
process.standardError = stderrPipe
try process.run()
process.waitUntilExit()

if process.terminationStatus != 0 {
    let errData = stderrPipe.fileHandleForReading.readDataToEndOfFile()
    let errStr = String(data: errData, encoding: .utf8) ?? "unknown iconutil error"
    fputs("Error: iconutil failed (\(process.terminationStatus)): \(errStr)\n", stderr)
    exit(process.terminationStatus)
}

let attrs = try fm.attributesOfItem(atPath: outputURL.path)
let fileSize = (attrs[.size] as? NSNumber)?.int64Value ?? 0
print("Generated \(outputURL.path) (\(fileSize) bytes)")
