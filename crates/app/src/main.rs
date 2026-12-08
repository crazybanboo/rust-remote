#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, point, px,
    size,
};
use gpui_component::Root;

fn main() {
    Application::new()
        .with_assets(gpui_component_assets::Assets)
        .run(|cx: &mut App| {
            gpui_component::init(cx);
            ui::bind_keys(cx);
            let bounds = Bounds::centered(None, size(px(1080.), px(700.)), cx);
            let result = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(760.), px(480.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("远程桌面".into()),
                        appears_transparent: true,
                        traffic_light_position: Some(point(px(9.), px(9.))),
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| ui::AppView::new(window, cx));
                    cx.new(|cx| Root::new(view, window, cx))
                },
            );
            match result {
                Ok(_) => cx.activate(true),
                Err(error) => {
                    rfd::MessageDialog::new()
                        .set_title("无法打开远程桌面管理器")
                        .set_description(error.to_string())
                        .show();
                }
            }
        });
}
