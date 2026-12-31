use agy_core::{AppLanguage, MenuBarDisplayMode, MenuBarScope, MetricMode, UnitMode};
use gpui::{
    Anchor, AnyElement, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, anchored, deferred, div,
    prelude::FluentBuilder, px, white,
};

use crate::i18n::Strings;
use crate::state::{AppState, PopoverPage};
use crate::theme::Theme;
use crate::views::icons::{IconKind, render_icon};
use crate::views::popover::render_toggle_switch;

pub fn render_settings_view<V: 'static>(
    state: &Entity<AppState>,
    scope_menu_open: bool,
    on_toggle_scope_menu: impl Fn(&mut V, bool, &mut Context<V>) + Clone + 'static,
    theme: &Theme,
    cx: &mut Context<V>,
) -> AnyElement {
    let s = state.read(cx);
    let capsule_enabled = s.capsule_enabled;
    let capsule_scope = s.capsule_scope;
    let capsule_display_mode = s.capsule_display_mode;
    let unit_mode = s.unit_mode;
    let metric_mode = s.metric_mode;
    let effective_lang = s.effective_language();
    let lang = s.resolved_language();
    let strings = Strings::of(lang);
    let brain_path = s.brain_root_display_path.clone();
    let indexed_count = s
        .snapshot
        .as_ref()
        .map(|sn| sn.indexed_conversation_count)
        .or_else(|| s.summary.as_ref().map(|su| su.indexed_conversations))
        .unwrap_or(0);
    let cache_bytes = s
        .snapshot
        .as_ref()
        .map(|sn| sn.cache_file_size_bytes)
        .unwrap_or(0);
    let is_rebuilding = s.is_rebuilding;
    let launch_at_login = s.launch_at_login;
    let launch_note = s.launch_at_login_note.clone();

    let watcher_status = strings.settings_watcher_status(indexed_count, cache_bytes);

    let theme_copy = *theme;
    let st_back = state.clone();
    let st_capsule_toggle = state.clone();
    let st_scope = state.clone();
    let st_display = state.clone();
    let st_unit = state.clone();
    let st_metric = state.clone();
    let st_rebuild = state.clone();
    let st_lang = state.clone();
    let st_login = state.clone();
    let st_export = state.clone();

    let toggle_menu_open = on_toggle_scope_menu.clone();
    let toggle_menu_close = on_toggle_scope_menu.clone();
    let toggle_menu_pick = on_toggle_scope_menu;

    div()
        .flex()
        .flex_col()
        .size_full()
        // Top Navigation Bar
        .child(
            div()
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .w_full()
                .px(px(14.0))
                .py(px(9.5))
                .child(
                    div()
                        .id("settings-back-btn")
                        .absolute()
                        .left(px(14.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(3.0))
                        .cursor_pointer()
                        .hover(|d| d.opacity(0.8))
                        .on_click(move |_, _, cx| {
                            st_back.update(cx, |s, cx| {
                                s.current_page = PopoverPage::Dashboard;
                                cx.notify();
                            });
                        })
                        .child(render_icon(IconKind::ChevronLeft, 12.0, theme.accent))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.accent)
                                .child(strings.settings_back()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(strings.settings_title()),
                ),
        )
        .child(div().w_full().h(px(1.0)).bg(theme.divider))
        // Scrollable body
        .child(
            div()
                .id("settings-scroll-body")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .px(px(14.0))
                .py(px(9.0))
                .flex()
                .flex_col()
                .gap(px(9.0))
                // Section 1: Floating Capsule & Tray Display
                .child(settings_card(
                    strings.settings_section_capsule(),
                    theme,
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .w_full()
                        // Enable Floating Capsule
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.text_primary)
                                        .child(strings.settings_show_capsule()),
                                )
                                .child(render_toggle_switch(
                                    "settings-capsule-toggle",
                                    capsule_enabled,
                                    theme,
                                    move |next, cx| {
                                        st_capsule_toggle
                                            .update(cx, |s, cx| s.set_capsule_enabled(next, cx));
                                    },
                                )),
                        )
                        .child(div().w_full().h(px(1.0)).bg(theme.divider))
                        // Scope picker dropdown
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.text_primary)
                                        .child(strings.settings_scope()),
                                )
                                .child(
                                    div()
                                        .id("settings-scope-dropdown")
                                        .relative()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(5.0))
                                        .px(px(8.0))
                                        .py(px(3.5))
                                        .rounded(px(7.0))
                                        .bg(theme.control_bg)
                                        .border(px(0.6))
                                        .border_color(theme.control_border)
                                        .cursor_pointer()
                                        .hover(|d| d.bg(theme_copy.control_hover))
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            toggle_menu_open(view, !scope_menu_open, cx);
                                        }))
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.text_primary)
                                                .child(capsule_scope.label_for(lang)),
                                        )
                                        .child(render_icon(
                                            IconKind::ChevronUpDown,
                                            10.0,
                                            theme.text_secondary,
                                        ))
                                        .when(scope_menu_open, |trigger| {
                                            let on_close = toggle_menu_close.clone();
                                            let on_pick = toggle_menu_pick.clone();
                                            trigger.child(
                                                deferred(
                                                    anchored()
                                                        .anchor(Anchor::TopRight)
                                                        .snap_to_window_with_margin(px(8.0))
                                                        .child(
                                                            div()
                                                                .mt(px(4.0))
                                                                .w(px(174.0))
                                                                .p(px(4.0))
                                                                .rounded(px(8.0))
                                                                .bg(theme_copy.tooltip_bg)
                                                                .border(px(0.8))
                                                                .border_color(
                                                                    theme_copy.tooltip_border,
                                                                )
                                                                .shadow_md()
                                                                .flex()
                                                                .flex_col()
                                                                .gap(px(2.0))
                                                                .on_mouse_down_out(cx.listener(
                                                                    move |view, _, _, cx| {
                                                                        on_close(view, false, cx);
                                                                    },
                                                                ))
                                                                .children(
                                                                    MenuBarScope::ALL
                                                                        .iter()
                                                                        .copied()
                                                                        .enumerate()
                                                                        .map(|(idx, sc)| {
                                                                            let selected =
                                                                                sc == capsule_scope;
                                                                            let st =
                                                                                st_scope.clone();
                                                                            let on_pick_item =
                                                                                on_pick.clone();
                                                                            div()
                                                                                .id((
                                                                                    "scope-opt",
                                                                                    idx,
                                                                                ))
                                                                                .px(px(8.0))
                                                                                .py(px(5.0))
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
                                                                                .on_click(
                                                                                    cx.listener(
                                                                                        move |view,
                                                                                              _,
                                                                                              _,
                                                                                              cx| {
                                                                                            st.update(
                                                                                                cx,
                                                                                                |s, cx| {
                                                                                                    s.set_capsule_scope(
                                                                                                        sc,
                                                                                                        cx,
                                                                                                    );
                                                                                                },
                                                                                            );
                                                                                            on_pick_item(
                                                                                                view,
                                                                                                false,
                                                                                                cx,
                                                                                            );
                                                                                        },
                                                                                    ),
                                                                                )
                                                                                .child(
                                                                                    div()
                                                                                        .text_size(
                                                                                            px(11.0),
                                                                                        )
                                                                                        .text_color(
                                                                                            theme_copy
                                                                                                .text_primary,
                                                                                        )
                                                                                        .child(
                                                                                            sc.label_for(lang),
                                                                                        ),
                                                                                )
                                                                                .when(
                                                                                    selected,
                                                                                    |row| {
                                                                                        row.child(
                                                                                            render_icon(
                                                                                                IconKind::Check,
                                                                                                10.0,
                                                                                                theme_copy.accent,
                                                                                            ),
                                                                                        )
                                                                                    },
                                                                                )
                                                                        }),
                                                                ),
                                                        ),
                                                )
                                                .priority(2),
                                            )
                                        }),
                                ),
                        )
                        .child(div().w_full().h(px(1.0)).bg(theme.divider))
                        // Display Mode segmented
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.text_primary)
                                        .child(strings.settings_display_mode()),
                                )
                                .child(compact_segmented(
                                    "settings-display",
                                    MenuBarDisplayMode::ALL,
                                    capsule_display_mode,
                                    move |m| m.short_label_for(lang),
                                    theme,
                                    move |m, cx| {
                                        st_display
                                            .update(cx, |s, cx| s.set_capsule_display_mode(m, cx));
                                    },
                                )),
                        )
                        .child(div().w_full().h(px(1.0)).bg(theme.divider))
                        // Unit Mode segmented
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.text_primary)
                                        .child(strings.settings_unit()),
                                )
                                .child(compact_segmented(
                                    "settings-unit",
                                    UnitMode::ALL,
                                    unit_mode,
                                    move |u| u.label_for(lang),
                                    theme,
                                    move |u, cx| {
                                        st_unit.update(cx, |s, cx| s.set_unit_mode(u, cx));
                                    },
                                )),
                        )
                        .child(div().w_full().h(px(1.0)).bg(theme.divider))
                        // Default Metric Mode segmented
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.text_primary)
                                        .child(strings.settings_default_metric()),
                                )
                                .child(compact_segmented(
                                    "settings-metric",
                                    MetricMode::ALL,
                                    metric_mode,
                                    move |m| m.label_for(lang),
                                    theme,
                                    move |m, cx| {
                                        st_metric.update(cx, |s, cx| s.set_metric_mode(m, cx));
                                    },
                                )),
                        ),
                ))
                // Section 2: Data Source & Watcher
                .child(settings_card(
                    strings.settings_section_data(),
                    theme,
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(7.0))
                                .child(render_icon(IconKind::Folder, 13.0, theme.accent))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .text_size(px(11.0))
                                        .text_color(theme.text_primary)
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .child(brain_path),
                                ),
                        )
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
                                        .flex_none(),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(theme.text_secondary)
                                        .child(watcher_status),
                                ),
                        )
                        .child(
                            div()
                                .id("settings-rebuild-btn")
                                .w_full()
                                .py(px(6.5))
                                .rounded(px(7.5))
                                .bg(theme.control_bg)
                                .border(px(0.6))
                                .border_color(theme.control_border)
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_center()
                                .gap(px(6.0))
                                .when(!is_rebuilding, |d| {
                                    d.cursor_pointer().hover(|h| h.bg(theme_copy.control_hover))
                                })
                                .when(is_rebuilding, |d| d.opacity(0.6))
                                .on_click(move |_, _, cx| {
                                    st_rebuild.update(cx, |s, cx| s.trigger_rebuild_index(cx));
                                })
                                .child(render_icon(
                                    IconKind::Rebuild,
                                    12.5,
                                    theme.text_primary,
                                ))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text_primary)
                                        .child(if is_rebuilding {
                                            strings.settings_rebuilding()
                                        } else {
                                            strings.settings_rebuild()
                                        }),
                                ),
                        ),
                ))
                // Section 3: System Behavior & Language
                .child(settings_card(
                    strings.settings_section_system(),
                    theme,
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .w_full()
                        // Language selector
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.text_primary)
                                        .child(strings.settings_language()),
                                )
                                .child(compact_segmented(
                                    "settings-language",
                                    AppLanguage::ALL,
                                    effective_lang,
                                    move |opt| opt.label_for(lang),
                                    theme,
                                    move |opt, cx| {
                                        st_lang.update(cx, |s, cx| s.set_language(opt, cx));
                                    },
                                )),
                        )
                        .child(div().w_full().h(px(1.0)).bg(theme.divider))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.text_primary)
                                        .child(strings.settings_launch_at_login()),
                                )
                                .child(render_toggle_switch(
                                    "settings-login-toggle",
                                    launch_at_login,
                                    theme,
                                    move |next, cx| {
                                        st_login
                                            .update(cx, |s, cx| s.set_launch_at_login(next, cx));
                                    },
                                )),
                        )
                        .when_some(launch_note, |col, note| {
                            col.child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme_copy.warning_text)
                                    .child(note),
                            )
                        })
                        .child(div().w_full().h(px(1.0)).bg(theme.divider))
                        .child(
                            div()
                                .id("settings-export-csv-btn")
                                .w_full()
                                .py(px(6.5))
                                .rounded(px(7.5))
                                .bg(theme.control_bg)
                                .border(px(0.6))
                                .border_color(theme.control_border)
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_center()
                                .gap(px(6.0))
                                .cursor_pointer()
                                .hover(|h| h.bg(theme_copy.control_hover))
                                .on_click(move |_, _, cx| {
                                    st_export.update(cx, |s, cx| s.trigger_export_csv(cx));
                                })
                                .child(render_icon(IconKind::Upload, 12.5, theme.text_primary))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text_primary)
                                        .child(strings.settings_export_csv()),
                                ),
                        ),
                )),
        )
        .into_any_element()
}

fn settings_card(
    title: &'static str,
    theme: &Theme,
    body: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.5))
        .w_full()
        .child(
            div()
                .pl(px(3.0))
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_secondary)
                .child(title),
        )
        .child(
            div()
                .w_full()
                .px(px(11.0))
                .py(px(8.0))
                .rounded(px(10.0))
                .bg(theme.card_bg)
                .border(px(0.8))
                .border_color(theme.card_border)
                .child(body),
        )
}

fn compact_segmented<T: Copy + PartialEq + 'static>(
    id_prefix: &'static str,
    items: &[T],
    selected: T,
    label: impl Fn(T) -> &'static str,
    theme: &Theme,
    on_select: impl Fn(T, &mut gpui::App) + Clone + 'static,
) -> impl IntoElement {
    let theme_copy = *theme;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .p(px(2.0))
        .rounded(px(7.0))
        .bg(theme.control_bg)
        .children(items.iter().copied().enumerate().map(|(idx, item)| {
            let is_sel = item == selected;
            let cb = on_select.clone();
            div()
                .id((id_prefix, idx))
                .px(px(7.5))
                .py(px(3.0))
                .rounded(px(5.5))
                .cursor_pointer()
                .when(is_sel, |d| d.bg(theme_copy.accent))
                .text_size(px(10.5))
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
                    cb(item, cx);
                })
                .child(label(item))
        }))
}
