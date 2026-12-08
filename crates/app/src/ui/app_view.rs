use super::{connection_modal, connection_row, field, icon, settings_modal, theme};
use anyhow::Result;
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, IconName, Root, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    notification::Notification,
};
use rust_remote_core::{
    model::{AppConfig, Connection, ThemeMode},
    rdp,
    store::{self, ConfigStore},
};

actions!(
    remote,
    [Search, New, Previous, Next, Connect, MoveUp, MoveDown]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-k", Search, Some("Remote")),
        KeyBinding::new("ctrl-f", Search, Some("Remote")),
        KeyBinding::new("ctrl-n", New, Some("Remote")),
        KeyBinding::new("up", Previous, Some("Remote")),
        KeyBinding::new("down", Next, Some("Remote")),
        KeyBinding::new("up", Previous, Some("RemoteSearch > Input")),
        KeyBinding::new("down", Next, Some("RemoteSearch > Input")),
        KeyBinding::new("enter", Connect, Some("Remote")),
        KeyBinding::new("alt-up", MoveUp, Some("Remote")),
        KeyBinding::new("alt-down", MoveDown, Some("Remote")),
    ]);
}

pub struct AppView {
    store: Option<ConfigStore>,
    pub config: AppConfig,
    search: Entity<InputState>,
    focus: FocusHandle,
    group: Option<String>,
    pub selected: Option<String>,
    scroll: ScrollHandle,
    startup_error: Option<String>,
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (store, config, startup_error) =
            match ConfigStore::current_user().and_then(|store| Ok((store.load()?, store))) {
                Ok((config, store)) => (Some(store), config, None),
                Err(err) => (None, AppConfig::default(), Some(format!("{err:#}"))),
            };
        theme::apply(config.theme, window, cx);
        let focus = cx.focus_handle();
        focus.focus(window);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索连接"));
        cx.subscribe_in(&search, window, |this, _, event, window, cx| match event {
            InputEvent::Change => {
                this.selected = None;
                this.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.connect_selected(window, cx),
            _ => {}
        })
        .detach();
        cx.observe_window_appearance(window, |this, window, cx| {
            if this.config.theme == ThemeMode::System {
                theme::apply(ThemeMode::System, window, cx);
            }
        })
        .detach();
        Self {
            store,
            config,
            search,
            focus,
            group: None,
            selected: None,
            scroll: ScrollHandle::new(),
            startup_error,
        }
    }

    pub fn change<T>(
        &mut self,
        update: impl FnOnce(&mut AppConfig) -> Result<T>,
        cx: &mut Context<Self>,
    ) -> Result<T> {
        let store = self
            .store
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("配置不可用，请检查配置文件后重启"))?;
        let result = store.change(&mut self.config, update)?;
        cx.notify();
        Ok(result)
    }

    pub fn notify(result: Result<impl Into<SharedString>>, window: &mut Window, cx: &mut App) {
        let note = match result {
            Ok(text) => Notification::success(text),
            Err(error) => Notification::error(format!("{error:#}")),
        };
        window.push_notification(note, cx);
    }

    pub fn shown(&self, cx: &App) -> Vec<String> {
        store::visible(
            &self.config,
            self.group.as_deref(),
            &self.search.read(cx).value(),
        )
        .into_iter()
        .map(|row| row.id.clone())
        .collect()
    }

    pub fn connect(&self, id: &str, window: &mut Window, cx: &mut App) {
        if window.has_active_dialog(cx) {
            return;
        }
        if let Some(connection) = self.config.connections.iter().find(|row| row.id == id) {
            Self::notify(
                rdp::launch(&self.config, connection)
                    .map(|_| format!("已启动 {}", connection.name)),
                window,
                cx,
            );
        }
    }

    fn connect_selected(&self, window: &mut Window, cx: &mut App) {
        if window.has_active_dialog(cx) {
            return;
        }
        let shown = self.shown(cx);
        if let Some(id) = self
            .selected
            .as_ref()
            .filter(|id| shown.contains(id))
            .or_else(|| shown.first())
        {
            self.connect(id, window, cx);
        }
    }

    fn navigate(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let shown = self.shown(cx);
        if shown.is_empty() {
            return;
        }
        let index = self
            .selected
            .as_ref()
            .and_then(|id| shown.iter().position(|row| row == id));
        let index = match (index, down) {
            (Some(i), true) => (i + 1).min(shown.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
            (None, true) => 0,
            (None, false) => shown.len() - 1,
        };
        self.selected = Some(shown[index].clone());
        self.scroll.scroll_to_item(index);
        self.focus.focus(window);
        cx.notify();
    }

    fn move_selected(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let shown = self.shown(cx);
        if let Some(id) = self.selected.clone() {
            if let Err(error) = self.change(|config| store::move_one(config, &shown, &id, down), cx)
            {
                Self::notify(Err::<String, _>(error), window, cx);
            } else if let Some(index) = self.shown(cx).iter().position(|row| row == &id) {
                self.scroll.scroll_to_item(index);
            }
        }
    }

    pub fn select(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = Some(id);
        self.focus.focus(window);
        cx.notify();
    }

    fn new_connection(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !window.has_active_dialog(cx) {
            connection_modal::open(
                cx.entity(),
                self.config.groups.clone(),
                self.config.rdp_defaults.clone(),
                Connection {
                    group: self.group.clone(),
                    ..Connection::default()
                },
                false,
                window,
                cx,
            );
        }
    }

    fn add_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity();
        let input = cx.new(|cx| InputState::new(window, cx));
        let field_input = input.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let input = field_input.clone();
            let app = app.clone();
            dialog.title("新建分组").width(px(360.)).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(field("分组名称", &input))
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
                            .child(Button::new("save").primary().label("创建").on_click(
                                move |_, window, cx| {
                                    let name = input.read(cx).value().trim().to_owned();
                                    let result = app.update(cx, |this, cx| {
                                        this.change(|config| store::add_group(config, &name), cx)?;
                                        this.group = Some(name);
                                        this.selected = None;
                                        Ok(())
                                    });
                                    match result {
                                        Ok(()) => window.close_dialog(cx),
                                        Err(error) => {
                                            Self::notify(Err::<String, _>(error), window, cx)
                                        }
                                    }
                                },
                            )),
                    ),
            )
        });
        input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn group_button(&self, group: Option<String>, count: usize, cx: &Context<Self>) -> Button {
        let active = self.group == group;
        let label = group.as_deref().unwrap_or("全部");
        Button::new(SharedString::from(format!("group-{group:?}")))
            .small()
            .rounded_full()
            .with_variant(if active {
                gpui_component::button::ButtonVariant::Primary
            } else {
                gpui_component::button::ButtonVariant::Ghost
            })
            .label(format!("{label}  {count}"))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.group = group.clone();
                this.selected = None;
                this.scroll.set_offset(point(px(0.), px(0.)));
                this.focus.focus(window);
                cx.notify();
            }))
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (mode, theme_icon, theme_tooltip) = match self.config.theme {
            ThemeMode::System => (
                ThemeMode::Light,
                IconName::Palette,
                "当前：跟随系统（点击切换浅色）",
            ),
            ThemeMode::Light => (ThemeMode::Dark, IconName::Sun, "当前：浅色（点击切换深色）"),
            ThemeMode::Dark => (
                ThemeMode::System,
                IconName::Moon,
                "当前：深色（点击跟随系统）",
            ),
        };
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let toolbar = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .key_context("RemoteSearch")
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.search).prefix(IconName::Search)),
            )
            .child(
                Button::new("new")
                    .primary()
                    .icon(IconName::Plus)
                    .label("新建")
                    .on_click(cx.listener(|this, _, window, cx| this.new_connection(window, cx))),
            )
            .child(
                icon("settings", IconName::Settings, "全局设置").on_click(cx.listener(
                    |this, _, window, cx| {
                        if !window.has_active_dialog(cx) {
                            settings_modal::open(
                                cx.entity(),
                                this.config.rdp_defaults.clone(),
                                window,
                                cx,
                            );
                        }
                    },
                )),
            )
            .child(
                icon("theme", theme_icon, theme_tooltip).on_click(cx.listener(
                    move |this, _, window, cx| match this.change(
                        |config| {
                            config.theme = mode;
                            Ok(())
                        },
                        cx,
                    ) {
                        Ok(()) => theme::apply(mode, window, cx),
                        Err(error) => Self::notify(Err::<String, _>(error), window, cx),
                    },
                )),
            );
        let groups = div()
            .id("groups")
            .flex()
            .items_center()
            .gap_1()
            .overflow_x_scroll()
            .child(self.group_button(None, self.config.connections.len(), cx))
            .children(self.config.groups.iter().map(|group| {
                self.group_button(
                    Some(group.clone()),
                    self.config
                        .connections
                        .iter()
                        .filter(|c| c.group.as_ref() == Some(group))
                        .count(),
                    cx,
                )
            }))
            .child(
                icon("add-group", IconName::Plus, "新建分组")
                    .on_click(cx.listener(|this, _, window, cx| this.add_group(window, cx))),
            );
        let rows = store::visible(
            &self.config,
            self.group.as_deref(),
            &self.search.read(cx).value(),
        );
        let list = div()
            .id("connections")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .when(rows.is_empty(), |el| {
                el.child(
                    div().py_12().text_center().text_color(muted).child(
                        self.startup_error
                            .clone()
                            .unwrap_or_else(|| "没有连接".to_owned()),
                    ),
                )
            })
            .children(rows.iter().enumerate().map(|(index, row)| {
                let boundary = index > 0 && rows[index - 1].pinned && !row.pinned;
                connection_row::row(
                    row,
                    self.selected.as_deref() == Some(row.id.as_str()),
                    boundary,
                    cx,
                )
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .key_context("Remote")
            .on_action(cx.listener(|this, _: &Search, window, cx| {
                if !window.has_active_dialog(cx) {
                    this.search.update(cx, |input, cx| input.focus(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &New, window, cx| this.new_connection(window, cx)))
            .on_action(
                cx.listener(|this, _: &Previous, window, cx| this.navigate(false, window, cx)),
            )
            .on_action(cx.listener(|this, _: &Next, window, cx| this.navigate(true, window, cx)))
            .on_action(
                cx.listener(|this, _: &Connect, window, cx| this.connect_selected(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &MoveUp, window, cx| this.move_selected(false, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &MoveDown, window, cx| this.move_selected(true, window, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .px_5()
                    .pt_4()
                    .pb_2()
                    .border_b_1()
                    .border_color(border)
                    .child(toolbar)
                    .child(groups),
            )
            .child(list)
            .children(Root::render_dialog_layer(window, cx))
            .children(Root::render_notification_layer(window, cx))
    }
}
