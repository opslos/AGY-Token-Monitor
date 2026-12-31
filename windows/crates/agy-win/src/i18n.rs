use agy_core::{MetricMode, ResolvedLanguage, TimeRange, TokenFormatter};

/// Centralized bilingual UI strings (`ZhCn` / `EnUs`) for the `agy-win` GPUI app.
#[derive(Clone, Copy)]
pub struct Strings(pub ResolvedLanguage);

impl Strings {
    pub fn of(lang: ResolvedLanguage) -> Self {
        Self(lang)
    }

    fn pick(self, zh: &'static str, en: &'static str) -> &'static str {
        match self.0 {
            ResolvedLanguage::ZhCn => zh,
            ResolvedLanguage::EnUs => en,
        }
    }

    // Header & common
    pub fn app_title(self) -> &'static str {
        self.pick("AGY Token 监控", "AGY Token Monitor")
    }

    pub fn live_status(self) -> &'static str {
        self.pick("实时监听", "Live")
    }

    pub fn loading_stats(self) -> &'static str {
        self.pick("正在加载本地用量统计…", "Loading local usage stats…")
    }

    pub fn unit_prefix(self, unit_label: &str) -> String {
        match self.0 {
            ResolvedLanguage::ZhCn => format!("单位: {unit_label}"),
            ResolvedLanguage::EnUs => format!("Unit: {unit_label}"),
        }
    }

    // Footer & button tooltips
    pub fn launch_at_login_short(self) -> &'static str {
        self.pick("开机自启", "Launch at Login")
    }

    pub fn tooltip_refresh(self) -> &'static str {
        self.pick("立即刷新", "Refresh Now")
    }

    pub fn tooltip_export_csv(self) -> &'static str {
        self.pick("导出 CSV", "Export CSV")
    }

    pub fn tooltip_settings(self) -> &'static str {
        self.pick("偏好设置", "Preferences")
    }

    pub fn tooltip_quit(self) -> &'static str {
        self.pick("退出", "Quit")
    }

    // KPI cards
    pub fn kpi_total_title(self, range: TimeRange, metric_mode: MetricMode) -> &'static str {
        match (self.0, range, metric_mode) {
            (ResolvedLanguage::ZhCn, TimeRange::Today, MetricMode::NetOnly) => "今日净消耗",
            (ResolvedLanguage::ZhCn, _, MetricMode::NetOnly) => "净消耗总计",
            (ResolvedLanguage::ZhCn, TimeRange::Today, MetricMode::WithCache) => "今日总计",
            (ResolvedLanguage::ZhCn, _, MetricMode::WithCache) => "全口径总计",
            (ResolvedLanguage::EnUs, TimeRange::Today, MetricMode::NetOnly) => "Today Net",
            (ResolvedLanguage::EnUs, _, MetricMode::NetOnly) => "Net Total",
            (ResolvedLanguage::EnUs, TimeRange::Today, MetricMode::WithCache) => "Today Total",
            (ResolvedLanguage::EnUs, _, MetricMode::WithCache) => "Total (w/ Cache)",
        }
    }

    pub fn kpi_convs_calls(self, convs: usize, calls_formatted: &str, calls_raw: i64) -> String {
        match self.0 {
            ResolvedLanguage::ZhCn => format!("{convs} 会话 · {calls_formatted} 调用"),
            ResolvedLanguage::EnUs => {
                let conv_unit = if convs == 1 { "conv" } else { "convs" };
                let call_unit = if calls_raw == 1 { "call" } else { "calls" };
                format!("{convs} {conv_unit} · {calls_formatted} {call_unit}")
            }
        }
    }

    pub fn kpi_cache_read(self) -> &'static str {
        self.pick("缓存读取", "Cache Read")
    }

    pub fn kpi_hit_rate(self, pct: &str) -> String {
        match self.0 {
            ResolvedLanguage::ZhCn => format!("命中率 {pct}"),
            ResolvedLanguage::EnUs => format!("Hit {pct}"),
        }
    }

    pub fn kpi_new_input(self) -> &'static str {
        self.pick("新增输入", "New Input")
    }

    pub fn kpi_model_output(self) -> &'static str {
        self.pick("模型输出", "Output")
    }

    pub fn kpi_share(self, pct: &str) -> String {
        match self.0 {
            ResolvedLanguage::ZhCn => format!("占 {pct}"),
            ResolvedLanguage::EnUs => format!("{pct} share"),
        }
    }

    // Trend chart
    pub fn trend_title(self, range: TimeRange, today_end_hour_label: &str) -> String {
        match (self.0, range) {
            (ResolvedLanguage::ZhCn, TimeRange::Today) => {
                format!("今日按小时趋势 ({today_end_hour_label})")
            }
            (ResolvedLanguage::ZhCn, TimeRange::Days7) => "近 7 天消耗趋势".to_string(),
            (ResolvedLanguage::ZhCn, TimeRange::Days30) => "近 30 天消耗趋势".to_string(),
            (ResolvedLanguage::ZhCn, TimeRange::All) => "全部历史消耗趋势".to_string(),
            (ResolvedLanguage::EnUs, TimeRange::Today) => {
                format!("Today Hourly ({today_end_hour_label})")
            }
            (ResolvedLanguage::EnUs, TimeRange::Days7) => "Last 7 Days Trend".to_string(),
            (ResolvedLanguage::EnUs, TimeRange::Days30) => "Last 30 Days Trend".to_string(),
            (ResolvedLanguage::EnUs, TimeRange::All) => "All-Time Trend".to_string(),
        }
    }

    pub fn chart_legend_cache(self) -> &'static str {
        self.pick("缓存读取", "Cache Read")
    }

    pub fn chart_legend_input(self) -> &'static str {
        self.pick("新增输入", "New Input")
    }

    pub fn chart_legend_output(self) -> &'static str {
        self.pick("输出", "Output")
    }

    pub fn chart_empty(self) -> &'static str {
        self.pick("暂无趋势数据", "No trend data yet")
    }

    pub fn chart_tooltip_calls(self, calls: i64) -> String {
        match self.0 {
            ResolvedLanguage::ZhCn => format!("{calls} 调用"),
            ResolvedLanguage::EnUs => {
                if calls == 1 {
                    "1 call".to_string()
                } else {
                    format!("{calls} calls")
                }
            }
        }
    }

    pub fn chart_tooltip_primary(self, metric_mode: MetricMode) -> &'static str {
        match (self.0, metric_mode) {
            (ResolvedLanguage::ZhCn, MetricMode::WithCache) => "总计",
            (ResolvedLanguage::ZhCn, MetricMode::NetOnly) => "净消耗",
            (ResolvedLanguage::EnUs, MetricMode::WithCache) => "Total",
            (ResolvedLanguage::EnUs, MetricMode::NetOnly) => "Net",
        }
    }

    // Model breakdown
    pub fn models_title(self, range: TimeRange) -> &'static str {
        match (self.0, range) {
            (ResolvedLanguage::ZhCn, TimeRange::Today) => "今日活跃模型",
            (ResolvedLanguage::ZhCn, _) => "模型分布",
            (ResolvedLanguage::EnUs, TimeRange::Today) => "Active Models Today",
            (ResolvedLanguage::EnUs, _) => "Models",
        }
    }

    pub fn models_count(self, count: usize) -> String {
        match self.0 {
            ResolvedLanguage::ZhCn => format!("{count} 个模型"),
            ResolvedLanguage::EnUs => {
                if count == 1 {
                    "1 model".to_string()
                } else {
                    format!("{count} models")
                }
            }
        }
    }

    pub fn models_empty(self) -> &'static str {
        self.pick("当前时间范围内暂无模型调用", "No model usage in this range")
    }

    // Settings
    pub fn settings_back(self) -> &'static str {
        self.pick("返回", "Back")
    }

    pub fn settings_title(self) -> &'static str {
        self.pick("偏好设置", "Preferences")
    }

    pub fn settings_section_capsule(self) -> &'static str {
        self.pick("悬浮胶囊与托盘显示", "Floating Capsule & Tray")
    }

    pub fn settings_show_capsule(self) -> &'static str {
        self.pick("显示桌面悬浮胶囊", "Show Floating Capsule")
    }

    pub fn settings_scope(self) -> &'static str {
        self.pick("展示指标", "Display Metric")
    }

    pub fn settings_display_mode(self) -> &'static str {
        self.pick("显示模式", "Display Mode")
    }

    pub fn settings_unit(self) -> &'static str {
        self.pick("数值单位", "Number Unit")
    }

    pub fn settings_default_metric(self) -> &'static str {
        self.pick("默认口径", "Default Metric")
    }

    pub fn settings_section_data(self) -> &'static str {
        self.pick("数据源与监听", "Data Source & Watcher")
    }

    pub fn settings_watcher_status(self, indexed_count: usize, cache_bytes: i64) -> String {
        let size = TokenFormatter::format_bytes(cache_bytes);
        match self.0 {
            ResolvedLanguage::ZhCn => {
                format!("实时监听中 · 已索引 {indexed_count} 个会话 · 缓存 {size}")
            }
            ResolvedLanguage::EnUs => {
                let conv_unit = if indexed_count == 1 { "conv" } else { "convs" };
                format!("Live watching · {indexed_count} {conv_unit} indexed · Cache {size}")
            }
        }
    }

    pub fn settings_rebuilding(self) -> &'static str {
        self.pick("正在重建本地索引…", "Rebuilding Local Index…")
    }

    pub fn settings_rebuild(self) -> &'static str {
        self.pick("重建本地索引", "Rebuild Local Index")
    }

    pub fn settings_section_system(self) -> &'static str {
        self.pick("系统行为", "System & Language")
    }

    pub fn settings_language(self) -> &'static str {
        self.pick("界面语言", "Language")
    }

    pub fn settings_launch_at_login(self) -> &'static str {
        self.pick("登录时自动启动", "Launch at Login")
    }

    pub fn settings_export_csv(self) -> &'static str {
        self.pick("导出当前范围 CSV 报表", "Export Current Range as CSV")
    }

    // Tray tooltip & Toasts & Errors
    pub fn tray_tooltip_summary(self, today: &str, today_net: &str, days7: &str) -> String {
        match self.0 {
            ResolvedLanguage::ZhCn => {
                format!("AGY Token 监控\n今日: {today} (净 {today_net})\n近7天: {days7}")
            }
            ResolvedLanguage::EnUs => {
                format!("AGY Token Monitor\nToday: {today} (Net {today_net})\n7D: {days7}")
            }
        }
    }

    pub fn toast_refreshed(self) -> &'static str {
        self.pick("已刷新最新用量", "Usage refreshed")
    }

    pub fn toast_rebuilt(self) -> &'static str {
        self.pick("本地索引已重建", "Local index rebuilt")
    }

    pub fn toast_exported(self, filename: &str) -> String {
        match self.0 {
            ResolvedLanguage::ZhCn => format!("已导出至 {filename}"),
            ResolvedLanguage::EnUs => format!("Exported to {filename}"),
        }
    }

    pub fn toast_export_failed(self, err: &str) -> String {
        match self.0 {
            ResolvedLanguage::ZhCn => format!("导出失败：{err}"),
            ResolvedLanguage::EnUs => format!("Export failed: {err}"),
        }
    }

    pub fn error_launch_at_login(self, err: &str) -> String {
        match self.0 {
            ResolvedLanguage::ZhCn => format!("设置开机自启失败：{err}"),
            ResolvedLanguage::EnUs => format!("Failed to update Launch at Login: {err}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bilingual_strings_are_complete_and_distinct() {
        let zh = Strings::of(ResolvedLanguage::ZhCn);
        let en = Strings::of(ResolvedLanguage::EnUs);

        assert_eq!(zh.app_title(), "AGY Token 监控");
        assert_eq!(en.app_title(), "AGY Token Monitor");
        assert_eq!(zh.live_status(), "实时监听");
        assert_eq!(en.live_status(), "Live");
        assert_eq!(zh.settings_language(), "界面语言");
        assert_eq!(en.settings_language(), "Language");
        assert_eq!(en.kpi_convs_calls(1, "1", 1), "1 conv · 1 call");
        assert_eq!(en.kpi_convs_calls(5, "1,234", 1234), "5 convs · 1,234 calls");
        assert_eq!(zh.kpi_convs_calls(5, "1,234", 1234), "5 会话 · 1,234 调用");
        assert_eq!(en.models_count(1), "1 model");
        assert_eq!(en.models_count(3), "3 models");
        assert_eq!(zh.models_count(3), "3 个模型");
        assert_eq!(en.tooltip_refresh(), "Refresh Now");
        assert_eq!(zh.tooltip_refresh(), "立即刷新");
        assert_eq!(en.toast_refreshed(), "Usage refreshed");
        assert_eq!(zh.toast_refreshed(), "已刷新最新用量");
    }
}
