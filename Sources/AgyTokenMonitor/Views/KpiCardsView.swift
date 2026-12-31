import SwiftUI
import AgyTokenMonitorCore

struct KpiCardsView: View {
    let totals: TokenTotals
    let range: TimeRange
    let metricMode: MetricMode
    let unitMode: UnitMode
    let language: ResolvedLanguage

    @Environment(\.colorScheme) private var colorScheme

    private let columns = [
        GridItem(.flexible(), spacing: 9),
        GridItem(.flexible(), spacing: 9)
    ]

    var body: some View {
        LazyVGrid(columns: columns, spacing: 9) {
            // Card 1: Total (Accent highlighted)
            kpiCard(isAccent: true) {
                Text(totalCardTitle)
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.secondary)

                Text(TokenFormatter.format(totals.value(for: metricMode), unit: unitMode, language: language))
                    .font(.system(size: 19, weight: .bold, design: .rounded))
                    .monospacedDigit()
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                    .minimumScaleFactor(0.72)

                Text(L10n.sessionsAndCalls(
                    conversations: totals.conversations,
                    calls: totals.calls,
                    formattedCalls: formatCalls(totals.calls),
                    in: language
                ))
                    .font(.system(size: 10.5, weight: .regular))
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            // Card 2: Cache Read + Hit Rate Badge
            kpiCard(isAccent: false) {
                Text(L10n.cacheRead(language))
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.secondary)

                Text(TokenFormatter.format(totals.cacheReadTokens, unit: unitMode, language: language))
                    .font(.system(size: 19, weight: .bold, design: .rounded))
                    .monospacedDigit()
                    .foregroundStyle(metricMode == .netOnly ? .secondary : .primary)
                    .lineLimit(1)
                    .minimumScaleFactor(0.72)

                Text(L10n.hitRateBadge(TokenFormatter.formatPercent(totals.cacheHitRate), in: language))
                    .font(.system(size: 10, weight: .semibold))
                    .monospacedDigit()
                    .foregroundStyle(emeraldTextColor)
                    .padding(.horizontal, 6.5)
                    .padding(.vertical, 2)
                    .background(
                        Capsule()
                            .fill(Color.green.opacity(colorScheme == .dark ? 0.2 : 0.14))
                    )
            }

            // Card 3: New Input
            kpiCard(isAccent: false) {
                Text(L10n.newInput(language))
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.secondary)

                Text(TokenFormatter.format(totals.inputTokens, unit: unitMode, language: language))
                    .font(.system(size: 18, weight: .bold, design: .rounded))
                    .monospacedDigit()
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                    .minimumScaleFactor(0.72)

                Text(L10n.shareOfTotal(shareText(for: totals.inputTokens), in: language))
                    .font(.system(size: 10.5))
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
            }

            // Card 4: Output
            kpiCard(isAccent: false) {
                Text(L10n.modelOutput(language))
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.secondary)

                Text(TokenFormatter.format(totals.outputTokens, unit: unitMode, language: language))
                    .font(.system(size: 18, weight: .bold, design: .rounded))
                    .monospacedDigit()
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                    .minimumScaleFactor(0.72)

                Text(L10n.shareOfTotal(shareText(for: totals.outputTokens), in: language))
                    .font(.system(size: 10.5))
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
            }
        }
    }

    private var totalCardTitle: String {
        L10n.totalCardTitle(range: range, metricMode: metricMode, in: language)
    }

    private var emeraldTextColor: Color {
        colorScheme == .dark
            ? Color(red: 0.28, green: 0.88, blue: 0.56)
            : Color(red: 0.06, green: 0.56, blue: 0.34)
    }

    private func shareText(for part: Int64) -> String {
        let base = max(1, totals.value(for: metricMode))
        let ratio = Double(part) / Double(base)
        return TokenFormatter.formatPercent(ratio)
    }

    private func formatCalls(_ calls: Int64) -> String {
        calls.formatted(.number)
    }

    @ViewBuilder
    private func kpiCard<Content: View>(isAccent: Bool, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            content()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 11)
        .padding(.vertical, 9.5)
        .background {
            RoundedRectangle(cornerRadius: 11, style: .continuous)
                .fill(.ultraThinMaterial)
                .overlay {
                    if isAccent {
                        RoundedRectangle(cornerRadius: 11, style: .continuous)
                            .fill(Color.accentColor.opacity(colorScheme == .dark ? 0.12 : 0.06))
                    }
                }
        }
        .overlay {
            RoundedRectangle(cornerRadius: 11, style: .continuous)
                .strokeBorder(
                    isAccent
                        ? Color.accentColor.opacity(colorScheme == .dark ? 0.65 : 0.45)
                        : Color.primary.opacity(colorScheme == .dark ? 0.11 : 0.08),
                    lineWidth: isAccent ? 1.1 : 0.75
                )
        }
    }
}
