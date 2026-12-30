import SwiftUI
import AgyTokenMonitorCore

struct SettingsView: View {
    @ObservedObject var viewModel: PopoverViewModel
    @ObservedObject var preferences: AppPreferences
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        VStack(spacing: 0) {
            topNavBar
                .padding(.horizontal, 14)
                .padding(.vertical, 11)

            Divider().opacity(0.5)

            ScrollView(.vertical, showsIndicators: false) {
                VStack(spacing: 12) {
                    menuBarDisplaySection
                    dataSourceSection
                    systemBehaviorSection
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
            }
        }
    }

    // MARK: - Top Navigation Bar

    private var topNavBar: some View {
        ZStack {
            HStack {
                Button {
                    viewModel.currentPage = .dashboard
                } label: {
                    HStack(spacing: 3) {
                        Image(systemName: "chevron.left")
                            .font(.system(size: 11.5, weight: .semibold))
                        Text("返回")
                            .font(.system(size: 12.5, weight: .medium))
                    }
                    .foregroundStyle(Color.accentColor)
                }
                .buttonStyle(.plain)

                Spacer()
            }

            Text("偏好设置")
                .font(.system(size: 13.5, weight: .semibold))
                .foregroundStyle(.primary)
        }
    }

    // MARK: - Section 1: Menu Bar Display

    private var menuBarDisplaySection: some View {
        settingsCard(title: "状态栏显示") {
            VStack(spacing: 10) {
                // Scope picker
                HStack {
                    Text("展示指标")
                        .font(.system(size: 12))
                        .foregroundStyle(.primary)
                    Spacer()
                    Picker("", selection: $preferences.menuBarScope) {
                        ForEach(MenuBarScope.allCases) { scope in
                            Text(scope.uiLabel).tag(scope)
                        }
                    }
                    .labelsHidden()
                    .pickerStyle(.menu)
                    .controlSize(.small)
                    .frame(maxWidth: 185, alignment: .trailing)
                }

                Divider().opacity(0.35)

                // Display mode segmented
                HStack {
                    Text("显示模式")
                        .font(.system(size: 12))
                        .foregroundStyle(.primary)
                    Spacer()
                    compactSegmented(
                        items: MenuBarDisplayMode.allCases,
                        selection: $preferences.menuBarDisplayMode,
                        label: { $0.uiShortLabel }
                    )
                }

                Divider().opacity(0.35)

                // Unit mode segmented
                HStack {
                    Text("数值单位")
                        .font(.system(size: 12))
                        .foregroundStyle(.primary)
                    Spacer()
                    compactSegmented(
                        items: UnitMode.allCases,
                        selection: $preferences.unitMode,
                        label: { $0.uiLabel }
                    )
                }

                Divider().opacity(0.35)

                // Metric mode segmented
                HStack {
                    Text("默认口径")
                        .font(.system(size: 12))
                        .foregroundStyle(.primary)
                    Spacer()
                    compactSegmented(
                        items: MetricMode.allCases,
                        selection: $preferences.metricMode,
                        label: { $0.uiSettingsLabel }
                    )
                }
            }
        }
    }

    // MARK: - Section 2: Data Source & Watcher

    private var dataSourceSection: some View {
        settingsCard(title: "数据源与监听") {
            VStack(alignment: .leading, spacing: 9) {
                HStack(spacing: 7) {
                    Image(systemName: "folder.fill")
                        .font(.system(size: 12))
                        .foregroundStyle(Color.accentColor)
                    Text(viewModel.brainRootDisplayPath)
                        .font(.system(size: 11.5, design: .monospaced))
                        .foregroundStyle(.primary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                }

                HStack(spacing: 6) {
                    Circle()
                        .fill(Color.green)
                        .frame(width: 7, height: 7)
                    Text(watcherStatusText)
                        .font(.system(size: 11))
                        .monospacedDigit()
                        .foregroundStyle(.secondary)
                        .lineLimit(2)
                }

                Button {
                    viewModel.rebuildIndex()
                } label: {
                    HStack(spacing: 6) {
                        if viewModel.isRebuilding {
                            ProgressView()
                                .controlSize(.mini)
                        } else {
                            Image(systemName: "arrow.triangle.2.circlepath")
                                .font(.system(size: 11.5, weight: .medium))
                        }
                        Text(viewModel.isRebuilding ? "正在重建本地索引…" : "重建本地索引")
                            .font(.system(size: 12, weight: .medium))
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 6.5)
                    .background(
                        RoundedRectangle(cornerRadius: 7.5, style: .continuous)
                            .fill(Color.primary.opacity(colorScheme == .dark ? 0.10 : 0.07))
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 7.5, style: .continuous)
                            .strokeBorder(Color.primary.opacity(0.10), lineWidth: 0.5)
                    )
                }
                .buttonStyle(.plain)
                .disabled(viewModel.isRebuilding)
            }
        }
    }

    private var watcherStatusText: String {
        let count = viewModel.snapshot?.indexedConversationCount ?? 0
        let sizeText = TokenFormatter.formatBytes(viewModel.snapshot?.cacheFileSizeBytes ?? 0)
        return "实时监听中 · 已索引 \(count) 个会话 · 缓存 \(sizeText)"
    }

    // MARK: - Section 3: System Behavior

    private var systemBehaviorSection: some View {
        settingsCard(title: "系统行为") {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text("登录时自动启动")
                        .font(.system(size: 12))
                        .foregroundStyle(.primary)
                    Spacer()
                    Toggle("", isOn: $preferences.launchAtLogin)
                        .labelsHidden()
                        .toggleStyle(.switch)
                        .controlSize(.small)
                }

                if let note = preferences.launchAtLoginNote {
                    Text(note)
                        .font(.system(size: 10.5))
                        .foregroundStyle(.orange)
                }

                Divider().opacity(0.35)

                Button {
                    viewModel.exportCSV()
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: "square.and.arrow.up")
                            .font(.system(size: 11.5, weight: .medium))
                        Text("导出当前范围 CSV 报表")
                            .font(.system(size: 12, weight: .medium))
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 6.5)
                    .background(
                        RoundedRectangle(cornerRadius: 7.5, style: .continuous)
                            .fill(Color.primary.opacity(colorScheme == .dark ? 0.10 : 0.07))
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 7.5, style: .continuous)
                            .strokeBorder(Color.primary.opacity(0.10), lineWidth: 0.5)
                    )
                }
                .buttonStyle(.plain)
            }
        }
    }

    // MARK: - Reusable Components

    @ViewBuilder
    private func settingsCard<Content: View>(title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title)
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(.secondary)
                .padding(.leading, 3)

            VStack(alignment: .leading, spacing: 0) {
                content()
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 11, style: .continuous)
                    .fill(.ultraThinMaterial)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 11, style: .continuous)
                    .strokeBorder(Color.primary.opacity(colorScheme == .dark ? 0.11 : 0.08), lineWidth: 0.75)
            )
        }
    }

    private func compactSegmented<T: Identifiable & Hashable>(
        items: [T],
        selection: Binding<T>,
        label: @escaping (T) -> String
    ) -> some View {
        HStack(spacing: 2) {
            ForEach(items) { item in
                let isSelected = selection.wrappedValue == item
                Button {
                    selection.wrappedValue = item
                } label: {
                    Text(label(item))
                        .font(.system(size: 10.5, weight: isSelected ? .semibold : .medium))
                        .foregroundStyle(isSelected ? Color.white : Color.secondary)
                        .padding(.horizontal, 7.5)
                        .padding(.vertical, 3.5)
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
