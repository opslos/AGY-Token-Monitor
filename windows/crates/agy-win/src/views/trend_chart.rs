use std::cell::Cell;
use std::rc::Rc;

use agy_core::{
    ChartMode, MetricMode, ResolvedLanguage, TokenFormatter, TrendPoint, UnitMode, UsageSnapshot,
};
use gpui::{
    AnyElement, Bounds, BoxShadow, Context, Entity, FontWeight, Hsla, InteractiveElement,
    IntoElement, LineCap, LineJoin, ParentElement, PathBuilder, PathStyle, Pixels, Point,
    StatefulInteractiveElement, StrokeOptions, Styled, Window, canvas, div, linear_color_stop,
    linear_gradient, point, prelude::FluentBuilder, px, white,
};

use crate::i18n::Strings;
use crate::state::AppState;
use crate::theme::Theme;

const CHART_HEIGHT: f32 = 108.0;
const Y_AXIS_WIDTH: f32 = 44.0;
const X_AXIS_HEIGHT: f32 = 17.0;
const PLOT_TOP_PAD: f32 = 7.0;
const PLOT_RIGHT_PAD: f32 = 10.0;
const PLOT_BOTTOM_PAD: f32 = 3.0;

#[allow(clippy::too_many_arguments)]
pub fn render_trend_chart<V: 'static>(
    snapshot: &UsageSnapshot,
    metric_mode: MetricMode,
    unit_mode: UnitMode,
    chart_mode: ChartMode,
    hovered_index: Option<usize>,
    lang: ResolvedLanguage,
    state: &Entity<AppState>,
    plot_bounds_slot: Rc<Cell<Bounds<Pixels>>>,
    theme: &Theme,
    _cx: &mut Context<V>,
) -> AnyElement {
    let strings = Strings::of(lang);
    let title = strings.trend_title(snapshot.range, &snapshot.today_end_hour_label);

    let state_for_toggle = state.clone();
    let theme_copy = *theme;

    let mut card = div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .w_full()
        .px(px(11.0))
        .py(px(7.5))
        .rounded(px(10.0))
        .bg(theme.card_bg)
        .border(px(0.8))
        .border_color(theme.card_border);

    // Header row: title + Total/Breakdown segmented toggle
    card = card.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_primary)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.0))
                    .p(px(2.0))
                    .rounded(px(7.0))
                    .bg(theme.control_bg)
                    .children(ChartMode::ALL.iter().copied().map(|mode| {
                        let is_selected = chart_mode == mode;
                        let st = state_for_toggle.clone();
                        div()
                            .id(match mode {
                                ChartMode::Total => "chart-mode-total",
                                ChartMode::Breakdown => "chart-mode-breakdown",
                            })
                            .px(px(8.0))
                            .py(px(2.5))
                            .rounded(px(5.5))
                            .cursor_pointer()
                            .when(is_selected, |d| d.bg(theme_copy.accent))
                            .text_size(px(10.5))
                            .font_weight(if is_selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_selected {
                                white()
                            } else {
                                theme_copy.text_secondary
                            })
                            .on_click(move |_, _, cx| {
                                st.update(cx, |s, cx| s.set_chart_mode(mode, cx));
                            })
                            .child(mode.label_for(lang))
                    })),
            ),
    );

    // Breakdown legend
    if chart_mode == ChartMode::Breakdown {
        card = card.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .child(legend_item(theme.cache_color, strings.chart_legend_cache(), theme))
                .child(legend_item(theme.input_color, strings.chart_legend_input(), theme))
                .child(legend_item(theme.output_color, strings.chart_legend_output(), theme)),
        );
    }

    if snapshot.trend.is_empty() {
        card = card.child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .h(px(CHART_HEIGHT))
                .text_size(px(11.5))
                .text_color(theme.text_secondary)
                .child(strings.chart_empty()),
        );
        return card.into_any_element();
    }

    let points = snapshot.trend.clone();
    let max_raw = compute_max_value(&points, chart_mode, metric_mode);
    let y_max = nice_axis_max(max_raw);
    let y_ticks = [y_max, (y_max * 2.0 / 3.0), (y_max / 3.0), 0.0];
    let x_tick_indices = compute_x_tick_indices(points.len());

    let points_for_paint = points.clone();
    let bounds_for_prepaint = plot_bounds_slot.clone();
    let bounds_for_move = plot_bounds_slot.clone();
    let state_for_move = state.clone();
    let state_for_hover = state.clone();
    let point_count = points.len();
    let hovered_point = hovered_index.and_then(|i| points.get(i).cloned());

    // Compute approximate tooltip left offset using stored plot bounds
    let current_plot_bounds = plot_bounds_slot.get();
    let plot_w_est = f32::from(current_plot_bounds.size.width).max(310.0);

    let plot_height = CHART_HEIGHT - X_AXIS_HEIGHT;

    let chart_body = div()
        .id("trend-chart-interactive")
        .relative()
        .w_full()
        .h(px(CHART_HEIGHT))
        .flex()
        .flex_col()
        .on_mouse_move(move |event, _window, cx| {
            let bounds = bounds_for_move.get();
            let plot_left = f32::from(bounds.origin.x);
            let plot_w = f32::from(bounds.size.width);
            if plot_w <= 1.0 || point_count == 0 {
                return;
            }
            let mouse_x = f32::from(event.position.x);
            let rel_x = mouse_x - plot_left;
            let new_idx = if rel_x < -8.0 || rel_x > plot_w + 8.0 {
                None
            } else if point_count == 1 {
                Some(0)
            } else {
                let t = (rel_x / plot_w).clamp(0.0, 1.0);
                let idx = (t * (point_count - 1) as f32).round() as usize;
                Some(idx.min(point_count - 1))
            };

            state_for_move.update(cx, |s, cx| {
                if s.hovered_trend_index != new_idx {
                    s.hovered_trend_index = new_idx;
                    cx.notify();
                }
            });
        })
        .on_hover(move |is_hovered, _window, cx| {
            if !*is_hovered {
                state_for_hover.update(cx, |s, cx| {
                    if s.hovered_trend_index.is_some() {
                        s.hovered_trend_index = None;
                        cx.notify();
                    }
                });
            }
        })
        // Upper section: Y axis + Canvas plot
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .h(px(plot_height))
                // Y axis tick labels
                .child(
                    div()
                        .w(px(Y_AXIS_WIDTH))
                        .h_full()
                        .pt(px(PLOT_TOP_PAD - 5.0))
                        .pb(px(PLOT_BOTTOM_PAD))
                        .pr(px(6.0))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .items_end()
                        .children(y_ticks.into_iter().map(|val| {
                            let label = TokenFormatter::format_localized(
                                val.round() as i64,
                                unit_mode,
                                true,
                                lang,
                            );
                            div()
                                .text_size(px(9.0))
                                .text_color(theme_copy.text_secondary)
                                .whitespace_nowrap()
                                .child(label)
                        })),
                )
                // Plot canvas
                .child(
                    canvas(
                        move |bounds, _window, _cx| {
                            let inner = Bounds {
                                origin: point(
                                    bounds.origin.x,
                                    bounds.origin.y + px(PLOT_TOP_PAD),
                                ),
                                size: gpui::size(
                                    (bounds.size.width - px(PLOT_RIGHT_PAD)).max(px(1.0)),
                                    (bounds.size.height - px(PLOT_TOP_PAD + PLOT_BOTTOM_PAD))
                                        .max(px(1.0)),
                                ),
                            };
                            bounds_for_prepaint.set(inner);
                            inner
                        },
                        move |_outer, plot: Bounds<Pixels>, window: &mut Window, _cx| {
                            paint_trend_plot(
                                plot,
                                &points_for_paint,
                                y_max,
                                chart_mode,
                                metric_mode,
                                hovered_index,
                                &theme_copy,
                                window,
                            );
                        },
                    )
                    .flex_1()
                    .h_full(),
                ),
        )
        // Lower section: X axis labels
        .child(
            div()
                .w_full()
                .h(px(X_AXIS_HEIGHT))
                .pl(px(Y_AXIS_WIDTH))
                .pr(px(PLOT_RIGHT_PAD))
                .pt(px(3.0))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .children(x_tick_indices.into_iter().map(|idx| {
                    let lbl = points
                        .get(idx)
                        .map(|p| p.label.clone())
                        .unwrap_or_default();
                    div()
                        .text_size(px(9.5))
                        .text_color(theme_copy.text_secondary)
                        .whitespace_nowrap()
                        .child(lbl)
                })),
        )
        // Hover tooltip card overlay
        .when_some(
            hovered_index.zip(hovered_point),
            |container, (idx, pt)| {
                let tooltip_w = 176.0f32;
                let frac = if point_count <= 1 {
                    0.5
                } else {
                    idx as f32 / (point_count - 1) as f32
                };
                let point_x_in_container = Y_AXIS_WIDTH + frac * plot_w_est;
                let total_w = Y_AXIS_WIDTH + plot_w_est + PLOT_RIGHT_PAD;
                // Place tooltip to the left if pointer is on right half, otherwise to the right
                let raw_left = if frac > 0.52 {
                    point_x_in_container - tooltip_w - 10.0
                } else {
                    point_x_in_container + 10.0
                };
                let clamped_left = raw_left.clamp(4.0, (total_w - tooltip_w - 4.0).max(4.0));

                container.child(
                    div()
                        .absolute()
                        .top(px(6.0))
                        .left(px(clamped_left))
                        .w(px(tooltip_w))
                        .px(px(9.0))
                        .py(px(7.0))
                        .rounded(px(8.0))
                        .bg(theme_copy.tooltip_bg)
                        .border(px(0.8))
                        .border_color(theme_copy.tooltip_border)
                        .shadow(vec![
                            BoxShadow {
                                color: gpui::black()
                                    .opacity(if theme_copy.is_dark { 0.42 } else { 0.14 }),
                                offset: point(px(0.0), px(3.0)),
                                blur_radius: px(10.0),
                                spread_radius: px(0.0),
                                inset: false,
                            },
                        ])
                        .flex()
                        .flex_col()
                        .gap(px(3.5))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme_copy.text_primary)
                                        .child(pt.label.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(theme_copy.text_secondary)
                                        .child(strings.chart_tooltip_calls(pt.calls)),
                                ),
                        )
                        .child(div().w_full().h(px(1.0)).bg(theme_copy.divider))
                        .child(tooltip_row(
                            theme_copy.total_start,
                            strings.chart_tooltip_primary(metric_mode),
                            TokenFormatter::format_localized(
                                pt.value_for(metric_mode),
                                unit_mode,
                                true,
                                lang,
                            ),
                            true,
                            &theme_copy,
                        ))
                        .child(tooltip_row(
                            theme_copy.cache_color,
                            strings.chart_legend_cache(),
                            TokenFormatter::format_localized(
                                pt.cache_read_tokens,
                                unit_mode,
                                true,
                                lang,
                            ),
                            false,
                            &theme_copy,
                        ))
                        .child(tooltip_row(
                            theme_copy.input_color,
                            strings.chart_legend_input(),
                            TokenFormatter::format_localized(
                                pt.input_tokens,
                                unit_mode,
                                true,
                                lang,
                            ),
                            false,
                            &theme_copy,
                        ))
                        .child(tooltip_row(
                            theme_copy.output_color,
                            strings.chart_legend_output(),
                            TokenFormatter::format_localized(
                                pt.output_tokens,
                                unit_mode,
                                true,
                                lang,
                            ),
                            false,
                            &theme_copy,
                        )),
                )
            },
        );

    card = card.child(chart_body);
    card.into_any_element()
}

fn legend_item(color: Hsla, label: &'static str, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .child(div().w(px(6.0)).h(px(6.0)).rounded(px(99.0)).bg(color))
        .child(
            div()
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_secondary)
                .child(label),
        )
}

fn tooltip_row(
    dot_color: Hsla,
    title: &'static str,
    value: String,
    bold: bool,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(5.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .child(div().w(px(5.5)).h(px(5.5)).rounded(px(99.0)).bg(dot_color))
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_weight(if bold {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if bold {
                            theme.text_primary
                        } else {
                            theme.text_secondary
                        })
                        .child(title),
                ),
        )
        .child(
            div()
                .text_size(px(10.0))
                .font_weight(if bold {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(theme.text_primary)
                .whitespace_nowrap()
                .child(value),
        )
}

fn compute_max_value(points: &[TrendPoint], chart_mode: ChartMode, metric_mode: MetricMode) -> f64 {
    let mut max_v = 0i64;
    for p in points {
        match chart_mode {
            ChartMode::Total => {
                max_v = max_v.max(p.value_for(metric_mode));
            }
            ChartMode::Breakdown => {
                max_v = max_v
                    .max(p.cache_read_tokens)
                    .max(p.input_tokens)
                    .max(p.output_tokens);
            }
        }
    }
    max_v as f64
}

fn nice_axis_max(raw: f64) -> f64 {
    if raw <= 0.0 {
        return 1000.0;
    }
    let exp = raw.log10().floor();
    let mag = 10.0f64.powf(exp);
    let norm = raw / mag;
    let nice = if norm <= 1.2 {
        1.2
    } else if norm <= 1.5 {
        1.5
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 2.5 {
        2.5
    } else if norm <= 3.0 {
        3.0
    } else if norm <= 4.0 {
        4.0
    } else if norm <= 5.0 {
        5.0
    } else if norm <= 6.0 {
        6.0
    } else if norm <= 8.0 {
        8.0
    } else {
        10.0
    };
    nice * mag
}

fn compute_x_tick_indices(count: usize) -> Vec<usize> {
    if count == 0 {
        return vec![];
    }
    if count <= 7 {
        return (0..count).collect();
    }
    let max_ticks = 5usize;
    let step = ((count - 1) as f64 / max_ticks as f64).ceil().max(1.0) as usize;
    let mut indices: Vec<usize> = (0..(count - 1)).step_by(step).collect();
    if let Some(&last) = indices.last() {
        if (count - 1) - last < (step / 2).max(1) {
            if let Some(slot) = indices.last_mut() {
                *slot = count - 1;
            }
        } else {
            indices.push(count - 1);
        }
    } else {
        indices.push(count - 1);
    }
    indices
}

#[allow(clippy::too_many_arguments)]
fn paint_trend_plot(
    plot: Bounds<Pixels>,
    points: &[TrendPoint],
    y_max: f64,
    chart_mode: ChartMode,
    metric_mode: MetricMode,
    hovered_index: Option<usize>,
    theme: &Theme,
    window: &mut Window,
) {
    let x0 = f32::from(plot.origin.x);
    let y0 = f32::from(plot.origin.y);
    let w = f32::from(plot.size.width).max(1.0);
    let h = f32::from(plot.size.height).max(1.0);
    let bottom = y0 + h;

    // 1. Paint 4 dashed horizontal gridlines
    for step in 0..4 {
        let gy = y0 + h * (step as f32 / 3.0);
        let mut grid = PathBuilder::stroke(px(0.6)).dash_array(&[px(2.5), px(3.0)]);
        grid.move_to(point(px(x0), px(gy)));
        grid.line_to(point(px(x0 + w), px(gy)));
        if let Ok(path) = grid.build() {
            window.paint_path(path, theme.grid_line);
        }
    }

    let map_point = |idx: usize, value: i64| -> Point<Pixels> {
        let frac_x = if points.len() <= 1 {
            0.5
        } else {
            idx as f32 / (points.len() - 1) as f32
        };
        let frac_y = (value.max(0) as f64 / y_max.max(1.0)).clamp(0.0, 1.0) as f32;
        point(px(x0 + frac_x * w), px(bottom - frac_y * h))
    };

    // 2. Paint series
    match chart_mode {
        ChartMode::Total => {
            let coords: Vec<Point<Pixels>> = points
                .iter()
                .enumerate()
                .map(|(i, p)| map_point(i, p.value_for(metric_mode)))
                .collect();

            if coords.len() == 1 {
                paint_circle(coords[0], 4.5, theme.total_start, window);
            } else if coords.len() >= 2 {
                // Smooth area fill with vertical gradient
                if let Some(area_path) = build_smooth_area(&coords, y0, bottom) {
                    let top_alpha = if theme.is_dark { 0.34 } else { 0.24 };
                    let fill_bg = linear_gradient(
                        180.0,
                        linear_color_stop(theme.total_start.opacity(top_alpha), 0.0),
                        linear_color_stop(theme.total_end.opacity(0.02), 1.0),
                    );
                    window.paint_path(area_path, fill_bg);
                }
                // Smooth gradient line stroke
                if let Some(line_path) = build_smooth_line(&coords, 2.2, y0, bottom) {
                    let stroke_bg = linear_gradient(
                        90.0,
                        linear_color_stop(theme.total_start, 0.0),
                        linear_color_stop(theme.total_end, 1.0),
                    );
                    window.paint_path(line_path, stroke_bg);
                }
            }
        }
        ChartMode::Breakdown => {
            let series: [(Vec<Point<Pixels>>, Hsla); 3] = [
                (
                    points
                        .iter()
                        .enumerate()
                        .map(|(i, p)| map_point(i, p.cache_read_tokens))
                        .collect(),
                    theme.cache_color,
                ),
                (
                    points
                        .iter()
                        .enumerate()
                        .map(|(i, p)| map_point(i, p.input_tokens))
                        .collect(),
                    theme.input_color,
                ),
                (
                    points
                        .iter()
                        .enumerate()
                        .map(|(i, p)| map_point(i, p.output_tokens))
                        .collect(),
                    theme.output_color,
                ),
            ];

            for (coords, color) in series {
                if coords.len() == 1 {
                    paint_circle(coords[0], 4.0, color, window);
                } else if coords.len() >= 2 {
                    if let Some(line_path) = build_smooth_line(&coords, 1.9, y0, bottom) {
                        window.paint_path(line_path, color);
                    }
                }
            }
        }
    }

    // 3. Paint hover vertical dashed rule & highlighted dots
    if let Some(idx) = hovered_index {
        if let Some(pt) = points.get(idx) {
            let anchor = map_point(idx, pt.value_for(metric_mode));
            let mut rule = PathBuilder::stroke(px(1.0)).dash_array(&[px(3.0), px(3.0)]);
            rule.move_to(point(anchor.x, px(y0)));
            rule.line_to(point(anchor.x, px(bottom)));
            if let Ok(path) = rule.build() {
                window.paint_path(path, theme.hover_rule);
            }

            match chart_mode {
                ChartMode::Total => {
                    paint_circle(anchor, 5.0, white(), window);
                    paint_circle(anchor, 3.2, theme.total_start, window);
                }
                ChartMode::Breakdown => {
                    let c_pt = map_point(idx, pt.cache_read_tokens);
                    let i_pt = map_point(idx, pt.input_tokens);
                    let o_pt = map_point(idx, pt.output_tokens);
                    paint_circle(c_pt, 4.2, white(), window);
                    paint_circle(c_pt, 3.0, theme.cache_color, window);
                    paint_circle(i_pt, 4.2, white(), window);
                    paint_circle(i_pt, 3.0, theme.input_color, window);
                    paint_circle(o_pt, 4.2, white(), window);
                    paint_circle(o_pt, 3.0, theme.output_color, window);
                }
            }
        }
    }
}

/// Convert Catmull-Rom points to clamped cubic Bezier segments (zero baseline undershoot).
fn append_catmull_rom_segments(
    builder: &mut PathBuilder,
    pts: &[Point<Pixels>],
    min_y: f32,
    max_y: f32,
) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    builder.move_to(pts[0]);
    for i in 0..(n - 1) {
        let p0 = if i == 0 { pts[0] } else { pts[i - 1] };
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = if i + 2 < n { pts[i + 2] } else { pts[n - 1] };

        let x0 = f32::from(p0.x);
        let y0 = f32::from(p0.y);
        let x1 = f32::from(p1.x);
        let y1 = f32::from(p1.y);
        let x2 = f32::from(p2.x);
        let y2 = f32::from(p2.y);
        let x3 = f32::from(p3.x);
        let y3 = f32::from(p3.y);

        // Standard Catmull-Rom to cubic Bezier conversion with tension 1/6
        let c1x = (x1 + (x2 - x0) / 6.0).clamp(x1, x2);
        let c1y = (y1 + (y2 - y0) / 6.0).clamp(min_y, max_y);
        let c2x = (x2 - (x3 - x1) / 6.0).clamp(x1, x2);
        let c2y = (y2 - (y3 - y1) / 6.0).clamp(min_y, max_y);

        builder.cubic_bezier_to(
            p2,
            point(px(c1x), px(c1y)),
            point(px(c2x), px(c2y)),
        );
    }
}

fn build_smooth_line(
    pts: &[Point<Pixels>],
    width: f32,
    min_y: f32,
    max_y: f32,
) -> Option<gpui::Path> {
    let mut b = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        miter_limit: 4.0,
    }));
    append_catmull_rom_segments(&mut b, pts, min_y, max_y);
    b.build().ok()
}

fn build_smooth_area(pts: &[Point<Pixels>], min_y: f32, bottom: f32) -> Option<gpui::Path> {
    if pts.len() < 2 {
        return None;
    }
    let mut b = PathBuilder::fill();
    append_catmull_rom_segments(&mut b, pts, min_y, bottom);
    b.line_to(point(pts[pts.len() - 1].x, px(bottom)));
    b.line_to(point(pts[0].x, px(bottom)));
    b.close();
    b.build().ok()
}

fn paint_circle(center: Point<Pixels>, radius: f32, color: Hsla, window: &mut Window) {
    let cx = f32::from(center.x);
    let cy = f32::from(center.y);
    let mut b = PathBuilder::fill();
    let steps = 16;
    for i in 0..steps {
        let angle = (i as f32 / steps as f32) * std::f32::consts::TAU;
        let pt = point(px(cx + radius * angle.cos()), px(cy + radius * angle.sin()));
        if i == 0 {
            b.move_to(pt);
        } else {
            b.line_to(pt);
        }
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}
