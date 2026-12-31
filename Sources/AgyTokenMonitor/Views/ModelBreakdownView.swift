import SwiftUI
import AgyTokenMonitorCore

struct ModelBreakdownView: View {
    let models: [ModelStat]
    let range: TimeRange
    let metricMode: MetricMode
    let unitMode: UnitMode
    let language: ResolvedLanguage

    @Environment(\.colorScheme) private var colorScheme

    private let barPalettes: [(Color, Color)] = [
        (Color(red: 0.18, green: 0.66, blue: 0.98), Color(red: 0.34, green: 0.48, blue: 0.98)),
        (Color(red: 0.48, green: 0.42, blue: 0.96), Color(red: 0.66, green: 0.38, blue: 0.92)),
        (Color(red: 0.14, green: 0.76, blue: 0.60), Color(red: 0.10, green: 0.62, blue: 0.74)),
        (Color(red: 0.96, green: 0.58, blue: 0.22), Color(red: 0.94, green: 0.38, blue: 0.34)),
        (Color(red: 0.90, green: 0.36, blue: 0.62), Color(red: 0.74, green: 0.34, blue: 0.88))
    ]

    private var sortedModels: [ModelStat] {
        models
            .filter { $0.value(for: metricMode) > 0 || $0.calls > 0 }
            .sorted { $0.value(for: metricMode) > $1.value(for: metricMode) }
    }

    private var grandTotal: Int64 {
        max(1, sortedModels.reduce(Int64(0)) { $0 + $1.value(for: metricMode) })
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            HStack {
                Text(L10n.modelBreakdownTitle(range: range, in: language))
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(.primary)

                Spacer()

                if !sortedModels.isEmpty {
                    Text(L10n.modelCount(sortedModels.count, in: language))
                        .font(.system(size: 10.5))
                        .foregroundStyle(.secondary)
                }
            }

            if sortedModels.isEmpty {
                Text(L10n.emptyModelCalls(language))
                    .font(.system(size: 11.5))
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .center)
                    .padding(.vertical, 14)
            } else {
                VStack(spacing: 9) {
                    ForEach(Array(sortedModels.enumerated()), id: \.element.id) { index, stat in
                        modelRow(stat: stat, palette: barPalettes[index % barPalettes.count])
                    }
                }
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
    }

    private func modelRow(stat: ModelStat, palette: (Color, Color)) -> some View {
        let val = stat.value(for: metricMode)
        let ratio = min(1.0, max(0.0, Double(val) / Double(grandTotal)))

        return VStack(alignment: .leading, spacing: 4.5) {
            HStack(spacing: 6) {
                Text(stat.localizedDisplayName(in: language))
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                    .truncationMode(.tail)

                Spacer(minLength: 8)

                Text("\(TokenFormatter.format(val, unit: unitMode, language: language)) · \(TokenFormatter.formatPercent(ratio))")
                    .font(.system(size: 11, weight: .medium))
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    Capsule()
                        .fill(Color.primary.opacity(colorScheme == .dark ? 0.10 : 0.08))

                    Capsule()
                        .fill(
                            LinearGradient(
                                colors: [palette.0, palette.1],
                                startPoint: .leading,
                                endPoint: .trailing
                            )
                        )
                        .frame(width: max(ratio > 0 ? 6 : 0, geo.size.width * ratio))
                }
            }
            .frame(height: 6)
        }
    }
}
