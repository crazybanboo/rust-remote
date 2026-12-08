use super::{AppView, confirm_modal, connection_modal, icon};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, IconName, StyledExt, WindowExt,
    button::{Button, ButtonVariants},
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
        div()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().primary)
            .child(self.name.clone())
    }
}

pub fn row(
    entry: &Connection,
    selected: bool,
    boundary: bool,
    cx: &Context<AppView>,
) -> impl IntoElement {
    let pinned = entry.pinned;
    let accent = cx.theme().primary;
    let border = cx.theme().border;
    let surface = cx.theme().popover;
    let muted = cx.theme().muted_foreground;
    let foreground = cx.theme().foreground;
    let mono = cx.theme().mono_font_family.clone();
    let id = &entry.id;
    let group = SharedString::from(format!("row-{id}"));
    let note = SharedString::from(entry.note.clone());
    let edit = entry.clone();
    let delete = entry.clone();
    let address = entry.address.clone();
    let motion_id = id.clone();
    let drop_id = id.clone();
    let hover_id = id.clone();
    let select_id = id.clone();
    let connect_id = id.clone();
    let pin_id = id.clone();
    let app = cx.entity();
    let element_id = |control| SharedString::from(format!("{control}-{id}"));

    div()
        .id(group.clone())
        .group(group.clone())
        .flex()
        .items_center()
        .gap_3()
        .px_5()
        .py_3()
        .border_color(Hsla::transparent_black())
        .when(boundary, |el| el.border_t_1().border_color(border))
        .bg(if selected {
            accent.opacity(0.14)
        } else {
            surface
        })
        .hover(|style| style.bg(accent.opacity(0.08)))
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            if window.has_active_dialog(cx) {
                return;
            }
            this.select(select_id.clone(), window, cx);
            if event.click_count() == 2 {
                this.connect(&select_id, window, cx);
            }
        }))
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
                Insertion::Before => style.border_t_2().border_color(accent),
                Insertion::After => style.border_b_2().border_color(accent),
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
        .child(
            div()
                .id(element_id("drag"))
                .w_5()
                .flex_none()
                .cursor_grab()
                .text_color(muted)
                .opacity(0.)
                .group_hover(group, |style| style.opacity(1.))
                .child(IconName::Menu)
                .on_drag(
                    DraggedConnection {
                        id: id.clone(),
                        name: entry.name.clone(),
                        pinned,
                        insertion: Rc::default(),
                    },
                    |value, _, _, cx| cx.new(|_| value.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .when(pinned, |el| {
                            el.child(div().text_color(accent).child(IconName::Star))
                        })
                        .child(
                            div()
                                .min_w_0()
                                .font_semibold()
                                .truncate()
                                .child(entry.name.clone()),
                        )
                        .when_some(entry.group.clone(), |el, group| {
                            el.child(
                                div()
                                    .max_w(px(126.))
                                    .px_2()
                                    .rounded_full()
                                    .truncate()
                                    .text_xs()
                                    .text_color(muted)
                                    .bg(accent.opacity(0.10))
                                    .child(group),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .min_w_0()
                        .text_sm()
                        .text_color(muted)
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_color(foreground)
                                .truncate()
                                .child(entry.address.clone()),
                        )
                        .when(!entry.username.is_empty(), |el| {
                            el.child(
                                div()
                                    .font_family(mono)
                                    .truncate()
                                    .child(entry.username.clone()),
                            )
                        })
                        .when(!note.is_empty(), |el| {
                            el.child(
                                div()
                                    .id(element_id("note"))
                                    .min_w_0()
                                    .truncate()
                                    .child(note.clone())
                                    .tooltip(move |window, cx| {
                                        Tooltip::new(note.clone()).build(window, cx)
                                    }),
                            )
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_1()
                .child(
                    icon(
                        element_id("pin"),
                        if pinned {
                            IconName::StarOff
                        } else {
                            IconName::Star
                        },
                        if pinned { "取消置顶" } else { "置顶" },
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        if let Err(error) =
                            this.change(|config| store::toggle_pin(config, &pin_id), cx)
                        {
                            AppView::notify(Err::<String, _>(error), window, cx);
                        }
                    })),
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
                    icon(element_id("edit"), IconName::Settings2, "编辑连接").on_click(
                        move |_, window, cx| {
                            cx.stop_propagation();
                            if window.has_active_dialog(cx) {
                                return;
                            }
                            let (groups, rdp_defaults) = {
                                let config = &app.read(cx).config;
                                (config.groups.clone(), config.rdp_defaults.clone())
                            };
                            connection_modal::open(
                                app.clone(),
                                groups,
                                rdp_defaults,
                                edit.clone(),
                                true,
                                window,
                                cx,
                            );
                        },
                    ),
                )
                .child(
                    icon(element_id("delete"), IconName::Delete, "删除连接").on_click(cx.listener(
                        move |_, _, window, cx| {
                            cx.stop_propagation();
                            if window.has_active_dialog(cx) {
                                return;
                            }
                            let app = cx.entity();
                            let id = delete.id.clone();
                            confirm_modal::open(
                                "删除连接",
                                format!(
                                    "将永久删除「{}」（{}）。此操作无法撤销。",
                                    delete.name, delete.address
                                ),
                                "删除",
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
                        },
                    )),
                )
                .child(
                    Button::new(element_id("connect"))
                        .primary()
                        .label("连接")
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            if event.click_count() > 1 || window.has_active_dialog(cx) {
                                return;
                            }
                            this.select(connect_id.clone(), window, cx);
                            this.connect(&connect_id, window, cx);
                        })),
                ),
        )
}
