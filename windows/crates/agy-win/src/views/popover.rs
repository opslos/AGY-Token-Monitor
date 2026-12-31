use std::cell::Cell;
use std::rc::Rc;

use agy_core::{MetricMode, ResolvedLanguage, TimeRange, UnitMode};
use gpui::{
    Anchor, AnyElement, Bounds, BoxShadow, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, Subscription, Window, anchored, deferred, div, point,
    prelude::FluentBuilder, px, white,
};

use crate::i18n::Strings;
use crate::state::{AppState, PopoverPage};
use crate::theme::{Theme, UI_FONT_FAMILY};
use crate::views::icons::{IconKind, render_icon};
use crate::views::kpi_cards::render_kpi_cards;
use crate::views::model_breakdown::render_model_breakdown;
use crate::views::settings::render_settings_view;
use crate::views::trend_chart::render_trend_chart;

pub const POPOVER_WIDTH: f32 = 420.0;
pub const POPOVER_HEIGHT: f32 = 570.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FooterAction {
    Refresh,
    ExportCsv,
    Settings,
    Quit,
}

pub struct PopoverView {
    state: Entity<AppState>,
    focus_handle: FocusHandle,
    unit_menu_open: bool,
    scope_menu_open: bool,
    hovered_footer_action: Option<FooterAction>,
    plot_bounds: Rc<Cell<Bounds<Pixels>>>,
    _subscriptions: Vec<Subscription>,
}

impl PopoverView {
    pub fn new(
        state: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let sub_state = cx.observe(&state, |_this, _state, cx| {
            cx.notify();
        });

        let sub_appearance = cx.observe_window_appearance(window, |_this, window, cx| {
            window.refresh();
            cx.notify();
        });

        // Close & destroy the popover window on blur (click outside) unless a modal Save dialog is active
        let state_for_blur = state.clone();
        let sub_activation = cx.observe_window_activation(window, move |_this, window, cx| {
            if !window.is_window_active() {
                let exporting = state_for_blur.read(cx).is_exporting_dialog_open;
                if !exporting {
                    window.remove_window();
                }
            }
        });

        Self {
            state,
            focus_handle,
            unit_menu_open: false,
            scope_menu_open: false,
            hovered_footer_action: None,
            plot_bounds: Rc::new(Cell::new(Bounds::default())),
            _subscriptions: vec![sub_state, sub_appearance, sub_activation],
        }
    }

    fn render_dashboard(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let (
            time_range,
            metric_mode,
            unit_mode,
            chart_mode,
            hovered_index,
            snapshot,
            is_syncing,
            launch_at_login,
            lang,
        ) = {
            let s = self.state.read(cx);
            (
                s.time_range,
                s.metric_mode,
                s.unit_mode,
                s.chart_mode,
                s.hovered_trend_index,
                s.snapshot.clone(),
                s.is_syncing,
                s.launch_at_login,
                s.resolved_language(),
            )
        };

        let strings = Strings::of(lang);
        let theme_copy = *theme;
        let state_ref = self.state.clone();

        div()
            .flex()
            .flex_col()
            .size_full()
            // Header
            .child(self.render_header(time_range, metric_mode, unit_mode, lang, theme, cx))
            .child(div().w_full().h(px(1.0)).bg(theme.divider))
            // Scrollable main content
            .child(
                div()
                    .id("dashboard-scroll-area")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .px(px(13.0))
                    .py(px(7.0))
                    .flex()
                    .flex_col()
                    .gap(px(7.0))
                    .map(|col| {
                        if let Some(snap) = &snapshot {
                            col.child(render_kpi_cards(
                                &snap.totals,
                                snap.range,
                                metric_mode,
                                unit_mode,
                                lang,
                                &theme_copy,
                            ))
                            .child(render_trend_chart(
                                snap,
                                metric_mode,
                                unit_mode,
                                chart_mode,
                                hovered_index,
                                lang,
                                &state_ref,
                                self.plot_bounds.clone(),
                                &theme_copy,
                                cx,
                            ))
                            .child(render_model_breakdown(
                                &snap.models,
                                snap.range,
                                metric_mode,
                                unit_mode,
                                lang,
                                &theme_copy,
                            ))
                        } else {
                            col.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .w_full()
                                    .h(px(360.0))
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(theme_copy.text_secondary)
                                            .child(strings.loading_stats()),
                                    ),
                            )
                        }
                    }),
            )
            .child(div().w_full().h(px(1.0)).bg(theme.divider))
            // Footer bar
            .child(self.render_footer(launch_at_login, is_syncing, lang, theme, cx))
            .into_any_element()
    }

    fn render_header(
        &mut self,
        time_range: TimeRange,
        metric_mode: MetricMode,
        unit_mode: UnitMode,
        lang: ResolvedLanguage,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let strings = Strings::of(lang);
        let theme_copy = *theme;
        let st_range = self.state.clone();
        let st_metric = self.state.clone();
        let st_unit = self.state.clone();
        let unit_menu_open = self.unit_menu_open;

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .px(px(13.0))
            .pt(px(9.0))
            .pb(px(7.5))
            // Row 1: Title + status + TimeRange segmented control
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .w(px(7.0))
                                            .h(px(7.0))
                                            .rounded(px(99.0))
                                            .bg(theme.status_green)
                                            .shadow(vec![BoxShadow {
                                                color: theme.status_green.opacity(0.65),
                                                offset: point(px(0.0), px(0.0)),
                                                blur_radius: px(4.0),
                                                spread_radius: px(0.0),
                                                inset: false,
                                            }]),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.text_primary)
                                            .whitespace_nowrap()
                                            .child(strings.app_title()),
                                    ),
                            )
                            .child(
                                div()
                                    .pl(px(13.0))
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.status_green_text)
                                    .child(strings.live_status()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(2.0))
                            .p(px(2.0))
                            .rounded(px(8.0))
                            .bg(theme.control_bg)
                            .border(px(0.6))
                            .border_color(theme.control_border)
                            .children(TimeRange::ALL.iter().copied().enumerate().map(|(idx, r)| {
                                let is_sel = r == time_range;
                                let st = st_range.clone();
                                div()
                                    .id(("time-range-btn", idx))
                                    .px(px(8.5))
                                    .py(px(3.5))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .when(is_sel, |d| d.bg(theme_copy.accent))
                                    .text_size(px(11.0))
                                    .font_weight(if is_sel {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if is_sel {
                                        white()
                                    } else {
                                        theme_copy.text_secondary
                                    })
                                    .on_click(move |_, _, cx| {
                                        st.update(cx, |s, cx| s.set_time_range(r, cx));
                                    })
                                    .child(r.label_for(lang))
                            })),
                    ),
            )
            // Row 2: Metric mode toggle + Unit dropdown
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(2.0))
                            .p(px(2.0))
                            .rounded(px(7.5))
                            .bg(theme.control_bg)
                            .border(px(0.6))
                            .border_color(theme.control_border)
                            .children(MetricMode::ALL.iter().copied().enumerate().map(|(idx, m)| {
                                let is_sel = m == metric_mode;
                                let st = st_metric.clone();
                                div()
                                    .id(("metric-mode-btn", idx))
                                    .px(px(9.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .when(is_sel, |d| d.bg(theme_copy.accent_soft))
                                    .text_size(px(11.0))
                                    .font_weight(if is_sel {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if is_sel {
                                        white()
                                    } else {
                                        theme_copy.text_secondary
                                    })
                                    .on_click(move |_, _, cx| {
                                        st.update(cx, |s, cx| s.set_metric_mode(m, cx));
                                    })
                                    .child(m.short_label_for(lang))
                            })),
                    )
                    .child(
                        div()
                            .id("unit-dropdown-trigger")
                            .relative()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.5))
                            .px(px(8.0))
                            .py(px(3.5))
                            .rounded(px(7.0))
                            .bg(theme.control_bg)
                            .border(px(0.6))
                            .border_color(theme.control_border)
                            .cursor_pointer()
                            .hover(|d| d.bg(theme_copy.control_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.unit_menu_open = !this.unit_menu_open;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text_primary)
                                    .child(strings.unit_prefix(unit_mode.label_for(lang))),
                            )
                            .child(render_icon(
                                IconKind::ChevronUpDown,
                                10.0,
                                theme.text_secondary,
                            ))
                            .when(unit_menu_open, |trigger| {
                                trigger.child(
                                    deferred(
                                        anchored()
                                            .anchor(Anchor::TopRight)
                                            .snap_to_window_with_margin(px(8.0))
                                            .child(
                                                div()
                                                    .mt(px(4.0))
                                                    .w(px(108.0))
                                                    .p(px(4.0))
                                                    .rounded(px(8.0))
                                                    .bg(theme_copy.tooltip_bg)
                                                    .border(px(0.8))
                                                    .border_color(theme_copy.tooltip_border)
                                                    .shadow_md()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.0))
                                                    .on_mouse_down_out(cx.listener(
                                                        |this, _, _, cx| {
                                                            this.unit_menu_open = false;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .children(
                                                        UnitMode::ALL
                                                            .iter()
                                                            .copied()
                                                            .enumerate()
                                                            .map(|(idx, u)| {
                                                                let is_sel = u == unit_mode;
                                                                let st = st_unit.clone();
                                                                div()
                                                                    .id(("unit-opt", idx))
                                                                    .px(px(8.0))
                                                                    .py(px(4.5))
                                                                    .rounded(px(5.0))
                                                                    .cursor_pointer()
                                                                    .hover(|d| {
                                                                        d.bg(theme_copy
                                                                            .control_hover)
                                                                    })
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .justify_between()
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            st.update(cx, |s, cx| {
                                                                                s.set_unit_mode(
                                                                                    u, cx,
                                                                                );
                                                                            });
                                                                            this.unit_menu_open =
                                                                                false;
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .child(
                                                                        div()
                                                                            .text_size(px(11.0))
                                                                            .text_color(
                                                                                theme_copy
                                                                                    .text_primary,
                                                                            )
                                                                            .child(u.label_for(lang)),
                                                                    )
                                                                    .when(is_sel, |row| {
                                                                        row.child(render_icon(
                                                                            IconKind::Check,
                                                                            10.0,
                                                                            theme_copy.accent,
                                                                        ))
                                                                    })
                                                            }),
                                                    ),
                                            ),
                                    )
                                    .priority(2),
                                )
                            }),
                    ),
            )
    }

    fn render_footer(
        &self,
        launch_at_login: bool,
        is_syncing: bool,
        lang: ResolvedLanguage,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let strings = Strings::of(lang);
        let st_login = self.state.clone();
        let st_refresh = self.state.clone();
        let st_export = self.state.clone();
        let st_settings = self.state.clone();
        let st_quit = self.state.clone();

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(px(13.0))
            .py(px(7.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(7.0))
                    .child(render_toggle_switch(
                        "footer-launch-toggle",
                        launch_at_login,
                        theme,
                        move |next, cx| {
                            st_login.update(cx, |s, cx| s.set_launch_at_login(next, cx));
                        },
                    ))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_secondary)
                            .child(strings.launch_at_login_short()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(footer_icon_btn(
                        "footer-refresh",
                        FooterAction::Refresh,
                        IconKind::Refresh,
                        is_syncing,
                        theme,
                        cx,
                        move |cx| {
                            st_refresh.update(cx, |s, cx| s.trigger_manual_refresh(cx));
                        },
                    ))
                    .child(footer_icon_btn(
                        "footer-export",
                        FooterAction::ExportCsv,
                        IconKind::CsvDoc,
                        false,
                        theme,
                        cx,
                        move |cx| {
                            st_export.update(cx, |s, cx| s.trigger_export_csv(cx));
                        },
                    ))
                    .child(footer_icon_btn(
                        "footer-settings",
                        FooterAction::Settings,
                        IconKind::Gear,
                        false,
                        theme,
                        cx,
                        move |cx| {
                            st_settings.update(cx, |s, cx| {
                                s.current_page = PopoverPage::Settings;
                                cx.notify();
                            });
                        },
                    ))
                    .child(footer_icon_btn(
                        "footer-quit",
                        FooterAction::Quit,
                        IconKind::Power,
                        false,
                        theme,
                        cx,
                        move |cx| {
                            st_quit.update(cx, |s, cx| s.trigger_quit(cx));
                        },
                    )),
            )
    }
}

impl Render for PopoverView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::from_appearance(window.appearance());
        let (page, toast_message, lang) = {
            let s = self.state.read(cx);
            (s.current_page, s.toast_message.clone(), s.resolved_language())
        };
        let strings = Strings::of(lang);
        let footer_tooltip = if page == PopoverPage::Dashboard && toast_message.is_none() {
            self.hovered_footer_action.map(|action| match action {
                FooterAction::Refresh => strings.tooltip_refresh(),
                FooterAction::ExportCsv => strings.tooltip_export_csv(),
                FooterAction::Settings => strings.tooltip_settings(),
                FooterAction::Quit => strings.tooltip_quit(),
            })
        } else {
            None
        };

        let content: AnyElement = match page {
            PopoverPage::Dashboard => self.render_dashboard(&theme, cx),
            PopoverPage::Settings => render_settings_view(
                &self.state,
                self.scope_menu_open,
                |view: &mut PopoverView, open, cx| {
                    view.scope_menu_open = open;
                    cx.notify();
                },
                &theme,
                cx,
            ),
        };

        div()
            .id("popover-root-window")
            .track_focus(&self.focus_handle)
            .size_full()
            .font_family(UI_FONT_FAMILY)
            .on_key_down(|event: &KeyDownEvent, window, _cx| {
                if event.keystroke.key == "escape" {
                    window.remove_window();
                }
            })
            .child(
                div()
                    .relative()
                    .size_full()
                    .rounded(px(13.0))
                    .bg(theme.window_bg)
                    .border(px(1.0))
                    .border_color(theme.window_border)
                    .overflow_hidden()
                    .child(content)
                    .when_some(footer_tooltip, |root, tip| {
                        root.child(
                            div()
                                .absolute()
                                .bottom(px(42.0))
                                .right(px(13.0))
                                .px(px(8.5))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(theme.tooltip_bg)
                                .border(px(0.8))
                                .border_color(theme.tooltip_border)
                                .shadow_sm()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .whitespace_nowrap()
                                .child(tip),
                        )
                    })
                    .when_some(toast_message, |root, msg| {
                        root.child(
                            div()
                                .absolute()
                                .bottom(px(46.0))
                                .left_0()
                                .right_0()
                                .flex()
                                .justify_center()
                                .child(
                                    div()
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .rounded(px(99.0))
                                        .bg(theme.toast_bg)
                                        .border(px(0.8))
                                        .border_color(theme.toast_border)
                                        .shadow(vec![BoxShadow {
                                            color: gpui::black().opacity(if theme.is_dark {
                                                0.40
                                            } else {
                                                0.14
                                            }),
                                            offset: point(px(0.0), px(2.0)),
                                            blur_radius: px(8.0),
                                            spread_radius: px(0.0),
                                            inset: false,
                                        }])
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text_primary)
                                        .child(msg),
                                ),
                        )
                    }),
            )
    }
}

pub fn render_toggle_switch(
    id: &'static str,
    is_on: bool,
    theme: &Theme,
    on_toggle: impl Fn(bool, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let next = !is_on;
    div()
        .id(id)
        .w(px(30.0))
        .h(px(17.0))
        .p(px(2.0))
        .rounded(px(99.0))
        .bg(if is_on {
            theme.switch_on_bg
        } else {
            theme.switch_off_bg
        })
        .flex()
        .flex_row()
        .items_center()
        .when(is_on, |d| d.justify_end())
        .when(!is_on, |d| d.justify_start())
        .cursor_pointer()
        .on_click(move |_, _, cx| {
            on_toggle(next, cx);
        })
        .child(
            div()
                .w(px(13.0))
                .h(px(13.0))
                .rounded(px(99.0))
                .bg(white())
                .shadow_sm(),
        )
}

fn footer_icon_btn(
    id: &'static str,
    action: FooterAction,
    kind: IconKind,
    disabled: bool,
    theme: &Theme,
    cx: &mut Context<PopoverView>,
    on_click: impl Fn(&mut gpui::App) + 'static,
) -> impl IntoElement {
    let theme_copy = *theme;
    let icon_color = if disabled {
        theme.text_secondary.opacity(0.4)
    } else {
        theme.text_secondary
    };
    div()
        .id(id)
        .w(px(26.0))
        .h(px(24.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .when(!disabled, |d| {
            d.cursor_pointer().hover(|h| h.bg(theme_copy.control_hover))
        })
        .on_hover(cx.listener(move |this, is_hovered, _window, cx| {
            let next = if *is_hovered {
                Some(action)
            } else if this.hovered_footer_action == Some(action) {
                None
            } else {
                this.hovered_footer_action
            };
            if this.hovered_footer_action != next {
                this.hovered_footer_action = next;
                cx.notify();
            }
        }))
        .on_click(move |_, _, cx| {
            if !disabled {
                on_click(cx);
            }
        })
        .child(render_icon(kind, 13.5, icon_color))
}
