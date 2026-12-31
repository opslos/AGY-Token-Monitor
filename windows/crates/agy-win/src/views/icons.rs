use gpui::{
    AnyElement, Bounds, Hsla, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, Pixels,
    StrokeOptions, Styled, Window, canvas, point, px,
};

/// Crisp vector icons painted via GPUI canvas + PathBuilder (zero font-glyph fallback bugs).
#[derive(Clone, Copy, Debug)]
pub enum IconKind {
    Sparkle,
    Refresh,
    CsvDoc,
    Gear,
    Power,
    Folder,
    ChevronLeft,
    ChevronUpDown,
    Upload,
    Rebuild,
    Check,
}

pub fn render_icon(kind: IconKind, size_px: f32, color: Hsla) -> AnyElement {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds: Bounds<Pixels>, (), window: &mut Window, _cx| {
            paint_icon(kind, bounds, color, window);
        },
    )
    .w(px(size_px))
    .h(px(size_px))
    .flex_none()
    .into_any_element()
}

fn stroke_builder(width: f32) -> PathBuilder {
    PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        miter_limit: 4.0,
    }))
}

fn paint_icon(kind: IconKind, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let x = f32::from(bounds.origin.x);
    let y = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    let p = |nx: f32, ny: f32| point(px(x + nx * w), px(y + ny * h));
    let sw = (w / 14.0 * 1.45).max(1.2);

    match kind {
        IconKind::Sparkle => {
            // Primary 4-point star
            let mut b = PathBuilder::fill();
            b.move_to(p(0.46, 0.08));
            b.curve_to(p(0.84, 0.46), p(0.50, 0.42));
            b.curve_to(p(0.46, 0.84), p(0.50, 0.50));
            b.curve_to(p(0.08, 0.46), p(0.42, 0.50));
            b.curve_to(p(0.46, 0.08), p(0.42, 0.42));
            b.close();
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
            // Small secondary sparkle dot top-right
            let mut s = PathBuilder::fill();
            s.move_to(p(0.82, 0.10));
            s.line_to(p(0.92, 0.20));
            s.line_to(p(0.82, 0.30));
            s.line_to(p(0.72, 0.20));
            s.close();
            if let Ok(path) = s.build() {
                window.paint_path(path, color.opacity(0.85));
            }
        }
        IconKind::Refresh => {
            let mut b = stroke_builder(sw);
            let cx_p = 0.5;
            let cy_p = 0.5;
            let r = 0.34;
            let steps = 18;
            let start_deg = -45.0f32;
            let sweep_deg = 290.0f32;
            for i in 0..=steps {
                let deg = start_deg + sweep_deg * (i as f32 / steps as f32);
                let rad = deg.to_radians();
                let pt = p(cx_p + r * rad.cos(), cy_p + r * rad.sin());
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
            // Arrow head at start (-45 deg)
            let rad = start_deg.to_radians();
            let tip = (cx_p + r * rad.cos(), cy_p + r * rad.sin());
            b.move_to(p(tip.0 - 0.18, tip.1 + 0.02));
            b.line_to(p(tip.0 + 0.02, tip.1 + 0.02));
            b.line_to(p(tip.0 + 0.02, tip.1 - 0.18));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
        IconKind::Rebuild => {
            // Double circular arrows
            let mut b = stroke_builder(sw);
            let r = 0.34;
            for offset in [0.0f32, 180.0f32] {
                let steps = 10;
                for i in 0..=steps {
                    let deg = offset - 135.0 + 125.0 * (i as f32 / steps as f32);
                    let rad = deg.to_radians();
                    let pt = p(0.5 + r * rad.cos(), 0.5 + r * rad.sin());
                    if i == 0 {
                        b.move_to(pt);
                    } else {
                        b.line_to(pt);
                    }
                }
            }
            // Top-right arrow
            b.move_to(p(0.68, 0.24));
            b.line_to(p(0.84, 0.38));
            b.line_to(p(0.84, 0.20));
            // Bottom-left arrow
            b.move_to(p(0.32, 0.76));
            b.line_to(p(0.16, 0.62));
            b.line_to(p(0.16, 0.80));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
        IconKind::CsvDoc => {
            let mut b = stroke_builder(sw);
            // Document outline with folded corner
            b.move_to(p(0.24, 0.14));
            b.line_to(p(0.60, 0.14));
            b.line_to(p(0.78, 0.32));
            b.line_to(p(0.78, 0.86));
            b.line_to(p(0.24, 0.86));
            b.close();
            // Corner fold
            b.move_to(p(0.58, 0.14));
            b.line_to(p(0.58, 0.34));
            b.line_to(p(0.78, 0.34));
            // Text lines
            b.move_to(p(0.35, 0.52));
            b.line_to(p(0.67, 0.52));
            b.move_to(p(0.35, 0.68));
            b.line_to(p(0.60, 0.68));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
        IconKind::Gear => {
            let mut b = stroke_builder(sw);
            // Outer ring
            let steps = 20;
            let r_outer = 0.27;
            for i in 0..=steps {
                let rad = (i as f32 / steps as f32) * std::f32::consts::TAU;
                let pt = p(0.5 + r_outer * rad.cos(), 0.5 + r_outer * rad.sin());
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
            // Inner hole
            let r_inner = 0.11;
            for i in 0..=14 {
                let rad = (i as f32 / 14.0) * std::f32::consts::TAU;
                let pt = p(0.5 + r_inner * rad.cos(), 0.5 + r_inner * rad.sin());
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
            // 8 teeth
            for t in 0..8 {
                let rad = (t as f32 / 8.0) * std::f32::consts::TAU;
                b.move_to(p(0.5 + 0.28 * rad.cos(), 0.5 + 0.28 * rad.sin()));
                b.line_to(p(0.5 + 0.42 * rad.cos(), 0.5 + 0.42 * rad.sin()));
            }
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
        IconKind::Power => {
            let mut b = stroke_builder(sw);
            // Vertical stem
            b.move_to(p(0.50, 0.14));
            b.line_to(p(0.50, 0.48));
            // Open bottom circle (-50 deg to +230 deg)
            let r = 0.34;
            let steps = 18;
            for i in 0..=steps {
                let deg = -50.0 + 280.0 * (i as f32 / steps as f32);
                let rad = deg.to_radians();
                let pt = p(0.5 + r * rad.cos(), 0.54 + r * rad.sin());
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
        IconKind::Folder => {
            let mut b = PathBuilder::fill();
            b.move_to(p(0.10, 0.24));
            b.line_to(p(0.42, 0.24));
            b.line_to(p(0.52, 0.34));
            b.line_to(p(0.90, 0.34));
            b.line_to(p(0.90, 0.80));
            b.line_to(p(0.10, 0.80));
            b.close();
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
        IconKind::ChevronLeft => {
            let mut b = stroke_builder(sw * 1.1);
            b.move_to(p(0.64, 0.20));
            b.line_to(p(0.34, 0.50));
            b.line_to(p(0.64, 0.80));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
        IconKind::ChevronUpDown => {
            let mut b = stroke_builder(sw * 0.95);
            b.move_to(p(0.30, 0.40));
            b.line_to(p(0.50, 0.20));
            b.line_to(p(0.70, 0.40));
            b.move_to(p(0.30, 0.62));
            b.line_to(p(0.50, 0.82));
            b.line_to(p(0.70, 0.62));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
        IconKind::Upload => {
            let mut b = stroke_builder(sw);
            // Up arrow
            b.move_to(p(0.50, 0.60));
            b.line_to(p(0.50, 0.16));
            b.move_to(p(0.32, 0.34));
            b.line_to(p(0.50, 0.16));
            b.line_to(p(0.68, 0.34));
            // Tray box
            b.move_to(p(0.18, 0.56));
            b.line_to(p(0.18, 0.84));
            b.line_to(p(0.82, 0.84));
            b.line_to(p(0.82, 0.56));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
        IconKind::Check => {
            let mut b = stroke_builder(sw * 1.1);
            b.move_to(p(0.20, 0.52));
            b.line_to(p(0.42, 0.74));
            b.line_to(p(0.80, 0.28));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
    }
}
