use super::{
    AppView, card, error_line, field, icon,
    settings_modal::OptionsForm,
    theme::{self, Tokens},
};
use anyhow::{Result, ensure};
use gpui::{prelude::*, *};
use gpui_component::{
    IconName, IndexPath, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
    select::{SearchableVec, Select, SelectEvent, SelectState},
};
use rust_remote_core::{
    crypto::encrypt_secret,
    model::{Connection, RdpOptions},
    store,
};

struct ConnectionForm {
    app: Entity<AppView>,
    entry: Connection,
    name: Entity<InputState>,
    address: Entity<InputState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    note: Entity<InputState>,
    group: Entity<SelectState<SearchableVec<String>>>,
    new_group: Entity<InputState>,
    groups: Vec<String>,
    group_index: usize,
    options: Entity<OptionsForm>,
    revealed: bool,
    expanded: bool,
    error: Option<String>,
}

pub fn open(
    app: Entity<AppView>,
    groups: Vec<String>,
    rdp_defaults: RdpOptions,
    entry: Connection,
    editing: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let form = cx.new(|cx| ConnectionForm::new(app, groups, rdp_defaults, entry, window, cx));
    let name = form.read(cx).name.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(if editing {
                "编辑连接"
            } else {
                "新建连接"
            })
            .width(theme::DIALOG_W_WIDE)
            .child(form.clone())
    });
    name.update(cx, |input, cx| input.focus(window, cx));
}

impl ConnectionForm {
    fn new(
        app: Entity<AppView>,
        groups: Vec<String>,
        rdp_defaults: RdpOptions,
        entry: Connection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let options = entry.rdp_override.clone().unwrap_or(rdp_defaults);
        let expanded = entry.rdp_override.is_some();
        let group_index = entry
            .group
            .as_ref()
            .and_then(|group| groups.iter().position(|g| g == group))
            .map_or(0, |i| i + 1);
        let choices: Vec<_> = std::iter::once("无分组".to_owned())
            .chain(groups.iter().cloned())
            .chain(std::iter::once("＋ 新建分组".to_owned()))
            .collect();
        let group = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(choices),
                Some(IndexPath::default().row(group_index)),
                window,
                cx,
            )
        });
        cx.subscribe(
            &group,
            |this, group, _: &SelectEvent<SearchableVec<String>>, cx| {
                if let Some(index) = group.read(cx).selected_index(cx) {
                    this.group_index = index.row;
                    cx.notify();
                }
            },
        )
        .detach();
        let password = entry.password();
        let error = password
            .as_ref()
            .err()
            .map(|_| "无法解密原密码，保存空密码将清除原密码".to_owned());
        let mut input =
            |value: String| cx.new(|cx| InputState::new(window, cx).default_value(value));
        let name = input(entry.name.clone());
        let address = input(entry.address.clone());
        let username = input(entry.username.clone());
        let note = input(entry.note.clone());
        let new_group = input(String::new());
        let password = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(password.unwrap_or_default())
                .masked(true)
        });
        let options = cx.new(|cx| OptionsForm::new(options, expanded, true, window, cx));
        Self {
            app,
            entry,
            name,
            address,
            username,
            password,
            note,
            group,
            new_group,
            groups,
            group_index,
            options,
            revealed: false,
            expanded,
            error,
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| -> Result<()> {
            let mut entry = self.entry.clone();
            entry.name = self.name.read(cx).value().trim().into();
            entry.address = self.address.read(cx).value().trim().into();
            entry.username = self.username.read(cx).value().trim().into();
            entry.note = self.note.read(cx).value().trim().into();
            entry.group = match self.group_index {
                0 => None,
                i if i <= self.groups.len() => Some(self.groups[i - 1].clone()),
                _ => {
                    let name = self.new_group.read(cx).value().trim().to_owned();
                    ensure!(!name.is_empty(), "请输入分组名称");
                    Some(name)
                }
            };
            let password = self.password.read(cx).value();
            entry.validate_with_password(&password)?;
            entry.password_enc = (!password.is_empty())
                .then(|| encrypt_secret(&password))
                .transpose()?;
            let options = self.options.read(cx);
            entry.rdp_override = options.enabled.then(|| options.value(cx)).transpose()?;
            let id = entry.id.clone();
            self.app.update(cx, |this, cx| {
                this.change(|config| store::upsert(config, entry), cx)?;
                this.selected = Some(id);
                Ok(())
            })
        })();
        match result {
            Ok(()) => {
                window.close_dialog(cx);
                AppView::notify(Ok("连接已保存"), window, cx);
            }
            Err(error) => {
                self.error = Some(format!("{error:#}"));
                cx.notify();
            }
        }
    }

    fn save_click(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.save(window, cx);
    }
}

impl Render for ConnectionForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::of(cx);
        let password = self.password.clone();

        let basic_card = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_3()
                    .child(field("名称", &self.name, t))
                    .child(field("地址", &self.address, t)),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                theme::type_detail(div().font_weight(FontWeight::MEDIUM), t)
                                    .child("分组"),
                            )
                            .child(Select::new(&self.group)),
                    )
                    .child(field("备注", &self.note, t)),
            )
            .when(self.group_index > self.groups.len(), |el| {
                el.child(field("新分组名称", &self.new_group, t))
            });

        let auth_card = div()
            .grid()
            .grid_cols(2)
            .gap_3()
            .child(field("用户名", &self.username, t))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        theme::type_detail(div().font_weight(FontWeight::MEDIUM), t).child("密码"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().flex_1().min_w_0().child(Input::new(&self.password)))
                            .child(
                                icon(
                                    "reveal",
                                    if self.revealed {
                                        IconName::EyeOff
                                    } else {
                                        IconName::Eye
                                    },
                                    if self.revealed {
                                        "隐藏密码"
                                    } else {
                                        "显示密码"
                                    },
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.revealed = !this.revealed;
                                    this.password.update(cx, |input, cx| {
                                        input.set_masked(!this.revealed, window, cx)
                                    });
                                    cx.notify();
                                })),
                            )
                            .child(
                                icon("copy-password", IconName::Copy, "复制密码").on_click(
                                    move |_, window, cx| {
                                        let value = password.read(cx).value();
                                        if !value.is_empty() {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                value.to_string(),
                                            ));
                                            AppView::notify(Ok("已复制密码"), window, cx);
                                        }
                                    },
                                ),
                            ),
                    ),
            );

        div()
            .id("connection-form")
            .max_h((window.viewport_size().height - px(150.)).max(px(240.)))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .child(card("基本信息", basic_card, t))
            .child(card("登录凭据", auth_card, t))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div().child(
                            Button::new("options")
                                .ghost()
                                .small()
                                .icon(if self.expanded {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .label("独立连接选项")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.expanded = !this.expanded;
                                    cx.notify();
                                })),
                        ),
                    )
                    .when(self.expanded, |el| {
                        el.child(
                            div()
                                .rounded(theme::R_8)
                                .bg(t.card)
                                .border_1()
                                .border_color(t.line)
                                .p_3()
                                .child(self.options.clone()),
                        )
                    }),
            )
            .when_some(self.error.clone(), |el, error| {
                el.child(error_line(error, t))
            })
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
                            .label("保存连接")
                            .on_click(cx.listener(Self::save_click)),
                    ),
            )
    }
}
