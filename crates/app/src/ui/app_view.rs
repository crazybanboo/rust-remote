use super::{
    confirm_modal, connection_modal, connection_row, field, icon, settings_modal,
    theme::{self, Tokens, UiFont},
};
use anyhow::Result;
use gpui::{prelude::*, *};
use gpui_component::{
    Icon, IconName, Root, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt, PopupMenuItem},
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
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索连接 (Ctrl+K)"));
        cx.subscribe_in(&search, window, |this, _, event, window, cx| match event {
            InputEvent::Change => {
                this.selected = None;
                this.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.connect_selected(window, cx),
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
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

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.selected = None;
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
        if window.has_active_dialog(cx) {
            return;
        }
        let app = cx.entity();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("输入分组名称"));
        let field_input = input.clone();
        window.open_dialog(cx, move |dialog, _, cx| {
            let t = Tokens::of(cx);
            let input = field_input.clone();
            let app = app.clone();
            dialog.title("新建分组").width(theme::DIALOG_W).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(field("分组名称", &input, t))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .pt_2()
                            .child(
                                Button::new("cancel")
                                    .outline()
                                    .label("取消")
                                    .on_click(|_, window, cx| window.close_dialog(cx)),
                            )
                            .child(
                                Button::new("save")
                                    .primary()
                                    .label("创建分组")
                                    .on_click(move |_, window, cx| {
                                        let name = input.read(cx).value().trim().to_owned();
                                        let result = app.update(cx, |this, cx| {
                                            this.change(
                                                |config| store::add_group(config, &name),
                                                cx,
                                            )?;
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
                                    }),
                            ),
                    ),
            )
        });
        input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn rename_group(app: Entity<Self>, old_name: String, window: &mut Window, cx: &mut App) {
        if window.has_active_dialog(cx) {
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx).default_value(old_name.clone()));
        let field_input = input.clone();
        window.open_dialog(cx, move |dialog, _, cx| {
            let t = Tokens::of(cx);
            let input = field_input.clone();
            let app = app.clone();
            let old = old_name.clone();
            dialog.title("重命名分组").width(theme::DIALOG_W).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(field("分组名称", &input, t))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .pt_2()
                            .child(
                                Button::new("cancel")
                                    .outline()
                                    .label("取消")
                                    .on_click(|_, window, cx| window.close_dialog(cx)),
                            )
                            .child(
                                Button::new("save")
                                    .primary()
                                    .label("保存名称")
                                    .on_click(move |_, window, cx| {
                                        let next = input.read(cx).value().trim().to_owned();
                                        let result = app.update(cx, |this, cx| {
                                            this.change(
                                                |config| store::rename_group(config, &old, &next),
                                                cx,
                                            )?;
                                            if this.group.as_deref() == Some(old.as_str()) {
                                                this.group = Some(next);
                                            }
                                            Ok(())
                                        });
                                        match result {
                                            Ok(()) => window.close_dialog(cx),
                                            Err(error) => {
                                                Self::notify(Err::<String, _>(error), window, cx)
                                            }
                                        }
                                    }),
                            ),
                    ),
            )
        });
        input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn delete_group(app: Entity<Self>, name: String, window: &mut Window, cx: &mut App) {
        if window.has_active_dialog(cx) {
            return;
        }
        let target = name.clone();
        confirm_modal::open(
            "删除分组",
            format!("将删除分组「{name}」，组内连接会保留并转为未分组。此操作无法撤销。"),
            "删除分组",
            window,
            cx,
            move |window, cx| {
                let result = app.update(cx, |this, cx| {
                    this.change(
                        |config| {
                            store::delete_group(config, &target);
                            Ok(())
                        },
                        cx,
                    )?;
                    if this.group.as_deref() == Some(target.as_str()) {
                        this.group = None;
                        this.selected = None;
                    }
                    Ok(())
                });
                Self::notify(result.map(|_| "分组已删除"), window, cx);
            },
        );
    }

    fn render_title_bar(
        &self,
        t: Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let query = self.search.read(cx).value();
        let search_focused = self.search.focus_handle(cx).is_focused(window);
        let search_bg = if search_focused { t.overlay } else { t.wash };
        let search_border = if search_focused {
            t.signal_line
        } else if !query.is_empty() {
            t.line
        } else {
            Hsla::transparent_black()
        };
        let search_hover_bg = if search_focused {
            t.overlay
        } else {
            t.wash_strong
        };

        let caption_btn =
            |id: &'static str, area: WindowControlArea, glyph: IconName, danger: bool| {
                let hover_bg = if danger { t.danger } else { t.wash_strong };
                let hover_fg = if danger { t.on_danger } else { t.text };
                div()
                    .id(id)
                    .w(px(44.))
                    .h_full()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(t.text_muted)
                    .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                    .window_control_area(area)
                    .child(Icon::new(glyph).size(px(12.)))
            };

        div()
            .h(theme::H_BAR)
            .flex_none()
            .flex()
            .items_center()
            .bg(t.frame)
            .child(
                div()
                    .id("drag-brand")
                    .w(theme::SIDEBAR_W)
                    .h_full()
                    .flex_none()
                    .px_3p5()
                    .flex()
                    .items_center()
                    .gap_2()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .flex_none()
                            .text_color(t.signal)
                            .child(Icon::new(IconName::SquareTerminal).size(px(15.))),
                    )
                    .child(
                        div()
                            .text_size(theme::FS_13)
                            .text_color(t.text)
                            .child("远程桌面"),
                    ),
            )
            .child(
                div()
                    .id("drag-left")
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .key_context("RemoteSearch")
                    .w(px(340.))
                    .max_w(px(400.))
                    .h(theme::H_SEARCH)
                    .flex_shrink()
                    .flex()
                    .items_center()
                    .px_2()
                    .rounded(theme::R_6)
                    .bg(search_bg)
                    .border_1()
                    .border_color(search_border)
                    .hover(move |s| s.bg(search_hover_bg))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.search)
                                .small()
                                .appearance(false)
                                .cleanable(true)
                                .prefix(
                                    Icon::new(IconName::Search)
                                        .size(px(13.))
                                        .text_color(t.text_subtle),
                                ),
                        ),
                    ),
            )
            .child(
                div()
                    .id("drag-right")
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .flex_none()
                    .child(caption_btn(
                        "win-min",
                        WindowControlArea::Min,
                        IconName::WindowMinimize,
                        false,
                    ))
                    .child(caption_btn(
                        "win-max",
                        WindowControlArea::Max,
                        if window.is_maximized() {
                            IconName::WindowRestore
                        } else {
                            IconName::WindowMaximize
                        },
                        false,
                    ))
                    .child(caption_btn(
                        "win-close",
                        WindowControlArea::Close,
                        IconName::WindowClose,
                        true,
                    )),
            )
    }

    fn sidebar_item(
        &self,
        group: Option<String>,
        count: usize,
        t: Tokens,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let active = self.group == group;
        let (id, glyph, label) = match &group {
            None => (
                SharedString::from("nav-all"),
                IconName::LayoutDashboard,
                "全部".to_owned(),
            ),
            Some(name) => (
                SharedString::from(format!("nav-group-{name}")),
                if active {
                    IconName::FolderOpen
                } else {
                    IconName::Folder
                },
                name.clone(),
            ),
        };
        div()
            .id(id)
            .h(theme::H_SIDE_ROW)
            .px_2p5()
            .rounded(theme::R_8)
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .when(active, |el| el.bg(t.wash_strong).text_color(t.text))
            .when(!active, |el| {
                el.text_color(t.text_muted)
                    .hover(move |s| s.bg(t.wash).text_color(t.text))
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.group = group.clone();
                this.selected = None;
                this.scroll.set_offset(point(px(0.), px(0.)));
                this.focus.focus(window);
                cx.notify();
            }))
            .child(
                div()
                    .flex_none()
                    .text_color(if active { t.text_muted } else { t.text_subtle })
                    .child(Icon::new(glyph).size(px(14.))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(theme::FS_13)
                    .truncate()
                    .child(label),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(theme::FS_11)
                    .text_color(t.text_subtle)
                    .child(count.to_string()),
            )
    }

    fn render_sidebar(&self, t: Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let (next_mode, theme_icon, theme_label, theme_tooltip) = match self.config.theme {
            ThemeMode::System => (
                ThemeMode::Light,
                IconName::Palette,
                "跟随系统",
                "当前：跟随系统（点击切换浅色）",
            ),
            ThemeMode::Light => (
                ThemeMode::Dark,
                IconName::Sun,
                "浅色外观",
                "当前：浅色（点击切换深色）",
            ),
            ThemeMode::Dark => (
                ThemeMode::System,
                IconName::Moon,
                "深色外观",
                "当前：深色（点击跟随系统）",
            ),
        };
        let app = cx.entity();

        div()
            .w(theme::SIDEBAR_W)
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .px_2()
            .pb_2()
            .bg(t.frame)
            .child(self.sidebar_item(None, self.config.connections.len(), t, cx))
            .child(div().h(px(1.)).mx_2p5().my_2().bg(t.line))
            .child(
                div()
                    .h(theme::H_CTL_SM)
                    .px_2p5()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(theme::type_panel_label(div(), t).child("分组"))
                    .child(
                        icon("add-group", IconName::Plus, "新建分组")
                            .on_click(cx.listener(|this, _, window, cx| this.add_group(window, cx))),
                    ),
            )
            .child(
                div()
                    .id("sidebar-groups")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .pt_1()
                    .children(self.config.groups.iter().map(|group| {
                        let count = self
                            .config
                            .connections
                            .iter()
                            .filter(|c| c.group.as_ref() == Some(group))
                            .count();
                        let rename_name = group.clone();
                        let delete_name = group.clone();
                        let app_rename = app.clone();
                        let app_delete = app.clone();
                        div()
                            .id(SharedString::from(format!("group-wrap-{group}")))
                            .child(
                                self.sidebar_item(Some(group.clone()), count, t, cx)
                                    .context_menu(move |menu, _, _| {
                                        let rename_name = rename_name.clone();
                                        let delete_name = delete_name.clone();
                                        let app_rename = app_rename.clone();
                                        let app_delete = app_delete.clone();
                                        menu.item(
                                            PopupMenuItem::new("重命名")
                                                .icon(IconName::Settings2)
                                                .on_click(move |_, window, cx| {
                                                    Self::rename_group(
                                                        app_rename.clone(),
                                                        rename_name.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new("删除分组")
                                                .icon(IconName::Delete)
                                                .on_click(move |_, window, cx| {
                                                    Self::delete_group(
                                                        app_delete.clone(),
                                                        delete_name.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                }),
                                        )
                                    }),
                            )
                    })),
            )
            .child(div().h(px(1.)).mx_2p5().my_2().bg(t.line))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .id("sidebar-settings")
                            .h(theme::H_SIDE_ROW)
                            .px_2p5()
                            .rounded(theme::R_8)
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .text_size(theme::FS_13)
                            .text_color(t.text_muted)
                            .hover(move |s| s.bg(t.wash).text_color(t.text))
                            .on_click(cx.listener(|this, _, window, cx| {
                                if !window.has_active_dialog(cx) {
                                    settings_modal::open(
                                        cx.entity(),
                                        this.config.rdp_defaults.clone(),
                                        window,
                                        cx,
                                    );
                                }
                            }))
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(t.text_subtle)
                                    .child(Icon::new(IconName::Settings).size(px(14.))),
                            )
                            .child("全局设置"),
                    )
                    .child(
                        div()
                            .id("sidebar-theme")
                            .h(theme::H_SIDE_ROW)
                            .px_2p5()
                            .rounded(theme::R_8)
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .text_size(theme::FS_13)
                            .text_color(t.text_muted)
                            .hover(move |s| s.bg(t.wash).text_color(t.text))
                            .tooltip(move |window, cx| {
                                gpui_component::tooltip::Tooltip::new(theme_tooltip)
                                    .build(window, cx)
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                match this.change(
                                    |config| {
                                        config.theme = next_mode;
                                        Ok(())
                                    },
                                    cx,
                                ) {
                                    Ok(()) => theme::apply(next_mode, window, cx),
                                    Err(error) => Self::notify(Err::<String, _>(error), window, cx),
                                }
                            }))
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(t.text_subtle)
                                    .child(Icon::new(theme_icon).size(px(14.))),
                            )
                            .child(theme_label),
                    ),
            )
    }

    fn render_empty_state(
        &self,
        has_query: bool,
        t: Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (glyph, title) = if let Some(error) = &self.startup_error {
            (IconName::TriangleAlert, error.clone())
        } else if has_query {
            (IconName::Search, "没有匹配的连接".to_owned())
        } else {
            (IconName::SquareTerminal, "还没有远程连接".to_owned())
        };

        div()
            .flex_1()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .py_16()
            .child(
                div()
                    .text_color(if self.startup_error.is_some() {
                        t.danger
                    } else {
                        t.text_subtle
                    })
                    .child(Icon::new(glyph).size(theme::ICON_EMPTY)),
            )
            .child(
                div()
                    .text_size(theme::FS_14)
                    .text_color(t.text_muted)
                    .child(title),
            )
            .when(self.startup_error.is_none(), |el| {
                el.child(if has_query {
                    Button::new("empty-clear")
                        .outline()
                        .small()
                        .label("清除搜索")
                        .on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx)))
                } else {
                    Button::new("empty-new")
                        .primary()
                        .small()
                        .icon(IconName::Plus)
                        .label("新建连接")
                        .on_click(cx.listener(|this, _, window, cx| this.new_connection(window, cx)))
                })
            })
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::of(cx);
        let query = self.search.read(cx).value();
        let has_query = !query.trim().is_empty();
        let rows = store::visible(&self.config, self.group.as_deref(), &query);
        let total = self.config.connections.len();
        let shown_count = rows.len();
        let pinned_count = rows.iter().filter(|r| r.pinned).count();
        let show_group_chip = self.group.is_none();

        let status_text = if has_query || self.group.is_some() {
            if pinned_count > 0 {
                format!("显示 {shown_count} / {total} 条连接 · 已置顶 {pinned_count}")
            } else {
                format!("显示 {shown_count} / {total} 条连接")
            }
        } else if pinned_count > 0 {
            format!("{total} 条连接 · 已置顶 {pinned_count}")
        } else {
            format!("{total} 条连接")
        };

        // Compact Arke-style context bar (no full-bleed bottom border, restrained neutral action)
        let breadcrumb = match &self.group {
            None => div()
                .flex()
                .items_center()
                .gap_1p5()
                .text_size(theme::FS_13)
                .text_color(t.text)
                .child("全部连接"),
            Some(group_name) => div()
                .flex()
                .items_center()
                .gap_1p5()
                .text_size(theme::FS_13)
                .child(div().text_color(t.text_subtle).child("全部"))
                .child(
                    div()
                        .text_color(t.text_subtle)
                        .child(Icon::new(IconName::ChevronRight).size(px(12.))),
                )
                .child(div().text_color(t.text).child(group_name.clone())),
        };

        let paper_header = div()
            .h(theme::H_PAPER_HEAD)
            .flex_none()
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .child(breadcrumb)
            .child(
                div()
                    .id("new")
                    .h(theme::H_CTL_SM)
                    .px_2p5()
                    .rounded(theme::R_6)
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .cursor_pointer()
                    .border_1()
                    .border_color(t.line)
                    .text_size(theme::FS_12)
                    .text_color(t.text)
                    .hover(move |s| s.bg(t.wash))
                    .active(move |s| s.bg(t.wash_strong))
                    .on_click(cx.listener(|this, _, window, cx| this.new_connection(window, cx)))
                    .child(
                        div()
                            .text_color(t.text_muted)
                            .child(Icon::new(IconName::Plus).size(px(13.))),
                    )
                    .child("新建连接"),
            );

        let col_div = || {
            div()
                .absolute()
                .left(px(-6.))
                .top(px(8.))
                .bottom(px(8.))
                .w(px(1.))
                .bg(t.line)
        };

        let column_header = div()
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(theme::H_HEADER)
                    .px_5()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_size(theme::FS_12)
                    .text_color(t.text_subtle)
                    .child(div().flex_1().min_w(px(150.)).child("名称"))
                    .child(
                        div()
                            .relative()
                            .w(px(190.))
                            .flex_none()
                            .h_full()
                            .flex()
                            .items_center()
                            .child(col_div())
                            .child("地址"),
                    )
                    .child(
                        div()
                            .relative()
                            .w(px(120.))
                            .flex_none()
                            .h_full()
                            .flex()
                            .items_center()
                            .child(col_div())
                            .child("用户名"),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w(px(80.))
                            .h_full()
                            .flex()
                            .items_center()
                            .child(col_div())
                            .child("备注"),
                    )
                    .child(div().w(px(80.)).flex_none()),
            )
            .child(div().h(px(1.)).mx_4().bg(t.line));

        let list = div()
            .id("connections")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .when(rows.is_empty(), |el| {
                el.flex()
                    .flex_col()
                    .child(self.render_empty_state(has_query, t, cx))
            })
            .when(!rows.is_empty(), |el| {
                el.py_1()
                    .children(rows.iter().enumerate().map(|(index, row)| {
                        let boundary = index > 0 && rows[index - 1].pinned && !row.pinned;
                        connection_row::row(
                            row,
                            self.selected.as_deref() == Some(row.id.as_str()),
                            boundary,
                            show_group_chip,
                            t,
                            cx,
                        )
                    }))
            });

        let status_bar = div()
            .flex_none()
            .flex()
            .flex_col()
            .child(div().h(px(1.)).mx_4().bg(t.line))
            .child(
                div()
                    .h(theme::H_STATUS)
                    .px_5()
                    .flex()
                    .items_center()
                    .child(theme::type_caption(div(), t).child(status_text)),
            );

        let paper = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .mr(theme::PAPER_GAP)
            .mb(theme::PAPER_GAP)
            .rounded(theme::R_8)
            .bg(t.paper)
            .shadow(theme::elev_paper(t))
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(paper_header)
            .when(!rows.is_empty(), |el| el.child(column_header))
            .child(list)
            .child(status_bar);

        div()
            .size_full()
            .ui_font()
            .bg(t.frame)
            .text_color(t.text)
            .flex()
            .flex_col()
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
            .child(self.render_title_bar(t, window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .track_focus(&self.focus)
                    .child(self.render_sidebar(t, cx))
                    .child(paper),
            )
            .children(Root::render_dialog_layer(window, cx))
            .children(Root::render_notification_layer(window, cx))
    }
}
