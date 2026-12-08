use gpui::{App, BoxShadow, FontFeatures, FontWeight, Hsla, Pixels, Rgba, Styled, Window, point, px};
use gpui_component::{ActiveTheme, Theme, ThemeMode as ComponentMode};
use rust_remote_core::model::ThemeMode;
use std::sync::{Arc, OnceLock};

pub const UI_FONT: &str = "Segoe UI Variable Text";
pub const MONO_FONT: &str = "Cascadia Mono";
pub const FW_STRONG: FontWeight = FontWeight::SEMIBOLD;

// Font size scale
pub const FS_11: Pixels = px(11.);
pub const FS_12: Pixels = px(12.);
pub const FS_13: Pixels = px(13.);
pub const FS_14: Pixels = px(14.);

// Radii (outer - padding = inner)
pub const R_4: Pixels = px(4.);
pub const R_6: Pixels = px(6.);
pub const R_8: Pixels = px(8.);
pub const R_12: Pixels = px(12.);

// Layout & control heights (aligned to Arke Standard density)
pub const H_BAR: Pixels = px(40.);
pub const H_SEARCH: Pixels = px(28.);
pub const H_PAPER_HEAD: Pixels = px(40.);
pub const H_HEADER: Pixels = px(28.);
pub const H_ROW: Pixels = px(32.);
pub const H_SIDE_ROW: Pixels = px(30.);
pub const H_STATUS: Pixels = px(28.);
pub const H_CTL_SM: Pixels = px(26.);

pub const SIDEBAR_W: Pixels = px(212.);
pub const PAPER_GAP: Pixels = px(4.);
pub const DIALOG_W: Pixels = px(420.);
pub const DIALOG_W_WIDE: Pixels = px(520.);
pub const ICON_EMPTY: Pixels = px(32.);

pub fn ui_font_features() -> FontFeatures {
    static FEATURES: OnceLock<FontFeatures> = OnceLock::new();
    FEATURES
        .get_or_init(|| FontFeatures(Arc::new(vec![("tnum".to_owned(), 1)])))
        .clone()
}

pub trait UiFont: Styled + Sized {
    fn ui_font(mut self) -> Self {
        let style = self.text_style().get_or_insert_default();
        style.font_family = Some(UI_FONT.into());
        style.font_features = Some(ui_font_features());
        self
    }
}

impl<T: Styled> UiFont for T {}

struct Palette {
    ground: u32,
    surface: u32,
    card: u32,
    overlay: u32,
    ink: u32,
    signal: u32,
    signal_hover: u32,
    signal_active: u32,
    on_signal: u32,
    danger: u32,
    danger_hover: u32,
    danger_active: u32,
    on_danger: u32,
    danger_surface: u32,
    veil: u32,
    a_veil: f32,
    a_muted: f32,
    a_subtle: f32,
    a_line: f32,
    a_line_strong: f32,
    a_wash: f32,
    a_wash_strong: f32,
    a_signal_wash: f32,
    a_signal_wash_hover: f32,
    a_signal_line: f32,
}

const LIGHT: Palette = Palette {
    ground: 0xf3f3f3,
    surface: 0xfbfbfb,
    card: 0xf6f6f6,
    overlay: 0xffffff,
    ink: 0x1b1b1b,
    signal: 0xc2410c,
    signal_hover: 0xa6350a,
    signal_active: 0x8f2d08,
    on_signal: 0xffffff,
    danger: 0xc4314b,
    danger_hover: 0xac2840,
    danger_active: 0x942136,
    on_danger: 0xffffff,
    danger_surface: 0xfde7e9,
    veil: 0x141414,
    a_veil: 0.35,
    a_muted: 0.72,
    a_subtle: 0.56,
    a_line: 0.08,
    a_line_strong: 0.20,
    a_wash: 0.045,
    a_wash_strong: 0.08,
    a_signal_wash: 0.12,
    a_signal_wash_hover: 0.16,
    a_signal_line: 0.50,
};

const DARK: Palette = Palette {
    ground: 0x101012,
    surface: 0x18191b,
    card: 0x1d1e21,
    overlay: 0x222326,
    ink: 0xcdd0d5,
    signal: 0xfb923c,
    signal_hover: 0xfda55c,
    signal_active: 0xf97316,
    on_signal: 0x1a0f0a,
    danger: 0xf07a8c,
    danger_hover: 0xf491a0,
    danger_active: 0xe66075,
    on_danger: 0x1a0b0e,
    danger_surface: 0x331e20,
    veil: 0x000000,
    a_veil: 0.55,
    a_muted: 0.74,
    a_subtle: 0.54,
    a_line: 0.08,
    a_line_strong: 0.16,
    a_wash: 0.045,
    a_wash_strong: 0.08,
    a_signal_wash: 0.10,
    a_signal_wash_hover: 0.14,
    a_signal_line: 0.50,
};

#[inline]
fn rgba(hex: u32, a: f32) -> Hsla {
    Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.,
        g: ((hex >> 8) & 0xff) as f32 / 255.,
        b: (hex & 0xff) as f32 / 255.,
        a,
    }
    .into()
}

#[derive(Clone, Copy)]
pub struct Tokens {
    pub is_dark: bool,
    pub frame: Hsla,
    pub paper: Hsla,
    pub card: Hsla,
    pub overlay: Hsla,
    pub veil: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_subtle: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub wash: Hsla,
    pub wash_strong: Hsla,
    pub signal: Hsla,
    pub signal_hover: Hsla,
    pub signal_active: Hsla,
    pub on_signal: Hsla,
    pub signal_wash: Hsla,
    pub signal_wash_hover: Hsla,
    pub signal_line: Hsla,
    pub danger: Hsla,
    pub danger_hover: Hsla,
    pub danger_active: Hsla,
    pub on_danger: Hsla,
    pub danger_surface: Hsla,
}

impl Tokens {
    fn from_dark(is_dark: bool) -> Self {
        let p = if is_dark { &DARK } else { &LIGHT };
        Self {
            is_dark,
            frame: rgba(p.ground, 1.),
            paper: rgba(p.surface, 1.),
            card: rgba(p.card, 1.),
            overlay: rgba(p.overlay, 1.),
            veil: rgba(p.veil, p.a_veil),
            text: rgba(p.ink, 1.),
            text_muted: rgba(p.ink, p.a_muted),
            text_subtle: rgba(p.ink, p.a_subtle),
            line: rgba(p.ink, p.a_line),
            line_strong: rgba(p.ink, p.a_line_strong),
            wash: rgba(p.ink, p.a_wash),
            wash_strong: rgba(p.ink, p.a_wash_strong),
            signal: rgba(p.signal, 1.),
            signal_hover: rgba(p.signal_hover, 1.),
            signal_active: rgba(p.signal_active, 1.),
            on_signal: rgba(p.on_signal, 1.),
            signal_wash: rgba(p.signal, p.a_signal_wash),
            signal_wash_hover: rgba(p.signal, p.a_signal_wash_hover),
            signal_line: rgba(p.signal, p.a_signal_line),
            danger: rgba(p.danger, 1.),
            danger_hover: rgba(p.danger_hover, 1.),
            danger_active: rgba(p.danger_active, 1.),
            on_danger: rgba(p.on_danger, 1.),
            danger_surface: rgba(p.danger_surface, 1.),
        }
    }

    #[inline]
    pub fn of(cx: &App) -> Self {
        Self::from_dark(cx.theme().is_dark())
    }
}

/// Arke-style raised paper elevation (`elev_2`):
/// Outer 1px hairline shadow (no layout border) + wide soft ambient drop shadow.
pub fn elev_paper(t: Tokens) -> Vec<BoxShadow> {
    let drop = BoxShadow {
        color: rgba(
            if t.is_dark { 0x000000 } else { 0x141414 },
            if t.is_dark { 0.35 } else { 0.08 },
        ),
        offset: point(px(0.), px(6.)),
        blur_radius: px(20.),
        spread_radius: px(0.),
    };
    if t.is_dark {
        vec![
            BoxShadow {
                color: rgba(0x000000, 0.55),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
            },
            drop,
        ]
    } else {
        vec![
            BoxShadow {
                color: t.line,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
            },
            drop,
        ]
    }
}

pub fn elev_thumb(t: Tokens) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: t.line,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
        },
        BoxShadow {
            color: rgba(
                if t.is_dark { 0x000000 } else { 0x141414 },
                if t.is_dark { 0.30 } else { 0.08 },
            ),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
        },
    ]
}

pub fn elev_float(t: Tokens) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: rgba(
                if t.is_dark { 0x000000 } else { 0x141414 },
                if t.is_dark { 0.22 } else { 0.14 },
            ),
            offset: point(px(0.), px(0.)),
            blur_radius: px(1.5),
            spread_radius: px(0.),
        },
        BoxShadow {
            color: rgba(
                if t.is_dark { 0x000000 } else { 0x141414 },
                if t.is_dark { 0.24 } else { 0.08 },
            ),
            offset: point(px(0.), px(3.)),
            blur_radius: px(8.),
            spread_radius: px(0.),
        },
    ]
}

pub fn type_card_heading<E: Styled>(el: E, t: Tokens) -> E {
    el.text_size(FS_13)
        .font_weight(FW_STRONG)
        .text_color(t.text_muted)
}

pub fn type_panel_label<E: Styled>(el: E, t: Tokens) -> E {
    el.text_size(FS_12).text_color(t.text_subtle)
}

pub fn type_detail<E: Styled>(el: E, t: Tokens) -> E {
    el.text_size(FS_12).text_color(t.text_muted)
}

pub fn type_caption<E: Styled>(el: E, t: Tokens) -> E {
    el.text_size(FS_12).text_color(t.text_subtle)
}

pub fn apply(mode: ThemeMode, window: &mut Window, cx: &mut App) {
    match mode {
        ThemeMode::System => Theme::sync_system_appearance(Some(window), cx),
        ThemeMode::Light => Theme::change(ComponentMode::Light, Some(window), cx),
        ThemeMode::Dark => Theme::change(ComponentMode::Dark, Some(window), cx),
    }

    let is_dark = Theme::global(cx).is_dark();
    let t = Tokens::from_dark(is_dark);
    let theme = Theme::global_mut(cx);

    theme.font_family = UI_FONT.into();
    theme.mono_font_family = MONO_FONT.into();
    theme.font_size = FS_14;
    theme.mono_font_size = FS_12;
    theme.radius = R_8;
    theme.radius_lg = R_12;

    theme.background = t.frame;
    theme.foreground = t.text;
    theme.popover = t.overlay;
    theme.popover_foreground = t.text;
    theme.border = t.line;
    theme.input = t.line_strong;
    theme.ring = t.signal_line;
    theme.caret = t.signal;
    theme.selection = t.signal_wash;

    theme.muted = t.wash;
    theme.muted_foreground = t.text_muted;
    theme.accent = t.wash;
    theme.accent_foreground = t.text;
    theme.secondary = t.wash;
    theme.secondary_hover = t.wash_strong;
    theme.secondary_active = t.wash_strong;
    theme.secondary_foreground = t.text;

    theme.primary = t.signal;
    theme.primary_hover = t.signal_hover;
    theme.primary_active = t.signal_active;
    theme.primary_foreground = t.on_signal;

    theme.danger = t.danger;
    theme.danger_hover = t.danger_hover;
    theme.danger_active = t.danger_active;
    theme.danger_foreground = t.on_danger;

    theme.list = t.paper;
    theme.list_head = t.paper;
    theme.list_hover = t.wash;
    theme.list_active = t.signal_wash;
    theme.list_active_border = t.signal_line;

    theme.sidebar = t.frame;
    theme.sidebar_foreground = t.text;
    theme.sidebar_border = t.line;
    theme.sidebar_accent = t.wash_strong;
    theme.sidebar_accent_foreground = t.text;
    theme.sidebar_primary = t.signal;
    theme.sidebar_primary_foreground = t.on_signal;

    theme.title_bar = t.frame;
    theme.title_bar_border = Hsla::transparent_black();
    theme.overlay = t.veil;
    theme.group_box = t.card;
    theme.group_box_foreground = t.text;

    theme.link = t.signal;
    theme.link_hover = t.signal_hover;
    theme.link_active = t.signal_active;

    theme.scrollbar = Hsla::transparent_black();
    theme.scrollbar_thumb = t.line_strong;
    theme.scrollbar_thumb_hover = t.text_subtle;

    window.refresh();
}
