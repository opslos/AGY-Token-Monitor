use agy_core::{MetricMode, ModelStat, ResolvedLanguage, TimeRange, TokenFormatter, UnitMode};
use gpui::{
    AnyElement, FontWeight, IntoElement, ParentElement, Styled, div, linear_color_stop,
    linear_gradient, prelude::FluentBuilder, px, relative,
};

use crate::i18n::Strings;
use crate::theme::Theme;

pub fn render_model_breakdown(
    models: &[ModelStat],
    range: TimeRange,
    metric_mode: MetricMode,
    unit_mode: UnitMode,
    lang: ResolvedLanguage,
    theme: &Theme,
) -> AnyElement {
    let strings = Strings::of(lang);
    let mut sorted: Vec<&ModelStat> = models
        .iter()
        .filter(|m| m.value_for(metric_mode) > 0 || m.calls > 0)
        .collect();
    sorted.sort_by(|a, b| b.value_for(metric_mode).cmp(&a.value_for(metric_mode)));

    let grand_total: i64 = sorted
        .iter()
        .map(|m| m.value_for(metric_mode))
        .sum::<i64>()
        .max(1);

    let title = strings.models_title(range);

    let mut card = div()
        .flex()
        .flex_col()
        .gap(px(7.5))
        .w_full()
        .px(px(11.0))
        .py(px(8.5))
        .rounded(px(10.0))
        .bg(theme.card_bg)
        .border(px(0.8))
        .border_color(theme.card_border);

    // Header row
    card = card.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_primary)
                    .child(title),
            )
            .when(!sorted.is_empty(), |row| {
                row.child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_secondary)
                        .child(strings.models_count(sorted.len())),
                )
            }),
    );

    if sorted.is_empty() {
        card = card.child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .py(px(14.0))
                .text_size(px(11.5))
                .text_color(theme.text_secondary)
                .child(strings.models_empty()),
        );
    } else {
        card = card.child(
            div()
                .flex()
                .flex_col()
                .gap(px(7.5))
                .w_full()
                .children(sorted.into_iter().enumerate().map(|(index, stat)| {
                    let val = stat.value_for(metric_mode);
                    let ratio = (val as f64 / grand_total as f64).clamp(0.0, 1.0);
                    let pct_str = TokenFormatter::format_percent(ratio);
                    let val_str = TokenFormatter::format_localized(val, unit_mode, false, lang);
                    let (c0, c1) = theme.model_bar_palette(index);
                    let bar_bg = linear_gradient(
                        90.0,
                        linear_color_stop(c0, 0.0),
                        linear_color_stop(c1, 1.0),
                    );
                    let fill_fraction = if ratio > 0.0 {
                        (ratio as f32).max(0.02)
                    } else {
                        0.0
                    };

                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.5))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text_primary)
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .child(stat.localized_display_name(lang)),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.text_secondary)
                                        .whitespace_nowrap()
                                        .child(format!("{val_str} · {pct_str}")),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(6.0))
                                .rounded(px(99.0))
                                .bg(theme.track_bg)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(fill_fraction))
                                        .rounded(px(99.0))
                                        .bg(bar_bg),
                                ),
                        )
                })),
        );
    }

    card.into_any_element()
}
