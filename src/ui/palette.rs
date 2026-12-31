use super::{controls::*, *};
use crate::{models::project::Project, search};
use nsh_base::{button, input, theme};
use nsh_core::{element::ImageSrc, keymap::When};

const SEARCH: &str = r#"<circle cx="10.5" cy="10.5" r="7"/><path d="m16 16 5 5"/>"#;
const REFRESH: &str =
    r#"<path d="M20 9a8.5 8.5 0 0 0-15-2L3 10m0-6v6h6m-5 5a8.5 8.5 0 0 0 15 2l2-3m0 6v-6h-6"/>"#;
const SETTINGS: &str = r#"<path d="M3 6h5m5 0h8M3 18h9m5 0h4"/><circle cx="10.5" cy="6" r="2.5"/><circle cx="14.5" cy="18" r="2.5"/>"#;
const FOLDER: &str = r#"<path d="M3 7a2 2 0 0 1 2-2h4l3 3h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM3 10h18"/>"#;

fn glyph(paths: &str, size: f32) -> impl IntoElement {
    svg(ImageSrc::svg_markup(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{paths}</svg>"#
    )))
    .size(px(size))
    .text_color(move || theme().muted_foreground)
}

fn tool(label: &'static str, paths: &str, press: impl Fn() + 'static) -> impl IntoElement {
    button()
        .accessibility_label(label)
        .tooltip(
            view()
                .rounded_md()
                .bg(move || theme().primary)
                .px_2()
                .py_1()
                .child(
                    text(label)
                        .text_xs()
                        .text_color(move || theme().primary_foreground),
                ),
        )
        .on_press(press)
        .size(px(30.))
        .items_center()
        .justify_center()
        .rounded_md()
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.65))
        .child(glyph(paths, 17.))
}

fn hint(key: &'static str, label: &'static str) -> impl IntoElement {
    row()
        .gap_1()
        .child(
            view()
                .rounded_sm()
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().card)
                .px_1()
                .h(px(20.))
                .justify_center()
                .child(text(key).text_xs().font_weight(FontWeight::MEDIUM)),
        )
        .child(text(label).text_xs())
}

pub(super) fn palette(store: Store) -> impl IntoElement {
    let query = signal(String::new());
    let selected = signal(0usize);
    let rows = computed(move || search::matches(&store.data.get().cache.projects, &query.get()));
    let count = move || rows.with(Vec::len);
    let at = move |index| {
        rows.with(|rows| rows.get(index).copied())
            .and_then(|i| store.data.get().cache.projects.get(i).cloned())
    };
    let current = move || at(selected.get().min(count().saturating_sub(1)));
    let results = element_ref();
    let reset = move |value: &str| {
        query.set(value.into());
        selected.set(0);
        results.scroll_to_index(0, percentage(0.), px(0.), false);
    };
    for (key, delta) in [("up", -1isize), ("down", 1)] {
        on_key_with(
            key,
            KeyOptions {
                when: When::Always,
                repeat: true,
                ..Default::default()
            },
            move |_| {
                let next = selected
                    .get()
                    .saturating_add_signed(delta)
                    .min(count().saturating_sub(1));
                selected.set(next);
                results.scroll_to_index(next as u32, percentage(0.5), px(0.), false);
            },
        );
    }
    on_key_with(
        "right",
        KeyOptions {
            when: When::Always,
            ..Default::default()
        },
        move |_| {
            if let Some(p) = current() {
                menu(store, p, None);
            }
        },
    );
    let search_input = element_ref();
    let refresh = move || {
        // A native confirmation dialog takes focus and dismisses this popup.
        search_input.focus();
        store.rescan();
    };
    on_key("mod+r", move |_| refresh());
    on_key("mod+,", move |_| store.settings(Page::General));
    let active = move || {
        let data = store.data.get();
        current()
            .and_then(|p| data.launcher(&p, store.active.get().as_deref(), None))
            .map(|l| l.name.clone())
            .unwrap_or_default()
    };

    view()
        .flex_1()
        .rounded_2xl()
        .overflow_hidden()
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .text_color(move || theme().card_foreground)
        .child(
            row()
                .pl_4()
                .pr_3()
                .h(px(56.))
                .border_b_1()
                .border_color(move || theme().border)
                .child(glyph(SEARCH, 19.))
                .child(
                    input()
                        .element_ref(&search_input)
                        .auto_focus(true)
                        .flex_1()
                        .text_base()
                        .py_2()
                        .text_color(move || theme().foreground)
                        .placeholder("搜索项目名称、别名或路径")
                        .value(move || query.get())
                        .on_change(reset)
                        .on_submit(move |_: &str| {
                            if let Some(p) = current() {
                                launch(store, p, None);
                            }
                        }),
                )
                .child(
                    text(active)
                        .max_w(px(150.))
                        .truncate()
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                )
                .child(tool("刷新", REFRESH, refresh))
                .child(tool("设置", SETTINGS, move || {
                    store.settings(Page::General)
                })),
        )
        .child(status(store))
        .child(
            list(count, move |position| {
                let project = computed(move || at(position.index()));
                let chosen = move || selected.get() == position.index();
                view()
                    .px_2()
                    .py(px(2.))
                    .on_context_menu(move |e: &ContextMenuEvent| {
                        if let Some(p) = project.get() {
                            menu(store, p, Some(e.page_position));
                        }
                    })
                    .child(
                        button()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .rounded_lg()
                            .px_3()
                            .h(px(52.))
                            .selected(chosen)
                            .bg(move || {
                                if chosen() {
                                    theme().accent
                                } else {
                                    theme().card
                                }
                            })
                            .on_mouse_enter(move |_: &MouseEvent| selected.set(position.index()))
                            .on_press(move || {
                                if let Some(p) = project.get() {
                                    launch(store, p, None);
                                }
                            })
                            .child(icons::project(move || {
                                project.get().and_then(|p| p.project_type)
                            }))
                            .child(
                                view()
                                    .flex_1()
                                    .gap_1()
                                    .child(
                                        text(move || {
                                            project
                                                .get()
                                                .map(|p| p.display_name())
                                                .unwrap_or_default()
                                        })
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .truncate()
                                        .text_color(move || theme().foreground),
                                    )
                                    .child(
                                        text(move || {
                                            project.get().map(|p| p.path).unwrap_or_default()
                                        })
                                        .text_xs()
                                        .truncate()
                                        .text_color(move || theme().muted_foreground),
                                    ),
                            )
                            .child(
                                text(move || {
                                    project.get().map(|p| p.details()).unwrap_or_default()
                                })
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                            )
                            .child(
                                text(move || if chosen() { "↵" } else { " " })
                                    .w(px(16.))
                                    .text_color(move || theme().muted_foreground),
                            ),
                    )
            })
            .element_ref(&results)
            .estimated_item_size(px(56.))
            .my_1()
            .flex_1()
            .empty(
                view()
                    .items_center()
                    .pt(px(96.))
                    .gap_3()
                    .child(
                        view()
                            .rounded_xl()
                            .bg(move || theme().muted)
                            .p_3()
                            .child(glyph(FOLDER, 24.)),
                    )
                    .child(
                        text(move || {
                            if query.get().is_empty() {
                                "还没有项目"
                            } else {
                                "没有匹配的项目"
                            }
                        })
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                    )
                    .child(
                        text(move || {
                            if query.get().is_empty() {
                                "在设置中添加工作区或自定义文件夹"
                            } else {
                                "试试其他名称、别名或路径"
                            }
                        })
                        .text_sm()
                        .text_color(move || theme().muted_foreground),
                    )
                    .child(primary("管理项目", move || {
                        store.settings(Page::Projects)
                    })),
            ),
        )
        .child(
            row()
                .window_drag(true)
                .px_4()
                .h(px(40.))
                .gap_3()
                .border_t_1()
                .border_color(move || theme().border)
                .text_color(move || theme().muted_foreground)
                .child(
                    text(move || format!("{} 个项目", count()))
                        .text_xs()
                        .flex_1(),
                )
                .child(hint("↑ ↓", "选择"))
                .child(hint("↵", "打开"))
                .child(hint("→", "更多"))
                .child(hint("Esc", "关闭")),
        )
}

fn launch(store: Store, project: Project, explicit: Option<&str>) {
    let data = store.data.get_untracked();
    let Some(launcher) = data.launcher(&project, store.active.get_untracked().as_deref(), explicit)
    else {
        store.settings(Page::Launchers);
        store.status.set("请先添加一个启动器".into());
        return;
    };
    let id = launcher.id.clone();
    store.commit(
        "正在启动…",
        move |lib| lib.launch(&project.path, &id),
        move || store.search.set(false),
    );
}

fn menu(store: Store, project: Project, at: Option<Point<Points>>) {
    let data = store.data.get_untracked();
    let mut items = Vec::new();
    for launcher in &data.config.launchers {
        let id = launcher.id.clone();
        let p = project.clone();
        items.push(
            MenuItem::new(format!("使用 {} 打开", launcher.name))
                .on_select(move || launch(store, p.clone(), Some(&id))),
        );
    }
    if !items.is_empty() {
        items.push(MenuItem::separator());
    }
    let path = project.path.clone();
    items.push(MenuItem::new("复制项目路径").on_select(move || {
        let answer = set_clipboard_text(path.clone());
        spawn(async move {
            if answer.await == ClipboardWrite::Failed {
                store.status.set("无法访问剪贴板".into());
            } else {
                store.search.set(false);
            }
        });
    }));
    let path = project.path.clone();
    items.push(
        MenuItem::new("项目设置").on_select(move || store.settings(Page::Project(path.clone()))),
    );
    items.push(
        MenuItem::new("移除项目…")
            .destructive(true)
            .on_select(move || settings::remove_project(store, project.clone())),
    );
    drop(match at {
        Some(point) => desktop::popup_menu_at(items, point),
        None => desktop::popup_menu(items),
    });
}
