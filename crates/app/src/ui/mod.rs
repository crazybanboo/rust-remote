mod app_view;
mod confirm_modal;
mod connection_modal;
mod connection_row;
mod settings_modal;
mod theme;

pub use app_view::{AppView, bind_keys};

use gpui::*;
use gpui_component::{
    IconName, Sizable,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
};

fn icon(id: impl Into<ElementId>, glyph: IconName, label: &str) -> Button {
    Button::new(id)
        .icon(glyph)
        .ghost()
        .small()
        .tooltip(label.to_owned())
}

fn field(label: &'static str, input: &Entity<InputState>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().child(label))
        .child(Input::new(input))
}
