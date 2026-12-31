use gpui::{Hsla, WindowAppearance, rgba};

/// Font family stack for crisp Simplified Chinese + numeric rendering on Windows.
pub const UI_FONT_FAMILY: &str = "Microsoft YaHei UI";

/// Native Light & Dark theme palette matching AGY Token Monitor aesthetic.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub is_dark: bool,
    pub window_bg: Hsla,
    pub window_border: Hsla,
    pub card_bg: Hsla,
    pub card_border: Hsla,
    pub accent_card_bg: Hsla,
    pub accent_card_border: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub control_bg: Hsla,
    pub control_border: Hsla,
    pub control_hover: Hsla,
    pub divider: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub status_green: Hsla,
    pub status_green_text: Hsla,
    pub emerald_pill_bg: Hsla,
    pub emerald_pill_text: Hsla,
    pub track_bg: Hsla,
    pub tooltip_bg: Hsla,
    pub tooltip_border: Hsla,
    pub toast_bg: Hsla,
    pub toast_border: Hsla,
    pub capsule_bg: Hsla,
    pub capsule_bg_hover: Hsla,
    pub capsule_border: Hsla,
    pub switch_off_bg: Hsla,
    pub switch_on_bg: Hsla,
    pub warning_text: Hsla,
    // Chart & series colors
    pub total_start: Hsla,
    pub total_end: Hsla,
    pub cache_color: Hsla,
    pub input_color: Hsla,
    pub output_color: Hsla,
    pub grid_line: Hsla,
    pub hover_rule: Hsla,
}

impl Theme {
    pub fn from_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
        }
    }

    pub fn dark() -> Self {
        Self {
            is_dark: true,
            window_bg: rgba(0x1b1e25f7).into(),
            window_border: rgba(0xffffff1f).into(),
            card_bg: rgba(0x252933e6).into(),
            card_border: rgba(0xffffff1c).into(),
            accent_card_bg: rgba(0x1d2b44eb).into(),
            accent_card_border: rgba(0x3b82f6a8).into(),
            accent: rgba(0x2f80edff).into(),
            accent_soft: rgba(0x2f80ede6).into(),
            control_bg: rgba(0xffffff14).into(),
            control_border: rgba(0xffffff17).into(),
            control_hover: rgba(0xffffff21).into(),
            divider: rgba(0xffffff16).into(),
            text_primary: rgba(0xf3f4f6ff).into(),
            text_secondary: rgba(0x9ca3afff).into(),
            status_green: rgba(0x22c55eff).into(),
            status_green_text: rgba(0x34d399e6).into(),
            emerald_pill_bg: rgba(0x22c55e33).into(),
            emerald_pill_text: rgba(0x47e08fff).into(),
            track_bg: rgba(0xffffff1a).into(),
            tooltip_bg: rgba(0x222630fa).into(),
            tooltip_border: rgba(0xffffff26).into(),
            toast_bg: rgba(0x262b36f5).into(),
            toast_border: rgba(0xffffff24).into(),
            capsule_bg: rgba(0x1b1e25ee).into(),
            capsule_bg_hover: rgba(0x252a35f5).into(),
            capsule_border: rgba(0xffffff26).into(),
            switch_off_bg: rgba(0xffffff28).into(),
            switch_on_bg: rgba(0x2f80edff).into(),
            warning_text: rgba(0xfb923cff).into(),
            total_start: rgba(0x33c2f5ff).into(),
            total_end: rgba(0x5c70faff).into(),
            cache_color: rgba(0x29bd94ff).into(),
            input_color: rgba(0x388afaff).into(),
            output_color: rgba(0xf58f33ff).into(),
            grid_line: rgba(0xffffff1a).into(),
            hover_rule: rgba(0xffffff59).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            window_bg: rgba(0xf6f8fcf8).into(),
            window_border: rgba(0x0f172a1f).into(),
            card_bg: rgba(0xfffffff2).into(),
            card_border: rgba(0x0f172a14).into(),
            accent_card_bg: rgba(0xeef5ffff).into(),
            accent_card_border: rgba(0x2563eb78).into(),
            accent: rgba(0x1677ffff).into(),
            accent_soft: rgba(0x1677ffe6).into(),
            control_bg: rgba(0x0f172a0f).into(),
            control_border: rgba(0x0f172a16).into(),
            control_hover: rgba(0x0f172a1a).into(),
            divider: rgba(0x0f172a14).into(),
            text_primary: rgba(0x111827ff).into(),
            text_secondary: rgba(0x6b7280ff).into(),
            status_green: rgba(0x16a34aff).into(),
            status_green_text: rgba(0x15803dcc).into(),
            emerald_pill_bg: rgba(0x16a34a22).into(),
            emerald_pill_text: rgba(0x0f8f57ff).into(),
            track_bg: rgba(0x0f172a14).into(),
            tooltip_bg: rgba(0xfffffffc).into(),
            tooltip_border: rgba(0x0f172a24).into(),
            toast_bg: rgba(0xfffffff8).into(),
            toast_border: rgba(0x0f172a20).into(),
            capsule_bg: rgba(0xfffffff0).into(),
            capsule_bg_hover: rgba(0xf8fafcf7).into(),
            capsule_border: rgba(0x0f172a24).into(),
            switch_off_bg: rgba(0x0f172a24).into(),
            switch_on_bg: rgba(0x1677ffff).into(),
            warning_text: rgba(0xd97706ff).into(),
            total_start: rgba(0x1fa8e6ff).into(),
            total_end: rgba(0x4b5ef7ff).into(),
            cache_color: rgba(0x1da882ff).into(),
            input_color: rgba(0x2574f5ff).into(),
            output_color: rgba(0xee8222ff).into(),
            grid_line: rgba(0x0f172a18).into(),
            hover_rule: rgba(0x0f172a54).into(),
        }
    }

    pub fn model_bar_palette(&self, index: usize) -> (Hsla, Hsla) {
        const PALETTES: [(u32, u32); 5] = [
            (0x2ea8faff, 0x577afaff),
            (0x7a6bf5ff, 0xa861ebff),
            (0x24c299ff, 0x1a9ebdff),
            (0xf59438ff, 0xf06157ff),
            (0xe65c9eff, 0xbd57e0ff),
        ];
        let (a, b) = PALETTES[index % PALETTES.len()];
        (rgba(a).into(), rgba(b).into())
    }
}
