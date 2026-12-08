mod app_view;
mod confirm_modal;
mod connection_modal;
mod connection_row;
mod settings_modal;
pub mod theme;

pub use app_view::{AppView, bind_keys};

use gpui::*;
use gpui_component::{
    Icon, IconName, Sizable,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
};
use theme::{FS_12, R_6, R_8, Tokens};

pub(crate) fn icon(id: impl Into<ElementId>, glyph: IconName, label: &str) -> Button {
    Button::new(id)
        .icon(glyph)
        .ghost()
        .xsmall()
        .tooltip(label.to_owned())
}

pub(crate) fn field(label: &'static str, input: &Entity<InputState>, t: Tokens) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(theme::type_detail(div(), t).child(label))
        .child(Input::new(input))
}

pub(crate) fn card(
    heading: &'static str,
    content: impl IntoElement,
    t: Tokens,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(theme::type_card_heading(div(), t).child(heading))
        .child(
            div()
                .rounded(R_8)
                .bg(t.card)
                .border_1()
                .border_color(t.line)
                .p_3()
                .child(content),
        )
}

pub(crate) fn error_line(message: impl Into<SharedString>, t: Tokens) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .rounded(R_8)
        .bg(t.danger_surface)
        .px_3()
        .py_2()
        .text_size(FS_12)
        .text_color(t.text)
        .child(
            div()
                .flex_none()
                .text_color(t.danger)
                .child(Icon::new(IconName::TriangleAlert).small()),
        )
        .child(div().flex_1().min_w_0().child(message.into()))
}

pub(crate) fn segmented_option(
    id: &'static str,
    label: &'static str,
    active: bool,
    t: Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut item = div()
        .id(id)
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .h(theme::H_CTL_SM)
        .px_3()
        .rounded(R_6)
        .text_size(FS_12)
        .cursor_pointer()
        .on_click(on_click)
        .child(label);

    if active {
        item = item
            .bg(t.overlay)
            .text_color(t.text)
            .shadow(theme::elev_thumb(t));
    } else {
        item = item
            .text_color(t.text_muted)
            .hover(move |s| s.bg(t.wash).text_color(t.text));
    }
    item
}

pub(crate) fn segmented_track(t: Tokens) -> Div {
    div()
        .flex()
        .items_center()
        .gap_0p5()
        .p_0p5()
        .rounded(R_8)
        .bg(t.wash)
        .border_1()
        .border_color(t.line)
}
