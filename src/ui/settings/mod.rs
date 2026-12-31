mod launchers;
mod projects;
mod transfer;

use super::{controls::*, *};
use nsh_base::{button, theme};
pub(super) use projects::remove_project;

pub(super) fn settings(store: Store) -> impl IntoElement {
    spawn(async move {
        store.login.set(desktop::launch_at_login().await);
    });
    let page = store.page;
    let mut tabs = view()
        .w(px(156.))
        .gap_2()
        .p_3()
        .bg(move || theme().muted)
        .child(
            text("Project Launcher")
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .py_4()
                .px_2(),
        );
    for (label, tab) in [
        ("通用", Page::General),
        ("项目", Page::Projects),
        ("启动器", Page::Launchers),
        ("导入导出", Page::Transfer),
        ("关于", Page::About),
    ] {
        let key = tab.clone();
        let selected = move || match page.get() {
            Page::Excluded | Page::Project(_) => key == Page::Projects,
            Page::Launcher(_) => key == Page::Launchers,
            current => key == current,
        };
        tabs = tabs.child(
            button()
                .on_press(move || page.set(tab.clone()))
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(move || {
                    if selected() {
                        theme().background
                    } else {
                        theme().muted
                    }
                })
                .hover(|s| s.bg(move || theme().border))
                .child(
                    text(label)
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                ),
        );
    }
    view()
        .flex_1()
        .flex_row()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(
            tabs.child(view().flex_1())
                .child(action("显示搜索框", move || store.show(None))),
        )
        .child(
            view()
                .flex_1()
                .p_6()
                .gap_4()
                .child(status(store))
                .child(dynamic(move || match page.get() {
                    Page::General => general(store).into_element(),
                    Page::Projects => projects::projects(store).into_element(),
                    Page::Project(path) => projects::editor(store, path),
                    Page::Excluded => projects::excluded(store).into_element(),
                    Page::Launchers => launchers::launchers(store).into_element(),
                    Page::Launcher(id) => launchers::editor(store, id).into_element(),
                    Page::Transfer => transfer::transfer(store).into_element(),
                    Page::About => about(store).into_element(),
                })),
        )
}

fn general(store: Store) -> impl IntoElement {
    let config = move || store.data.get().config.clone();
    let mut themes = row().child(caption("外观主题"));
    for (mode, label) in [("system", "跟随系统"), ("light", "浅色"), ("dark", "深色")] {
        themes = themes.child(choice(
            label,
            move || config().theme == mode,
            move || {
                store.edit("正在保存…", move |lib| {
                    lib.config.theme = mode.into();
                    Ok(())
                });
            },
        ));
    }
    let mut sorts = row().child(caption("项目排序"));
    for (sort, label) in [
        ("hits", "打开次数"),
        ("last_opened", "最近打开"),
        ("name", "项目名称"),
    ] {
        sorts = sorts.child(choice(
            label,
            move || config().project_sort_by == sort,
            move || {
                store.edit("正在保存…", move |lib| {
                    lib.config.project_sort_by = sort.into();
                    Ok(())
                });
            },
        ));
    }
    let ignore = signal(store.data.get_untracked().config.ignore_dirs.join(", "));
    let depth = signal(store.data.get_untracked().config.scan_depth.to_string());
    scroll().flex_1().child(
        view()
            .gap_5()
            .child(heading("通用设置"))
            .child(themes)
            .child(sorts)
            .child(
                row()
                    .child(caption("登录时启动"))
                    .child(choice(
                        "开机启动",
                        move || store.login.get(),
                        move || {
                            let enable = !store.login.get_untracked();
                            spawn(async move {
                                match desktop::set_launch_at_login(enable).await {
                                    Ok(()) => {
                                        store.login.set(desktop::launch_at_login().await);
                                        store.edit("正在保存…", move |lib| {
                                            lib.config.autostart = enable;
                                            Ok(())
                                        });
                                    }
                                    Err(e) => store
                                        .status
                                        .set(format!("无法更改开机启动，请使用已安装的应用。{e}")),
                                }
                            });
                        },
                    ))
                    .child(
                        text(move || {
                            if store.login.get() {
                                "已启用"
                            } else {
                                "已关闭"
                            }
                        })
                        .text_sm(),
                    ),
            )
            .child(
                row()
                    .justify_between()
                    .child(heading("工作区"))
                    .child(primary("添加工作区", move || {
                        pick_folder(store, false)
                    })),
            )
            .child(dynamic(move || {
                let paths = config().workspaces;
                if paths.is_empty() {
                    return caption("添加代码目录后，自动查找其中的 Git、SVN 和 Mercurial 项目。")
                        .into_element();
                }
                view()
                    .gap_2()
                    .children(paths.into_iter().map(move |path| {
                        row()
                            .child(text(path.clone()).flex_1().truncate().text_sm())
                            .child(action("移除", move || {
                                let path = path.clone();
                                confirm(
                                    "移除工作区？",
                                    "对应的扫描项目将从列表中移除，磁盘文件保持原样。",
                                    "移除",
                                    move || {
                                        store.edit("正在刷新…", move |lib| {
                                            lib.config.workspaces.retain(|p| *p != path);
                                            lib.scan()
                                        });
                                    },
                                );
                            }))
                    }))
                    .into_element()
            }))
            .child(heading("扫描选项"))
            .child(
                row()
                    .child(caption("最大深度"))
                    .child(field(depth, "例如 4")),
            )
            .child(
                row()
                    .child(caption("忽略目录"))
                    .child(field(ignore, "多个目录名用逗号分隔")),
            )
            .child(row().child(primary("保存并扫描", move || {
                let depth = depth.get_untracked();
                let ignore = ignore.get_untracked();
                store.edit("正在扫描…", move |lib| {
                    lib.config.scan_depth = depth.trim().parse().context("扫描深度应为非负整数")?;
                    lib.config.ignore_dirs = ignore
                        .split([',', '，'])
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect();
                    lib.scan()
                });
            }))),
    )
}

fn pick_folder(store: Store, custom: bool) {
    let answer = file_dialog()
        .title(if custom {
            "添加自定义项目"
        } else {
            "添加工作区"
        })
        .open_folder();
    spawn(async move {
        match answer.await {
            Ok(Some(path)) => store.edit("正在添加…", move |lib| {
                if custom {
                    return lib.add_folder(&path);
                }
                let path = path.to_str().context("无效路径")?.to_owned();
                anyhow::ensure!(!lib.config.workspaces.contains(&path), "工作区已存在");
                lib.config.workspaces.push(path);
                lib.scan()
            }),
            Ok(None) => {}
            Err(e) => store.status.set(e),
        }
    });
}

fn about(store: Store) -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .gap_4()
            .child(image(icons::app()).size(px(72.)))
            .child(heading("Project Launcher"))
            .child(caption("快速搜索并打开本地代码项目"))
            .child(caption(concat!("版本  ", env!("CARGO_PKG_VERSION"))))
            .child(updates::controls(store))
            .child(caption("原生界面  NSH 0.12.0  ·  Rust"))
            .child(caption("模糊搜索  nucleo-matcher    并行扫描  Rayon"))
            .child(caption(
                "↑ ↓ 选择项目，回车打开，右方向键或右键显示更多操作。",
            ))
            .child(caption("在启动器中设置全局快捷键，即可随时唤起搜索框。")),
    )
}
