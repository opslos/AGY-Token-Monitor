use gpui::{
    BoxShadow, Context, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Point, Render, Styled, Subscription, Window,
    div, point, px, size,
};

use crate::state::AppState;
use crate::theme::{Theme, UI_FONT_FAMILY};
use crate::views::icons::{IconKind, render_icon};

pub const CAPSULE_HEIGHT: f32 = 32.0;

pub struct CapsuleView {
    state: Entity<AppState>,
    press_origin: Option<Point<Pixels>>,
    drag_started: bool,
    last_width: f32,
    _subscriptions: Vec<Subscription>,
}

impl CapsuleView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial_width = state.read(cx).desired_capsule_width();
        let state_for_bounds = state.clone();

        let sub_state = cx.observe(&state, |this, state, cx| {
            let _ = state;
            let _ = this;
            cx.notify();
        });

        let sub_appearance = cx.observe_window_appearance(window, |_this, window, cx| {
            window.refresh();
            cx.notify();
        });

        let sub_bounds = cx.observe_window_bounds(window, move |this, window, cx| {
            // Persist new position after a user drag completes
            let bounds = window.bounds();
            let x = f32::from(bounds.origin.x);
            let y = f32::from(bounds.origin.y);
            if this.drag_started {
                this.drag_started = false;
                this.press_origin = None;
            }
            state_for_bounds.update(cx, |s, cx| {
                s.notify_capsule_moved(x, y, cx);
            });
        });

        Self {
            state,
            press_origin: None,
            drag_started: false,
            last_width: initial_width,
            _subscriptions: vec![sub_state, sub_appearance, sub_bounds],
        }
    }
}

impl Render for CapsuleView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::from_appearance(window.appearance());
        let (text, target_width) = {
            let s = self.state.read(cx);
            (s.capsule_text(), s.desired_capsule_width())
        };

        if (target_width - self.last_width).abs() >= 3.0 {
            self.last_width = target_width;
            window.resize(size(px(target_width), px(CAPSULE_HEIGHT)));
        }

        let state_for_click = self.state.clone();
        let state_for_rclick = self.state.clone();

        div()
            .id("floating-capsule-root")
            .size_full()
            .p(px(1.0))
            .font_family(UI_FONT_FAMILY)
            .child(
                div()
                    .id("floating-capsule-pill")
                    .size_full()
                    .px(px(10.0))
                    .rounded(px(99.0))
                    .bg(theme.capsule_bg)
                    .hover(|d| d.bg(theme.capsule_bg_hover))
                    .border(px(0.9))
                    .border_color(theme.capsule_border)
                    .shadow(vec![BoxShadow {
                        color: gpui::black().opacity(if theme.is_dark { 0.36 } else { 0.14 }),
                        offset: point(px(0.0), px(2.0)),
                        blur_radius: px(6.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .gap(px(5.5))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, _window, _cx| {
                            this.press_origin = Some(event.position);
                            this.drag_started = false;
                        }),
                    )
                    .on_mouse_move(cx.listener(
                        |this, event: &gpui::MouseMoveEvent, window, _cx| {
                            if let Some(origin) = this.press_origin {
                                if event.dragging() && !this.drag_started {
                                    let dx = f32::from(event.position.x - origin.x);
                                    let dy = f32::from(event.position.y - origin.y);
                                    if (dx * dx + dy * dy).sqrt() >= 4.0 {
                                        this.drag_started = true;
                                        this.press_origin = None;
                                        window.start_window_move();
                                    }
                                }
                            }
                        },
                    ))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |this, _event, window, cx| {
                            let was_drag = this.drag_started;
                            let had_press = this.press_origin.is_some();
                            this.press_origin = None;
                            this.drag_started = false;
                            if had_press && !was_drag {
                                state_for_click.update(cx, |s, cx| {
                                    s.notify_capsule_clicked(window, cx);
                                });
                            }
                        }),
                    )
                    .on_mouse_down(MouseButton::Right, move |_event, window, cx| {
                        state_for_rclick.update(cx, |s, cx| {
                            s.notify_capsule_open_settings(window, cx);
                        });
                    })
                    .child(render_icon(IconKind::Sparkle, 13.0, theme.total_start))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .whitespace_nowrap()
                            .child(text),
                    ),
            )
    }
}
