use agy_core::{MetricMode, ResolvedLanguage, TimeRange, TokenFormatter, TokenTotals, UnitMode};
use gpui::{AnyElement, FontWeight, IntoElement, ParentElement, Styled, div, px};

use crate::i18n::Strings;
use crate::state::format_with_commas;
use crate::theme::Theme;

pub fn render_kpi_cards(
    totals: &TokenTotals,
    range: TimeRange,
    metric_mode: MetricMode,
    unit_mode: UnitMode,
    lang: ResolvedLanguage,
    theme: &Theme,
) -> AnyElement {
    let strings = Strings::of(lang);
    let total_title = strings.kpi_total_title(range, metric_mode);

    let base_total = totals.value_for(metric_mode).max(1) as f64;
    let input_share = TokenFormatter::format_percent(totals.input_tokens as f64 / base_total);
    let output_share = TokenFormatter::format_percent(totals.output_tokens as f64 / base_total);

    let total_value =
        TokenFormatter::format_localized(totals.value_for(metric_mode), unit_mode, false, lang);
    let cache_value =
        TokenFormatter::format_localized(totals.cache_read_tokens, unit_mode, false, lang);
    let input_value = TokenFormatter::format_localized(totals.input_tokens, unit_mode, false, lang);
    let output_value =
        TokenFormatter::format_localized(totals.output_tokens, unit_mode, false, lang);

    let total_sub = strings.kpi_convs_calls(
        totals.conversations,
        &format_with_commas(totals.calls),
        totals.calls,
    );
    let hit_rate_text =
        strings.kpi_hit_rate(&TokenFormatter::format_percent(totals.cache_hit_rate()));

    // Scale font slightly down for exact comma-formatted large numbers so they stay on 1 line
    let main_font_px = if total_value.len() > 11 { 14.5 } else { 18.0 };
    let sub_font_px = if input_value.len() > 11 || output_value.len() > 11 {
        14.0
    } else {
        17.0
    };

    div()
        .flex()
        .flex_col()
        .gap(px(6.5))
        .w_full()
        // Row 1: Total (Accent) + Cache Read
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(8.0))
                .w_full()
                .child(
                    kpi_card_shell(true, theme)
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_secondary)
                                .child(total_title),
                        )
                        .child(
                            div()
                                .text_size(px(main_font_px))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(total_value),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.text_secondary)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(total_sub),
                        ),
                )
                .child(
                    kpi_card_shell(false, theme)
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_secondary)
                                .child(strings.kpi_cache_read()),
                        )
                        .child(
                            div()
                                .text_size(px(main_font_px))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if metric_mode == MetricMode::NetOnly {
                                    theme.text_secondary
                                } else {
                                    theme.text_primary
                                })
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(cache_value),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .px(px(6.5))
                                        .py(px(1.5))
                                        .rounded(px(99.0))
                                        .bg(theme.emerald_pill_bg)
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.emerald_pill_text)
                                        .whitespace_nowrap()
                                        .child(hit_rate_text),
                                ),
                        ),
                ),
        )
        // Row 2: New Input + Model Output
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(8.0))
                .w_full()
                .child(
                    kpi_card_shell(false, theme)
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_secondary)
                                .child(strings.kpi_new_input()),
                        )
                        .child(
                            div()
                                .text_size(px(sub_font_px))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(input_value),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.text_secondary)
                                .whitespace_nowrap()
                                .child(strings.kpi_share(&input_share)),
                        ),
                )
                .child(
                    kpi_card_shell(false, theme)
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_secondary)
                                .child(strings.kpi_model_output()),
                        )
                        .child(
                            div()
                                .text_size(px(sub_font_px))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_primary)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(output_value),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.text_secondary)
                                .whitespace_nowrap()
                                .child(strings.kpi_share(&output_share)),
                        ),
                ),
        )
        .into_any_element()
}

fn kpi_card_shell(is_accent: bool, theme: &Theme) -> gpui::Div {
    div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(2.5))
        .px(px(10.5))
        .py(px(6.5))
        .rounded(px(10.0))
        .bg(if is_accent {
            theme.accent_card_bg
        } else {
            theme.card_bg
        })
        .border(px(if is_accent { 1.15 } else { 0.8 }))
        .border_color(if is_accent {
            theme.accent_card_border
        } else {
            theme.card_border
        })
}
