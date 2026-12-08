use super::{
    AppView, confirm_modal, connection_modal, icon,
    theme::{self, Tokens},
};
use gpui::{prelude::*, *};
use gpui_component::{
    Icon, IconName, WindowExt,
    menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use rust_remote_core::{
    model::Connection,
    store::{self, Insertion},
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
struct DraggedConnection {
    id: String,
    name: String,
    pinned: bool,
    insertion: Rc<RefCell<Option<(String, Insertion)>>>,
}

impl DraggedConnection {
    fn insertion_at(&self, id: &str) -> Insertion {
        self.insertion
            .borrow()
            .as_ref()
            .filter(|(target, _)| target == id)
            .map_or(Insertion::Before, |(_, direction)| *direction)
    }
}

impl Render for DraggedConnection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::of(cx);
        div()
            .px_3()
            .py_1p5()
            .rounded(theme::R_8)
            .bg(t.overlay)
            .shadow(theme::elev_float(t))
            .text_size(theme::FS_13)
            .text_color(t.text)
            .child(self.name.clone())
    }
}

fn build_row_menu(menu: PopupMenu, app: Entity<AppView>, entry: Connection) -> PopupMenu {
    let id_connect = entry.id.clone();
    let app_connect = app.clone();
    let address = entry.address.clone();
    let id_pin = entry.id.clone();
    let app_pin = app.clone();
    let pinned = entry.pinned;
    let edit_entry = entry.clone();
    let app_edit = app.clone();
    let delete_entry = entry;
    let app_delete = app;

    menu.min_w(px(168.))
        .item(
            PopupMenuItem::new("连接")
                .icon(IconName::ExternalLink)
                .on_click(move |_, window, cx| {
                    app_connect.update(cx, |this, cx| {
                        this.select(id_connect.clone(), window, cx);
                        this.connect(&id_connect, window, cx);
                    });
                }),
        )
        .item(
            PopupMenuItem::new("复制地址")
                .icon(IconName::Copy)
                .on_click(move |_, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                    AppView::notify(Ok("已复制地址"), window, cx);
                }),
        )
        .item(
            PopupMenuItem::new(if pinned { "取消置顶" } else { "置顶" })
                .icon(if pinned {
                    IconName::StarOff
                } else {
                    IconName::Star
                })
                .on_click(move |_, window, cx| {
                    let result = app_pin.update(cx, |this, cx| {
                        this.change(|config| store::toggle_pin(config, &id_pin), cx)
                    });
                    if let Err(error) = result {
                        AppView::notify(Err::<String, _>(error), window, cx);
                    }
                }),
        )
        .item(
            PopupMenuItem::new("编辑连接")
                .icon(IconName::Settings2)
                .on_click(move |_, window, cx| {
                    if window.has_active_dialog(cx) {
                        return;
                    }
                    let (groups, rdp_defaults) = {
                        let config = &app_edit.read(cx).config;
                        (config.groups.clone(), config.rdp_defaults.clone())
                    };
                    connection_modal::open(
                        app_edit.clone(),
                        groups,
                        rdp_defaults,
                        edit_entry.clone(),
                        true,
                        window,
                        cx,
                    );
                }),
        )
        .separator()
        .item(
            PopupMenuItem::new("删除连接")
                .icon(IconName::Delete)
                .on_click(move |_, window, cx| {
                    if window.has_active_dialog(cx) {
                        return;
                    }
                    let app = app_delete.clone();
                    let id = delete_entry.id.clone();
                    confirm_modal::open(
                        "删除连接",
                        format!(
                            "将永久删除「{}」（{}）。此操作无法撤销。",
                            delete_entry.name, delete_entry.address
                        ),
                        "永久删除",
                        window,
                        cx,
                        move |window, cx| {
                            let result = app.update(cx, |this, cx| {
                                this.change(
                                    |config| {
                                        store::delete(config, &id);
                                        Ok(())
                                    },
                                    cx,
                                )
                            });
                            AppView::notify(result.map(|_| "连接已删除"), window, cx);
                        },
                    );
                }),
        )
}

pub fn row(
    entry: &Connection,
    selected: bool,
    boundary: bool,
    show_group_chip: bool,
    t: Tokens,
    cx: &Context<AppView>,
) -> impl IntoElement {
    let pinned = entry.pinned;
    let id = &entry.id;
    let group = SharedString::from(format!("row-{id}"));
    let note = SharedString::from(entry.note.clone());
    let address = entry.address.clone();
    let motion_id = id.clone();
    let drop_id = id.clone();
    let hover_id = id.clone();
    let select_id = id.clone();
    let connect_id = id.clone();
    let app = cx.entity();
    let menu_entry_ctx = entry.clone();
    let menu_entry_btn = entry.clone();
    let app_menu_ctx = app.clone();
    let app_menu_btn = app.clone();
    let element_id = |control| SharedString::from(format!("{control}-{id}"));

    let row_el = div()
        .id(group.clone())
        .group(group.clone())
        .mx_3()
        .my_0p5()
        .px_2()
        .h(theme::H_ROW)
        .rounded(theme::R_8)
        .flex()
        .items_center()
        .gap_3()
        .cursor_pointer()
        .border_color(Hsla::transparent_black())
        .bg(if selected {
            t.signal_wash
        } else {
            Hsla::transparent_black()
        })
        .hover(move |style| {
            style.bg(if selected {
                t.signal_wash_hover
            } else {
                t.wash
            })
        })
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            if window.has_active_dialog(cx) {
                return;
            }
            this.select(select_id.clone(), window, cx);
            if event.click_count() == 2 {
                this.connect(&select_id, window, cx);
            }
        }))
        .on_drag(
            DraggedConnection {
                id: id.clone(),
                name: entry.name.clone(),
                pinned,
                insertion: Rc::default(),
            },
            |value, _, _, cx| cx.new(|_| value.clone()),
        )
        .on_drag_move::<DraggedConnection>(move |event, window, cx| {
            let position = event.event.position;
            if event.bounds.contains(&position) {
                let direction = if position.y < event.bounds.center().y {
                    Insertion::Before
                } else {
                    Insertion::After
                };
                let mut insertion = event.drag(cx).insertion.borrow_mut();
                if insertion
                    .as_ref()
                    .is_none_or(|(target, prior)| target != &motion_id || *prior != direction)
                {
                    *insertion = Some((motion_id.clone(), direction));
                    window.refresh();
                }
            }
        })
        .drag_over::<DraggedConnection>(move |style, dragged, _, _| {
            if dragged.pinned != pinned || dragged.id == hover_id {
                return style;
            }
            match dragged.insertion_at(&hover_id) {
                Insertion::Before => style.border_t_2().border_color(t.signal),
                Insertion::After => style.border_b_2().border_color(t.signal),
            }
        })
        .can_drop(move |data, _, _| {
            data.downcast_ref::<DraggedConnection>()
                .is_some_and(|drag| drag.pinned == pinned)
        })
        .on_drop(
            cx.listener(move |this, drag: &DraggedConnection, window, cx| {
                let shown = this.shown(cx);
                match this.change(
                    |config| {
                        store::reorder(
                            config,
                            &shown,
                            &drag.id,
                            &drop_id,
                            drag.insertion_at(&drop_id),
                        )
                    },
                    cx,
                ) {
                    Ok(()) => this.select(drag.id.clone(), window, cx),
                    Err(error) => AppView::notify(Err::<String, _>(error), window, cx),
                }
            }),
        )
        // Name column (Regular weight, matching Arke list ergonomics)
        .child(
            div()
                .flex_1()
                .min_w(px(150.))
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .text_color(if pinned { t.signal } else { t.text_subtle })
                        .child(
                            Icon::new(if pinned {
                                IconName::Star
                            } else {
                                IconName::SquareTerminal
                            })
                            .size(px(14.)),
                        ),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_size(theme::FS_13)
                        .text_color(t.text)
                        .truncate()
                        .child(entry.name.clone()),
                )
                .when(show_group_chip, |el| {
                    el.when_some(entry.group.clone(), |el, group_name| {
                        el.child(
                            div()
                                .flex_none()
                                .max_w(px(92.))
                                .px_1p5()
                                .py_0p5()
                                .rounded(theme::R_4)
                                .bg(t.wash)
                                .text_size(theme::FS_11)
                                .text_color(t.text_subtle)
                                .truncate()
                                .child(group_name),
                        )
                    })
                }),
        )
        // Address column (crisp tabular UI font, not heavy monospace)
        .child(
            div()
                .w(px(190.))
                .flex_none()
                .text_size(theme::FS_12)
                .text_color(t.text_muted)
                .truncate()
                .child(entry.address.clone()),
        )
        // Username column
        .child(
            div()
                .w(px(120.))
                .flex_none()
                .text_size(theme::FS_12)
                .text_color(t.text_subtle)
                .truncate()
                .child(entry.username.clone()),
        )
        // Note column
        .child(
            div()
                .id(element_id("note"))
                .flex_1()
                .min_w(px(80.))
                .text_size(theme::FS_12)
                .text_color(t.text_subtle)
                .truncate()
                .child(note.clone())
                .when(!note.is_empty(), |el| {
                    el.tooltip(move |window, cx| Tooltip::new(note.clone()).build(window, cx))
                }),
        )
        // Hover / Selected quiet actions
        .child(
            div()
                .w(px(80.))
                .flex_none()
                .flex()
                .items_center()
                .justify_end()
                .gap_0p5()
                .opacity(if selected { 1. } else { 0. })
                .group_hover(group, |style| style.opacity(1.))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    icon(element_id("connect"), IconName::ExternalLink, "连接").on_click(
                        cx.listener(move |this, event: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            if event.click_count() > 1 || window.has_active_dialog(cx) {
                                return;
                            }
                            this.select(connect_id.clone(), window, cx);
                            this.connect(&connect_id, window, cx);
                        }),
                    ),
                )
                .child(
                    icon(element_id("copy"), IconName::Copy, "复制地址").on_click(
                        move |_, window, cx| {
                            cx.stop_propagation();
                            cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                            AppView::notify(Ok("已复制地址"), window, cx);
                        },
                    ),
                )
                .child(
                    icon(element_id("more"), IconName::Ellipsis, "更多操作")
                        .dropdown_menu_with_anchor(Corner::TopRight, move |menu, _, _| {
                            build_row_menu(menu, app_menu_btn.clone(), menu_entry_btn.clone())
                        }),
                ),
        )
        .context_menu(move |menu, _, _| {
            build_row_menu(menu, app_menu_ctx.clone(), menu_entry_ctx.clone())
        });

    div()
        .id(element_id("row-wrap"))
        .flex()
        .flex_col()
        .when(boundary, |el| {
            el.child(div().h(px(1.)).mx_4().my_1p5().bg(t.line))
        })
        .child(row_el)
}
