import Charts
import SwiftUI
import AgyTokenMonitorCore

struct TrendChartView: View {
    let snapshot: UsageSnapshot
    let metricMode: MetricMode
    let unitMode: UnitMode
    let language: ResolvedLanguage
    @Binding var chartMode: ChartMode
    @Binding var hoveredIndex: Int?

    @Environment(\.colorScheme) private var colorScheme

    private let cacheColor = Color(red: 0.16, green: 0.74, blue: 0.58)
    private let inputColor = Color(red: 0.22, green: 0.54, blue: 0.98)
    private let outputColor = Color(red: 0.96, green: 0.56, blue: 0.20)
    private let totalLineStart = Color(red: 0.20, green: 0.76, blue: 0.96)
    private let totalLineEnd = Color(red: 0.36, green: 0.44, blue: 0.98)

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            headerRow

            if chartMode == .breakdown {
                breakdownLegend
            }

            if snapshot.trend.isEmpty {
                emptyChartPlaceholder
            } else {
                chartContent
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(
            RoundedRectangle(cornerRadius: 11, style: .continuous)
                .fill(.ultraThinMaterial)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 11, style: .continuous)
                .strokeBorder(Color.primary.opacity(colorScheme == .dark ? 0.11 : 0.08), lineWidth: 0.75)
        )
        .onChange(of: snapshot.range) { _, _ in
            hoveredIndex = nil
        }
    }

    // MARK: - Header & Legend

    private var headerRow: some View {
        HStack(alignment: .center, spacing: 6) {
            Text(chartTitle)
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(.primary)
                .lineLimit(1)

            Spacer(minLength: 4)

            HStack(spacing: 2) {
                ForEach(ChartMode.allCases) { mode in
                    let isSelected = chartMode == mode
                    Button {
                        chartMode = mode
                    } label: {
                        Text(mode.uiLabel(in: language))
                            .font(.system(size: 10.5, weight: isSelected ? .semibold : .medium))
                            .foregroundStyle(isSelected ? Color.white : Color.secondary)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3)
                            .background {
                                if isSelected {
                                    RoundedRectangle(cornerRadius: 5.5, style: .continuous)
                                        .fill(Color.accentColor)
                                }
                            }
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(2)
            .background(
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .fill(Color.primary.opacity(colorScheme == .dark ? 0.08 : 0.06))
            )
        }
    }

    private var chartTitle: String {
        L10n.chartTitle(range: snapshot.range, todayEndHourLabel: snapshot.todayEndHourLabel, in: language)
    }

    private var breakdownLegend: some View {
        HStack(spacing: 12) {
            legendItem(color: cacheColor, label: L10n.cacheRead(language))
            legendItem(color: inputColor, label: L10n.newInput(language))
            legendItem(color: outputColor, label: L10n.outputShort(language))
            Spacer()
        }
    }

    private func legendItem(color: Color, label: String) -> some View {
        HStack(spacing: 4) {
            Circle()
                .fill(color)
                .frame(width: 6, height: 6)
            Text(label)
                .font(.system(size: 10, weight: .medium))
                .foregroundStyle(.secondary)
        }
    }

    private var emptyChartPlaceholder: some View {
        Text(L10n.emptyTrendData(language))
            .font(.system(size: 11.5))
            .foregroundStyle(.secondary)
            .frame(maxWidth: .infinity)
            .frame(height: 145)
    }

    // MARK: - Chart Rendering

    private var xDomain: ClosedRange<Double> {
        if snapshot.trend.count <= 1 {
            return -0.5...0.5
        }
        return 0...Double(snapshot.trend.count - 1)
    }

    private var xAxisTickIndices: [Int] {
        let count = snapshot.trend.count
        guard count > 0 else { return [] }
        if count <= 7 {
            return Array(0..<count)
        }
        let maxTicks = 5
        let step = max(1, Int(ceil(Double(count - 1) / Double(maxTicks))))
        var indices = Array(stride(from: 0, to: count - 1, by: step))
        if let last = indices.last, (count - 1) - last < max(1, step / 2) {
            indices[indices.count - 1] = count - 1
        } else {
            indices.append(count - 1)
        }
        return indices
    }

    private var chartContent: some View {
        let points = snapshot.trend
        let isSinglePoint = points.count == 1

        return Chart {
            if chartMode == .total {
                if isSinglePoint, let single = points.first {
                    let yVal = Double(single.value(for: metricMode))
                    PointMark(
                        x: .value("Index", 0.0),
                        y: .value("Usage", yVal)
                    )
                    .foregroundStyle(totalLineStart)
                    .symbolSize(64)
                } else {
                    ForEach(Array(points.enumerated()), id: \.element.id) { idx, point in
                        let xVal = Double(idx)
                        let yVal = Double(point.value(for: metricMode))
                        AreaMark(
                            x: .value("Index", xVal),
                            y: .value("Usage", yVal)
                        )
                        .interpolationMethod(.catmullRom)
                        .foregroundStyle(
                            LinearGradient(
                                colors: [
                                    totalLineStart.opacity(colorScheme == .dark ? 0.34 : 0.24),
                                    totalLineEnd.opacity(0.02)
                                ],
                                startPoint: .top,
                                endPoint: .bottom
                            )
                        )

                        LineMark(
                            x: .value("Index", xVal),
                            y: .value("Usage", yVal)
                        )
                        .interpolationMethod(.catmullRom)
                        .lineStyle(StrokeStyle(lineWidth: 2.2, lineCap: .round, lineJoin: .round))
                        .foregroundStyle(
                            LinearGradient(
                                colors: [totalLineStart, totalLineEnd],
                                startPoint: .leading,
                                endPoint: .trailing
                            )
                        )
                    }
                }
            } else {
                ForEach(Array(points.enumerated()), id: \.element.id) { idx, point in
                    let xVal = Double(idx)
                    if isSinglePoint {
                        PointMark(x: .value("Index", xVal), y: .value("Usage", Double(point.cacheReadTokens)))
                            .foregroundStyle(cacheColor)
                            .symbolSize(52)
                        PointMark(x: .value("Index", xVal), y: .value("Usage", Double(point.inputTokens)))
                            .foregroundStyle(inputColor)
                            .symbolSize(52)
                        PointMark(x: .value("Index", xVal), y: .value("Usage", Double(point.outputTokens)))
                            .foregroundStyle(outputColor)
                            .symbolSize(52)
                    } else {
                        LineMark(
                            x: .value("Index", xVal),
                            y: .value("Usage", Double(point.cacheReadTokens)),
                            series: .value("Series", L10n.cacheRead(language))
                        )
                        .interpolationMethod(.catmullRom)
                        .lineStyle(StrokeStyle(lineWidth: 1.9, lineCap: .round))
                        .foregroundStyle(cacheColor)

                        LineMark(
                            x: .value("Index", xVal),
                            y: .value("Usage", Double(point.inputTokens)),
                            series: .value("Series", L10n.newInput(language))
                        )
                        .interpolationMethod(.catmullRom)
                        .lineStyle(StrokeStyle(lineWidth: 1.9, lineCap: .round))
                        .foregroundStyle(inputColor)

                        LineMark(
                            x: .value("Index", xVal),
                            y: .value("Usage", Double(point.outputTokens)),
                            series: .value("Series", L10n.outputShort(language))
                        )
                        .interpolationMethod(.catmullRom)
                        .lineStyle(StrokeStyle(lineWidth: 1.9, lineCap: .round))
                        .foregroundStyle(outputColor)
                    }
                }
            }

            if let idx = hoveredIndex, points.indices.contains(idx) {
                let xVal = Double(idx)
                let point = points[idx]
                RuleMark(x: .value("Selected", xVal))
                    .lineStyle(StrokeStyle(lineWidth: 1, dash: [3, 3]))
                    .foregroundStyle(Color.primary.opacity(0.35))

                if chartMode == .total {
                    PointMark(
                        x: .value("Selected", xVal),
                        y: .value("Usage", Double(point.value(for: metricMode)))
                    )
                    .foregroundStyle(Color.white)
                    .symbolSize(64)

                    PointMark(
                        x: .value("Selected", xVal),
                        y: .value("Usage", Double(point.value(for: metricMode)))
                    )
                    .foregroundStyle(totalLineStart)
                    .symbolSize(34)
                } else {
                    PointMark(x: .value("Selected", xVal), y: .value("Usage", Double(point.cacheReadTokens)))
                        .foregroundStyle(cacheColor)
                        .symbolSize(40)
                    PointMark(x: .value("Selected", xVal), y: .value("Usage", Double(point.inputTokens)))
                        .foregroundStyle(inputColor)
                        .symbolSize(40)
                    PointMark(x: .value("Selected", xVal), y: .value("Usage", Double(point.outputTokens)))
                        .foregroundStyle(outputColor)
                        .symbolSize(40)
                }
            }
        }
        .chartXScale(domain: xDomain)
        .chartLegend(.hidden)
        .chartXAxis {
            AxisMarks(values: xAxisTickIndices.map(Double.init)) { value in
                if let rawIdx = value.as(Double.self) {
                    let idx = Int(rawIdx.rounded())
                    if points.indices.contains(idx) {
                        AxisValueLabel {
                            Text(points[idx].label)
                                .font(.system(size: 9.5, weight: .regular))
                                .monospacedDigit()
                                .foregroundStyle(.secondary)
                        }
                    }
                }
            }
        }
        .chartYAxis {
            AxisMarks(position: .leading, values: .automatic(desiredCount: 4)) { value in
                AxisGridLine(stroke: StrokeStyle(lineWidth: 0.5, dash: [2, 3]))
                    .foregroundStyle(Color.primary.opacity(0.1))
                if let raw = value.as(Double.self) {
                    AxisValueLabel {
                        Text(TokenFormatter.format(Int64(max(0, raw.rounded())), unit: unitMode, compact: true, language: language))
                            .font(.system(size: 9, weight: .regular))
                            .monospacedDigit()
                            .foregroundStyle(.secondary)
                    }
                }
            }
        }
        .chartOverlay { proxy in
            GeometryReader { geo in
                ZStack(alignment: .topLeading) {
                    Rectangle()
                        .fill(.clear)
                        .contentShape(Rectangle())
                        .onContinuousHover { phase in
                            switch phase {
                            case .active(let location):
                                updateHover(at: location, proxy: proxy, geo: geo)
                            case .ended:
                                hoveredIndex = nil
                            }
                        }

                    if let idx = hoveredIndex,
                       points.indices.contains(idx),
                       let plotAnchor = proxy.plotFrame {
                        let plotFrame = geo[plotAnchor]
                        let pointX = (proxy.position(forX: Double(idx)) ?? 0) + plotFrame.origin.x
                        tooltipCard(for: points[idx])
                            .fixedSize()
                            .position(
                                x: clampedTooltipX(targetX: pointX, containerWidth: geo.size.width),
                                y: 42
                            )
                            .allowsHitTesting(false)
                    }
                }
            }
        }
        .frame(height: 150)
    }

    private func updateHover(at location: CGPoint, proxy: ChartProxy, geo: GeometryProxy) {
        guard !snapshot.trend.isEmpty, let plotAnchor = proxy.plotFrame else {
            hoveredIndex = nil
            return
        }
        let plotFrame = geo[plotAnchor]
        let xInPlot = location.x - plotFrame.origin.x
        guard xInPlot >= -8 && xInPlot <= plotFrame.width + 8 else {
            hoveredIndex = nil
            return
        }
        if snapshot.trend.count == 1 {
            hoveredIndex = 0
            return
        }
        if let rawIndex: Double = proxy.value(atX: xInPlot) {
            let clamped = min(max(0, Int(rawIndex.rounded())), snapshot.trend.count - 1)
            hoveredIndex = clamped
        }
    }

    private func clampedTooltipX(targetX: CGFloat, containerWidth: CGFloat) -> CGFloat {
        let halfTooltipWidth: CGFloat = 90
        let minX = halfTooltipWidth + 4
        let maxX = max(minX, containerWidth - halfTooltipWidth - 4)
        // Prefer placing tooltip slightly away from pointer edge when near sides
        return min(max(targetX, minX), maxX)
    }

    private func tooltipCard(for point: TrendPoint) -> some View {
        VStack(alignment: .leading, spacing: 3.5) {
            HStack(spacing: 6) {
                Text(point.label)
                    .font(.system(size: 10.5, weight: .semibold))
                    .monospacedDigit()
                Spacer(minLength: 8)
                Text(L10n.callsCount(point.calls, in: language))
                    .font(.system(size: 9.5))
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
            }

            Divider().opacity(0.4)

            tooltipRow(
                dotColor: totalLineStart,
                title: L10n.tooltipPrimaryLabel(metricMode: metricMode, in: language),
                value: TokenFormatter.format(point.value(for: metricMode), unit: unitMode, compact: true, language: language),
                bold: true
            )
            tooltipRow(
                dotColor: cacheColor,
                title: L10n.cacheRead(language),
                value: TokenFormatter.format(point.cacheReadTokens, unit: unitMode, compact: true, language: language)
            )
            tooltipRow(
                dotColor: inputColor,
                title: L10n.newInput(language),
                value: TokenFormatter.format(point.inputTokens, unit: unitMode, compact: true, language: language)
            )
            tooltipRow(
                dotColor: outputColor,
                title: L10n.outputShort(language),
                value: TokenFormatter.format(point.outputTokens, unit: unitMode, compact: true, language: language)
            )
        }
        .padding(.horizontal, 9)
        .padding(.vertical, 7)
        .frame(width: 176)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .strokeBorder(Color.primary.opacity(0.14), lineWidth: 0.75)
        )
        .shadow(color: Color.black.opacity(colorScheme == .dark ? 0.35 : 0.14), radius: 8, y: 3)
    }

    private func tooltipRow(dotColor: Color, title: String, value: String, bold: Bool = false) -> some View {
        HStack(spacing: 5) {
            Circle()
                .fill(dotColor)
                .frame(width: 5.5, height: 5.5)
            Text(title)
                .font(.system(size: 10, weight: bold ? .semibold : .regular))
                .foregroundStyle(bold ? .primary : .secondary)
            Spacer(minLength: 4)
            Text(value)
                .font(.system(size: 10, weight: bold ? .semibold : .medium))
                .monospacedDigit()
                .foregroundStyle(.primary)
        }
    }
}
