use agy_core::{
    AppLanguage, ChartMode, MenuBarDisplayMode, MenuBarScope, MenuBarSummary, MetricMode,
    ResolvedLanguage, TimeRange, TokenFormatter, UnitMode, UsageSnapshot,
};
use gpui::{Context, Window};

use crate::i18n::Strings;

/// Active page inside the 420x570 popover panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopoverPage {
    Dashboard,
    Settings,
}

/// Format an integer with comma thousands separators (for call counts).
pub fn format_with_commas(value: i64) -> String {
    TokenFormatter::format(value, UnitMode::Exact, false)
}

/// Shared UI & preference state observed by both Floating Capsule and Main Dashboard Popover.
pub struct AppState {
    pub time_range: TimeRange,
    pub metric_mode: MetricMode,
    pub unit_mode: UnitMode,
    pub chart_mode: ChartMode,
    pub capsule_display_mode: MenuBarDisplayMode,
    pub capsule_scope: MenuBarScope,
    pub capsule_enabled: bool,
    pub capsule_position: Option<(f32, f32)>,
    pub launch_at_login: bool,
    pub launch_at_login_note: Option<String>,
    pub language: AppLanguage,
    pub language_cli_override: Option<AppLanguage>,
    pub system_language: ResolvedLanguage,

    pub current_page: PopoverPage,
    pub summary: Option<MenuBarSummary>,
    pub snapshot: Option<UsageSnapshot>,
    pub hovered_trend_index: Option<usize>,
    pub is_syncing: bool,
    pub is_rebuilding: bool,
    pub is_exporting_dialog_open: bool,
    pub toast_message: Option<String>,
    pub toast_generation: u64,
    pub brain_root_display_path: String,

    // Action callbacks injected by the controller in main.rs
    pub on_range_changed: Option<Box<dyn Fn(TimeRange, &mut gpui::App)>>,
    pub on_preferences_changed: Option<Box<dyn Fn(&mut gpui::App)>>,
    pub on_toggle_capsule: Option<Box<dyn Fn(bool, &mut gpui::App)>>,
    pub on_capsule_click: Option<Box<dyn Fn((f32, f32, f32, f32), &mut gpui::App)>>,
    pub on_capsule_moved: Option<Box<dyn Fn(f32, f32, &mut gpui::App)>>,
    pub on_capsule_open_settings: Option<Box<dyn Fn((f32, f32, f32, f32), &mut gpui::App)>>,
    pub on_toggle_launch_at_login: Option<Box<dyn Fn(bool, &mut gpui::App)>>,
    pub on_manual_refresh: Option<Box<dyn Fn(&mut gpui::App)>>,
    pub on_rebuild_index: Option<Box<dyn Fn(&mut gpui::App)>>,
    pub on_export_csv: Option<Box<dyn Fn(&mut gpui::App)>>,
    pub on_quit: Option<Box<dyn Fn(&mut gpui::App)>>,
}

impl AppState {
    pub fn new(brain_root_display_path: String, system_language: ResolvedLanguage) -> Self {
        Self {
            time_range: TimeRange::Days7,
            metric_mode: MetricMode::WithCache,
            unit_mode: UnitMode::Yi,
            chart_mode: ChartMode::Total,
            capsule_display_mode: MenuBarDisplayMode::Minimal,
            capsule_scope: MenuBarScope::TodayWithCache,
            capsule_enabled: true,
            capsule_position: None,
            launch_at_login: false,
            launch_at_login_note: None,
            language: AppLanguage::Auto,
            language_cli_override: None,
            system_language,
            current_page: PopoverPage::Dashboard,
            summary: None,
            snapshot: None,
            hovered_trend_index: None,
            is_syncing: false,
            is_rebuilding: false,
            is_exporting_dialog_open: false,
            toast_message: None,
            toast_generation: 0,
            brain_root_display_path,
            on_range_changed: None,
            on_preferences_changed: None,
            on_toggle_capsule: None,
            on_capsule_click: None,
            on_capsule_moved: None,
            on_capsule_open_settings: None,
            on_toggle_launch_at_login: None,
            on_manual_refresh: None,
            on_rebuild_index: None,
            on_export_csv: None,
            on_quit: None,
        }
    }

    pub fn effective_language(&self) -> AppLanguage {
        self.language_cli_override.unwrap_or(self.language)
    }

    pub fn resolved_language(&self) -> ResolvedLanguage {
        self.effective_language().resolve(self.system_language)
    }

    pub fn capsule_text(&self) -> String {
        let Some(summary) = &self.summary else {
            return "--".to_string();
        };
        summary.format_display_text_localized(
            self.capsule_scope,
            self.capsule_display_mode,
            self.unit_mode,
            self.resolved_language(),
        )
    }

    pub fn desired_capsule_width(&self) -> f32 {
        let text = self.capsule_text();
        let mut visual_units = 0.0f32;
        for ch in text.chars() {
            if ch.is_ascii() {
                visual_units += 7.2;
            } else {
                visual_units += 12.6;
            }
        }
        // Left padding (11) + sparkle (13) + gap (6) + text + right padding (12) + border buffer (4)
        (visual_units + 46.0).clamp(84.0, 240.0)
    }

    pub fn tray_tooltip(&self) -> String {
        let lang = self.resolved_language();
        let strings = Strings::of(lang);
        let Some(summary) = &self.summary else {
            return strings.app_title().to_string();
        };
        let today = TokenFormatter::format_localized(summary.today_with_cache, self.unit_mode, true, lang);
        let today_net = TokenFormatter::format_localized(summary.today_net, self.unit_mode, true, lang);
        let days7 = TokenFormatter::format_localized(summary.days7_with_cache, self.unit_mode, true, lang);
        strings.tray_tooltip_summary(&today, &today_net, &days7)
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast_generation = self.toast_generation.wrapping_add(1);
        let expected_gen = self.toast_generation;
        self.toast_message = Some(msg.into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(2200))
                .await;
            let _ = this.update(cx, |state, cx| {
                if state.toast_generation == expected_gen {
                    state.toast_message = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn set_time_range(&mut self, range: TimeRange, cx: &mut Context<Self>) {
        if self.time_range == range {
            return;
        }
        self.time_range = range;
        self.hovered_trend_index = None;
        cx.notify();
        self.fire_preferences_changed(cx);
        if let Some(cb) = self.on_range_changed.take() {
            cb(range, cx);
            self.on_range_changed = Some(cb);
        }
    }

    pub fn set_metric_mode(&mut self, mode: MetricMode, cx: &mut Context<Self>) {
        if self.metric_mode == mode {
            return;
        }
        self.metric_mode = mode;
        cx.notify();
        self.fire_preferences_changed(cx);
    }

    pub fn set_unit_mode(&mut self, unit: UnitMode, cx: &mut Context<Self>) {
        if self.unit_mode == unit {
            return;
        }
        self.unit_mode = unit;
        cx.notify();
        self.fire_preferences_changed(cx);
    }

    pub fn set_chart_mode(&mut self, mode: ChartMode, cx: &mut Context<Self>) {
        if self.chart_mode == mode {
            return;
        }
        self.chart_mode = mode;
        cx.notify();
        self.fire_preferences_changed(cx);
    }

    pub fn set_capsule_display_mode(&mut self, mode: MenuBarDisplayMode, cx: &mut Context<Self>) {
        if self.capsule_display_mode == mode {
            return;
        }
        self.capsule_display_mode = mode;
        cx.notify();
        self.fire_preferences_changed(cx);
    }

    pub fn set_capsule_scope(&mut self, scope: MenuBarScope, cx: &mut Context<Self>) {
        if self.capsule_scope == scope {
            return;
        }
        self.capsule_scope = scope;
        cx.notify();
        self.fire_preferences_changed(cx);
    }

    pub fn set_capsule_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.capsule_enabled == enabled {
            return;
        }
        self.capsule_enabled = enabled;
        cx.notify();
        self.fire_preferences_changed(cx);
        if let Some(cb) = self.on_toggle_capsule.take() {
            cb(enabled, cx);
            self.on_toggle_capsule = Some(cb);
        }
    }

    pub fn set_language(&mut self, language: AppLanguage, cx: &mut Context<Self>) {
        if self.language == language && self.language_cli_override.is_none() {
            return;
        }
        self.language = language;
        self.language_cli_override = None;
        cx.notify();
        self.fire_preferences_changed(cx);
    }

    pub fn set_launch_at_login(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.launch_at_login == enabled {
            return;
        }
        self.launch_at_login = enabled;
        cx.notify();
        if let Some(cb) = self.on_toggle_launch_at_login.take() {
            cb(enabled, cx);
            self.on_toggle_launch_at_login = Some(cb);
        }
    }

    pub fn trigger_manual_refresh(&mut self, cx: &mut Context<Self>) {
        if self.is_syncing {
            return;
        }
        self.is_syncing = true;
        cx.notify();
        if let Some(cb) = self.on_manual_refresh.take() {
            cb(cx);
            self.on_manual_refresh = Some(cb);
        }
    }

    pub fn trigger_rebuild_index(&mut self, cx: &mut Context<Self>) {
        if self.is_rebuilding {
            return;
        }
        self.is_rebuilding = true;
        cx.notify();
        if let Some(cb) = self.on_rebuild_index.take() {
            cb(cx);
            self.on_rebuild_index = Some(cb);
        }
    }

    pub fn trigger_export_csv(&mut self, cx: &mut Context<Self>) {
        if let Some(cb) = self.on_export_csv.take() {
            cb(cx);
            self.on_export_csv = Some(cb);
        }
    }

    pub fn trigger_quit(&mut self, cx: &mut Context<Self>) {
        if let Some(cb) = self.on_quit.take() {
            cb(cx);
            self.on_quit = Some(cb);
        }
    }

    pub fn notify_capsule_clicked(&mut self, window: &Window, cx: &mut Context<Self>) {
        let bounds = window.bounds();
        let rect = (
            f32::from(bounds.origin.x),
            f32::from(bounds.origin.y),
            f32::from(bounds.size.width),
            f32::from(bounds.size.height),
        );
        if let Some(cb) = self.on_capsule_click.take() {
            cb(rect, cx);
            self.on_capsule_click = Some(cb);
        }
    }

    pub fn notify_capsule_open_settings(&mut self, window: &Window, cx: &mut Context<Self>) {
        let bounds = window.bounds();
        let rect = (
            f32::from(bounds.origin.x),
            f32::from(bounds.origin.y),
            f32::from(bounds.size.width),
            f32::from(bounds.size.height),
        );
        if let Some(cb) = self.on_capsule_open_settings.take() {
            cb(rect, cx);
            self.on_capsule_open_settings = Some(cb);
        }
    }

    pub fn notify_capsule_moved(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        self.capsule_position = Some((x, y));
        if let Some(cb) = self.on_capsule_moved.take() {
            cb(x, y, cx);
            self.on_capsule_moved = Some(cb);
        }
    }

    fn fire_preferences_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(cb) = self.on_preferences_changed.take() {
            cb(cx);
            self.on_preferences_changed = Some(cb);
        }
    }
}
