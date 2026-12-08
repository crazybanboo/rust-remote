use super::{AppView, confirm_modal, field, icon};
use anyhow::{Context as _, Result, ensure};
use gpui::{prelude::*, *};
use gpui_component::{
    IconName, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    input::InputState,
};
use rust_remote_core::{
    import_export::{self, Format},
    model::{DisplayMode, RdpOptions},
    store::ConfigStore,
};

pub struct OptionsForm {
    pub enabled: bool,
    per_host: bool,
    options: RdpOptions,
    width: Entity<InputState>,
    height: Entity<InputState>,
}

impl OptionsForm {
    pub fn new(
        options: RdpOptions,
        enabled: bool,
        per_host: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (width, height) = match options.display_mode {
            DisplayMode::Windowed { width, height } => (width, height),
            _ => (1280, 720),
        };
        Self {
            enabled,
            per_host,
            options,
            width: cx.new(|cx| InputState::new(window, cx).default_value(width.to_string())),
            height: cx.new(|cx| InputState::new(window, cx).default_value(height.to_string())),
        }
    }

    pub fn value(&self, cx: &App) -> Result<RdpOptions> {
        let mut options = self.options.clone();
        if matches!(options.display_mode, DisplayMode::Windowed { .. }) {
            let width = self
                .width
                .read(cx)
                .value()
                .trim()
                .parse()
                .context("请输入有效的窗口宽度")?;
            let height = self
                .height
                .read(cx)
                .value()
                .trim()
                .parse()
                .context("请输入有效的窗口高度")?;
            ensure!(width > 0 && height > 0, "窗口宽高必须大于零");
            options.display_mode = DisplayMode::Windowed { width, height };
        }
        Ok(options)
    }
}

impl Render for OptionsForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.options.display_mode;
        let toggle = |id, label, get: fn(&mut RdpOptions) -> &mut bool| {
            let checked = *get(&mut self.options.clone());
            Checkbox::new(id)
                .label(label)
                .checked(checked)
                .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                    *get(&mut this.options) = *checked;
                    cx.notify();
                }))
        };
        div().flex().flex_col().gap_3()
            .when(self.per_host, |el| el.child(Checkbox::new("override").label("自定义此主机设置").checked(self.enabled)
                .on_click(cx.listener(|this, checked: &bool, _, cx| { this.enabled = *checked; cx.notify(); }))))
            .when(self.enabled, |el| el
                .child(div().flex().items_center().gap_2().child(div().text_sm().child("显示模式"))
                    .children([
                        ("fullscreen", "全屏", DisplayMode::Fullscreen),
                        ("windowed", "窗口", DisplayMode::Windowed { width: 1280, height: 720 }),
                        ("multimon", "多屏", DisplayMode::Multimon),
                    ].into_iter().map(|(id, label, value)| {
                        let active = std::mem::discriminant(&mode) == std::mem::discriminant(&value);
                        Button::new(id).label(label).small()
                            .with_variant(if active { gpui_component::button::ButtonVariant::Primary } else { gpui_component::button::ButtonVariant::Secondary })
                            .on_click(cx.listener(move |this, _, _, cx| { this.options.display_mode = value; cx.notify(); }))
                    })))
                .when(matches!(mode, DisplayMode::Windowed { .. }), |el| el.child(
                    div().flex().gap_2()
                        .child(div().flex_1().child(field("宽度", &self.width)))
                        .child(div().flex_1().child(field("高度", &self.height)))))
                .child(div().grid().grid_cols(2).gap_2()
                    .child(toggle("admin", "控制台会话", |o| &mut o.admin_session))
                    .child(toggle("clipboard", "剪贴板", |o| &mut o.redirect_clipboard))
                    .child(toggle("printers", "打印机", |o| &mut o.redirect_printers))
                    .child(toggle("drives", "本地驱动器", |o| &mut o.redirect_drives))
                    .child(toggle("smartcards", "智能卡", |o| &mut o.redirect_smartcards))
                    .child(div().flex().items_center().gap_1()
                        .child(toggle("cert", "跳过证书警告", |o| &mut o.skip_cert_warning))
                        .child(icon("cert-info", IconName::Info, "仅用于可信网络。启用后会写入 Default.rdp，服务器证书验证失败时继续连接。")))))
    }
}

#[derive(Default)]
struct ExportOptions {
    plaintext: bool,
}

impl Render for ExportOptions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Checkbox::new("plaintext")
            .label("包含明文密码")
            .checked(self.plaintext)
            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                this.plaintext = *checked;
                cx.notify();
            }))
    }
}

fn transfer(
    app: Entity<AppView>,
    export: bool,
    format: Format,
    plaintext: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let ext = match format {
        Format::Json => "json",
        Format::Csv => "csv",
    };
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(window)
        .add_filter(ext.to_uppercase(), &[ext]);
    window
        .spawn(cx, async move |cx| {
            let file = if export {
                dialog
                    .set_file_name(format!("connections.{ext}"))
                    .save_file()
                    .await
            } else {
                dialog.pick_file().await
            };
            if let Some(file) = file {
                let _ = cx.update(|window, cx| {
                    let path = file.path();
                    let result = if export {
                        ConfigStore::current_user()
                            .and_then(|store| {
                                import_export::export_checked(
                                    &app.read(cx).config,
                                    path,
                                    format,
                                    plaintext,
                                    store.path(),
                                )
                            })
                            .map(|()| "连接已导出".to_owned())
                    } else {
                        app.update(cx, |this, cx| {
                            this.change(|config| import_export::import(config, path, format), cx)
                        })
                        .map(|count| format!("已导入 {count} 条连接"))
                    };
                    AppView::notify(result, window, cx);
                });
            }
        })
        .detach();
}

pub fn open(app: Entity<AppView>, options: RdpOptions, window: &mut Window, cx: &mut App) {
    let options = cx.new(|cx| OptionsForm::new(options, true, false, window, cx));
    let export = cx.new(|_| ExportOptions::default());
    window.open_dialog(cx, move |dialog, window, _| {
        let save_app = app.clone();
        let save_options = options.clone();
        let buttons = |exporting| {
            div().flex().gap_2().children([("JSON", Format::Json), ("CSV", Format::Csv)].map(|(label, format)| {
                let app = app.clone();
                let export = export.clone();
                Button::new(SharedString::from(format!("{exporting}-{label}"))).outline().small().label(label)
                    .on_click(move |_, window, cx| {
                        let plaintext = exporting && export.read(cx).plaintext;
                        if plaintext {
                            let app = app.clone();
                            confirm_modal::open("导出明文密码", "导出文件将包含可直接读取的密码。任何获得该文件的人都能查看密码。".into(),
                                "导出明文密码", window, cx, move |window, cx| transfer(app.clone(), true, format, true, window, cx));
                        } else {
                            transfer(app.clone(), exporting, format, false, window, cx);
                        }
                    })
            }))
        };
        dialog.title("全局设置").width(px(490.)).child(
            div().id("settings-form").max_h((window.viewport_size().height - px(150.)).max(px(225.))).overflow_y_scroll().flex().flex_col().gap_4()
                .child(options.clone())
                .child(div().flex().items_center().justify_between().child("导入连接").child(buttons(false)))
                .child(div().flex().items_center().justify_between().child("导出连接").child(buttons(true)))
                .child(export.clone())
                .child(div().flex().justify_end().gap_2()
                    .child(Button::new("cancel").label("取消").on_click(|_, window, cx| window.close_dialog(cx)))
                    .child(Button::new("save").primary().label("保存").on_click(move |_, window, cx| {
                        let result = save_options.read(cx).value(cx).and_then(|options| save_app.update(cx, |this, cx| {
                            this.change(|config| { config.rdp_defaults = options; Ok(()) }, cx)
                        }));
                        match result {
                            Ok(()) => window.close_dialog(cx),
                            Err(error) => AppView::notify(Err::<String, _>(error), window, cx),
                        }
                    }))))
    });
}
