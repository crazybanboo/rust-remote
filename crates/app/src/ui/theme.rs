use gpui::{App, Window, rgb};
use gpui_component::{Theme, ThemeMode as ComponentMode};
use rust_remote_core::model::ThemeMode;

pub fn apply(mode: ThemeMode, window: &mut Window, cx: &mut App) {
    match mode {
        ThemeMode::System => Theme::sync_system_appearance(Some(window), cx),
        ThemeMode::Light => Theme::change(ComponentMode::Light, Some(window), cx),
        ThemeMode::Dark => Theme::change(ComponentMode::Dark, Some(window), cx),
    }
    let theme = Theme::global_mut(cx);
    let (background, foreground, surface, border, accent, hover, danger) = if theme.is_dark() {
        (
            0x10151e, 0xeff4fc, 0x192230, 0x303e51, 0x88b7ff, 0xaacaff, 0xff9b9c,
        )
    } else {
        (
            0xf4f7fc, 0x17253a, 0xffffff, 0xd4deec, 0x2157b0, 0x194994, 0xb42332,
        )
    };
    theme.background = rgb(background).into();
    theme.foreground = rgb(foreground).into();
    theme.popover = rgb(surface).into();
    theme.border = rgb(border).into();
    theme.primary = rgb(accent).into();
    theme.primary_hover = rgb(hover).into();
    theme.primary_active = rgb(hover).into();
    theme.primary_foreground = rgb(if theme.is_dark() { 0x10151e } else { 0xffffff }).into();
    theme.danger = rgb(danger).into();
    theme.danger_foreground = rgb(if theme.is_dark() { 0x10151e } else { 0xffffff }).into();
    theme.font_family = "Microsoft YaHei UI".into();
    window.refresh();
}
