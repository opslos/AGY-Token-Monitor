import SwiftUI
import AgyTokenMonitorCore

struct PopoverRootView: View {
    @ObservedObject var viewModel: PopoverViewModel
    @ObservedObject var preferences: AppPreferences
    @Environment(\.colorScheme) private var colorScheme

    private var lang: ResolvedLanguage {
        preferences.resolvedLanguage
    }

    var body: some View {
        ZStack(alignment: .bottom) {
            Group {
                switch viewModel.currentPage {
                case .dashboard:
                    dashboardView
                case .settings:
                    SettingsView(viewModel: viewModel, preferences: preferences)
                }
            }
            .frame(width: 420, height: 570)

            if let toast = viewModel.toastMessage {
                Text(toast)
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.primary)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .background(.regularMaterial, in: Capsule())
                    .overlay(Capsule().strokeBorder(Color.primary.opacity(0.12), lineWidth: 0.75))
                    .shadow(color: Color.black.opacity(0.14), radius: 6, y: 2)
                    .padding(.bottom, 46)
                    .transition(.opacity.combined(with: .move(edge: .bottom)))
            }
        }
        .animation(.easeInOut(duration: 0.18), value: viewModel.currentPage)
        .animation(.easeInOut(duration: 0.2), value: viewModel.toastMessage)
        .background(backgroundLayer)
    }

    private var backgroundLayer: some View {
        Rectangle()
            .fill(.regularMaterial)
            .ignoresSafeArea()
    }

    // MARK: - Dashboard

    private var dashboardView: some View {
        VStack(spacing: 0) {
            headerSection
                .padding(.horizontal, 14)
                .padding(.top, 12)
                .padding(.bottom, 10)

            Divider().opacity(0.5)

            ScrollView(.vertical, showsIndicators: false) {
                VStack(spacing: 10) {
                    if let snapshot = viewModel.snapshot {
                        KpiCardsView(
                            totals: snapshot.totals,
                            range: snapshot.range,
                            metricMode: preferences.metricMode,
                            unitMode: preferences.unitMode,
                            language: lang
                        )

                        TrendChartView(
                            snapshot: snapshot,
                            metricMode: preferences.metricMode,
                            unitMode: preferences.unitMode,
                            language: lang,
                            chartMode: $preferences.chartMode,
                            hoveredIndex: $viewModel.hoveredTrendIndex
                        )

                        ModelBreakdownView(
                            models: snapshot.models,
                            range: snapshot.range,
                            metricMode: preferences.metricMode,
                            unitMode: preferences.unitMode,
                            language: lang
                        )
                    } else {
                        loadingPlaceholder
                    }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
            }

            Divider().opacity(0.5)

            footerBar
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
        }
    }

    // MARK: - Top Bar & Control Strip

    private var headerSection: some View {
        VStack(spacing: 9) {
            HStack(alignment: .center, spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 6) {
                        Circle()
                            .fill(Color.green)
                            .frame(width: 7, height: 7)
                            .shadow(color: Color.green.opacity(0.6), radius: 3)
                        Text(L10n.appTitle(lang))
                            .font(.system(size: 13.5, weight: .semibold))
                            .foregroundStyle(.primary)
                    }
                    Text(L10n.liveMonitoring(lang))
                        .font(.system(size: 10, weight: .medium))
                        .foregroundStyle(Color.green.opacity(colorScheme == .dark ? 0.9 : 0.78))
                        .padding(.leading, 13)
                }

                Spacer(minLength: 4)

                segmentedTimeRangePicker
            }

            HStack(spacing: 8) {
                metricModeToggle

                Spacer()

                unitMenuPicker
            }
        }
    }

    private var segmentedTimeRangePicker: some View {
        HStack(spacing: 2) {
            ForEach(TimeRange.allCases) { range in
                let isSelected = preferences.timeRange == range
                Button {
                    preferences.timeRange = range
                } label: {
                    Text(range.uiLabel(in: lang))
                        .font(.system(size: 11, weight: isSelected ? .semibold : .medium))
                        .foregroundStyle(isSelected ? Color.white : Color.secondary)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 4)
                        .background {
                            if isSelected {
                                RoundedRectangle(cornerRadius: 6, style: .continuous)
                                    .fill(Color.accentColor)
                            }
                        }
                }
                .buttonStyle(.plain)
            }
        }
        .padding(2)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(Color.primary.opacity(colorScheme == .dark ? 0.08 : 0.06))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.5)
        )
    }

    private var metricModeToggle: some View {
        HStack(spacing: 2) {
            ForEach(MetricMode.allCases) { mode in
                let isSelected = preferences.metricMode == mode
                Button {
                    preferences.metricMode = mode
                } label: {
                    Text(mode.uiShortLabel(in: lang))
                        .font(.system(size: 11, weight: isSelected ? .semibold : .medium))
                        .foregroundStyle(isSelected ? Color.white : Color.secondary)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 3.5)
                        .background {
                            if isSelected {
                                RoundedRectangle(cornerRadius: 6, style: .continuous)
                                    .fill(Color.accentColor.opacity(0.9))
                            }
                        }
                }
                .buttonStyle(.plain)
            }
        }
        .padding(2)
        .background(
            RoundedRectangle(cornerRadius: 7.5, style: .continuous)
                .fill(Color.primary.opacity(colorScheme == .dark ? 0.08 : 0.06))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 7.5, style: .continuous)
                .strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.5)
        )
    }

    private var unitMenuPicker: some View {
        Menu {
            ForEach(UnitMode.allCases) { mode in
                Button {
                    preferences.unitMode = mode
                } label: {
                    HStack {
                        Text(mode.uiLabel(in: lang))
                        if preferences.unitMode == mode {
                            Image(systemName: "checkmark")
                        }
                    }
                }
            }
        } label: {
            HStack(spacing: 4) {
                Text(L10n.unitPrefix(preferences.unitMode.uiLabel(in: lang), in: lang))
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(.primary)
                Image(systemName: "chevron.up.chevron.down")
                    .font(.system(size: 9, weight: .semibold))
                    .foregroundStyle(.secondary)
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .background(
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .fill(Color.primary.opacity(colorScheme == .dark ? 0.08 : 0.06))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .strokeBorder(Color.primary.opacity(0.1), lineWidth: 0.5)
            )
        }
        .menuStyle(.borderlessButton)
        .fixedSize()
    }

    // MARK: - Loading Placeholder

    private var loadingPlaceholder: some View {
        VStack(spacing: 10) {
            ProgressView()
                .controlSize(.small)
            Text(L10n.loadingStats(lang))
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity)
        .frame(height: 360)
    }

    // MARK: - Footer Bar

    private var footerBar: some View {
        HStack(spacing: 10) {
            Toggle(isOn: $preferences.launchAtLogin) {
                Text(L10n.launchAtLoginShort(lang))
                    .font(.system(size: 11.5, weight: .medium))
                    .foregroundStyle(.secondary)
            }
            .toggleStyle(.switch)
            .controlSize(.mini)

            Spacer()

            HStack(spacing: 6) {
                footerIconButton(
                    systemName: "arrow.clockwise",
                    help: L10n.menuRefresh(lang),
                    isDisabled: viewModel.isSyncing
                ) {
                    viewModel.triggerManualRefresh()
                }

                footerIconButton(
                    systemName: "doc.text",
                    help: L10n.helpExportCSV(lang)
                ) {
                    viewModel.exportCSV()
                }

                footerIconButton(
                    systemName: "gearshape",
                    help: L10n.preferencesTitle(lang)
                ) {
                    viewModel.currentPage = .settings
                }

                footerIconButton(
                    systemName: "power",
                    help: L10n.menuQuit(lang),
                    tint: .secondary
                ) {
                    viewModel.quitApp()
                }
            }
        }
    }

    private func footerIconButton(
        systemName: String,
        help: String,
        isDisabled: Bool = false,
        tint: Color = .secondary,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            Image(systemName: systemName)
                .font(.system(size: 12.5, weight: .medium))
                .foregroundStyle(isDisabled ? tint.opacity(0.4) : tint)
                .frame(width: 26, height: 24)
                .contentShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
        }
        .buttonStyle(.plain)
        .disabled(isDisabled)
        .help(help)
    }
}
