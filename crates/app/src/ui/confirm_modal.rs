use gpui::*;
use gpui_component::{
    WindowExt,
    button::{Button, ButtonVariants},
};

pub fn open(
    title: &'static str,
    description: String,
    confirm: &'static str,
    window: &mut Window,
    cx: &mut App,
    action: impl Fn(&mut Window, &mut App) + Clone + 'static,
) {
    window.open_dialog(cx, move |dialog, _, _| {
        let action = action.clone();
        dialog
            .title(title)
            .width(px(430.))
            .overlay_closable(false)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .child(div().child(description.clone()))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("cancel")
                                    .label("取消")
                                    .on_click(|_, window, cx| window.close_dialog(cx)),
                            )
                            .child(Button::new("confirm").danger().label(confirm).on_click(
                                move |_, window, cx| {
                                    window.close_dialog(cx);
                                    action(window, cx);
                                },
                            )),
                    ),
            )
    });
}
