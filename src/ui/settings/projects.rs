use super::*;
use crate::{
    models::project::{Project, VersionControl},
    scanner, search,
};
use nsh_base::alert_dialog;

pub(super) fn projects(store: Store) -> impl IntoElement {
    let query = signal(String::new());
    let vcs = signal(None::<VersionControl>);
    let kind = signal(None::<String>);
    let rows = computed(move || {
        let data = store.data.get();
        let projects = &data.cache.projects;
        let mut rows = search::matches(projects, &query.get());
        let vc = vcs.get();
        let ty = kind.get();
        rows.retain(|&i| {
            vc.is_none_or(|v| projects[i].version_control == v)
                && (ty.is_none() || ty == projects[i].project_type)
        });
        rows
    });
    let filter =
        move || {
            let types: std::collections::BTreeSet<_> = store
                .data
                .get_untracked()
                .cache
                .projects
                .iter()
                .filter_map(|p| p.project_type.clone())
                .collect();
            let mut items = vec![MenuItem::new("全部类型").on_select(move || kind.set(None))];
            items.extend(types.into_iter().map(move |name| {
                MenuItem::new(&name).on_select(move || kind.set(Some(name.clone())))
            }));
            drop(desktop::popup_menu(items));
        };
    let mut filters = row();
    for (name, vc) in [
        ("全部", None),
        ("Git", Some(VersionControl::Git)),
        ("SVN", Some(VersionControl::Svn)),
        ("Mercurial", Some(VersionControl::Mercurial)),
        ("文件夹", Some(VersionControl::None)),
    ] {
        filters = filters.child(choice(name, move || vcs.get() == vc, move || vcs.set(vc)));
    }
    view()
        .flex_1()
        .gap_3()
        .child(
            row()
                .child(heading("项目"))
                .child(view().flex_1())
                .child(action("已排除", move || store.page.set(Page::Excluded)))
                .child(action("检测类型", move || {
                    store.edit("正在识别项目…", |lib| {
                        scanner::detect_all(&mut lib.cache.projects);
                        Ok(())
                    })
                }))
                .child(action("重新扫描", move || store.rescan()))
                .child(primary("添加文件夹", move || pick_folder(store, true))),
        )
        .child(
            row()
                .child(field(query, "搜索名称、别名或路径"))
                .child(dynamic(move || {
                    action(kind.get().unwrap_or_else(|| "全部类型 ▾".into()), filter)
                })),
        )
        .child(filters)
        .child(
            list(
                move || rows.with(Vec::len),
                move |pos| {
                    let project = computed(move || {
                        let index = rows.with(|r| r.get(pos.index()).copied())?;
                        store.data.get().cache.projects.get(index).cloned()
                    });
                    button()
                        .h(px(62.))
                        .flex_row()
                        .gap_3()
                        .items_center()
                        .px_2()
                        .rounded_lg()
                        .hover(|s| s.bg(move || theme().muted))
                        .on_press(move || {
                            if let Some(p) = project.get() {
                                store.page.set(Page::Project(p.path));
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
                                        project.get().map(|p| p.display_name()).unwrap_or_default()
                                    })
                                    .truncate()
                                    .text_sm(),
                                )
                                .child(
                                    text(move || project.get().map(|p| p.path).unwrap_or_default())
                                        .truncate()
                                        .text_xs()
                                        .text_color(move || theme().muted_foreground),
                                ),
                        )
                        .child(
                            text(move || project.get().map(|p| p.details()).unwrap_or_default())
                                .text_xs(),
                        )
                        .child(caption("编辑 ›"))
                },
            )
            .flex_1()
            .estimated_item_size(px(62.))
            .empty(caption("暂无匹配项目，可前往通用设置添加工作区。")),
        )
        .child(
            row()
                .justify_between()
                .child(text(move || format!("共 {} 个项目", rows.with(Vec::len))).text_sm())
                .child(action("重置全部记录", move || {
                    confirm(
                        "重置全部打开记录？",
                        "打开次数和最近打开时间将被清空。",
                        "重置",
                        move || {
                            store.edit("正在重置…", |lib| {
                                for project in &mut lib.cache.projects {
                                    project.hits = 0;
                                    project.last_opened = None;
                                }
                                Ok(())
                            });
                        },
                    );
                })),
        )
}

pub(super) fn editor(store: Store, path: String) -> AnyElement {
    let data = store.data.get_untracked();
    let Some(p) = data.cache.projects.iter().find(|p| p.path == path).cloned() else {
        return action("返回项目列表", move || store.page.set(Page::Projects)).into_element();
    };
    let alias = signal(p.alias.clone().unwrap_or_default());
    let pinned = signal(p.top);
    let binding = signal(p.launcher_id.clone());
    let mut launchers = row().flex_wrap().child(choice(
        "跟随默认",
        move || binding.get().is_none(),
        move || binding.set(None),
    ));
    for l in &data.config.launchers {
        let id = stored(l.id.clone());
        launchers = launchers.child(choice(
            l.name.clone(),
            move || binding.get() == Some(id.get()),
            move || binding.set(Some(id.get())),
        ));
    }
    let reset_path = path.clone();
    scroll()
        .flex_1()
        .child(
            view()
                .gap_4()
                .child(
                    row()
                        .justify_between()
                        .child(heading("项目设置"))
                        .child(action("返回项目列表", move || {
                            store.page.set(Page::Projects)
                        })),
                )
                .child(text(p.name.clone()).text_lg())
                .child(caption(path.clone()))
                .child(caption(format!(
                    "{}   ·   {}   ·   最近打开 {}",
                    p.details(),
                    p.project_type.as_deref().unwrap_or("未知类型"),
                    p.last_opened.as_deref().unwrap_or("从未")
                )))
                .child(
                    row()
                        .child(caption("项目别名"))
                        .child(field(alias, "留空清除别名")),
                )
                .child(row().child(choice(
                    "置顶项目",
                    move || pinned.get(),
                    move || pinned.update(|v| *v = !*v),
                )))
                .child(caption("绑定启动器"))
                .child(launchers)
                .child(
                    row()
                        .child(primary("保存项目", move || {
                            let path = path.clone();
                            let alias = alias.get().trim().to_owned();
                            let top = pinned.get();
                            let launcher_id = binding.get();
                            store.commit(
                                "正在保存…",
                                move |lib| {
                                    let p = lib.project_mut(&path)?;
                                    p.alias = (!alias.is_empty()).then_some(alias);
                                    p.top = top;
                                    p.launcher_id = launcher_id;
                                    Ok(())
                                },
                                move || store.page.set(Page::Projects),
                            );
                        }))
                        .child(action("重置打开记录", move || {
                            let path = reset_path.clone();
                            confirm(
                                "重置打开记录？",
                                "此项目的打开次数和最近打开时间将被清空。",
                                "重置",
                                move || {
                                    store.commit(
                                        "正在重置…",
                                        move |lib| {
                                            let p = lib.project_mut(&path)?;
                                            p.hits = 0;
                                            p.last_opened = None;
                                            Ok(())
                                        },
                                        move || store.page.set(Page::Projects),
                                    );
                                },
                            );
                        }))
                        .child(action("移除项目…", move || {
                            remove_project(store, p.clone())
                        })),
                ),
        )
        .into_element()
}

pub(in crate::ui) fn remove_project(store: Store, project: Project) {
    let answer = alert_dialog()
        .title(format!("移除 {}？", project.name))
        .description("仅移除列表记录。重新扫描将找回版本库，选择排除可阻止再次加入。")
        .cancel("cancel", "取消")
        .action("remove", "移除")
        .destructive("exclude", "排除项目")
        .show();
    spawn(async move {
        let Ok(answer) = answer.await else { return };
        let exclude = match answer.action.as_deref() {
            Some("remove") => false,
            Some("exclude") => true,
            _ => return,
        };
        store.commit(
            "正在移除…",
            move |lib| {
                lib.cache.projects.retain(|p| p.path != project.path);
                if exclude {
                    lib.config.excluded_projects.push(project.path);
                }
                Ok(())
            },
            move || store.page.set(Page::Projects),
        );
    });
}

pub(super) fn excluded(store: Store) -> impl IntoElement {
    view()
        .flex_1()
        .gap_4()
        .child(
            row()
                .justify_between()
                .child(heading("已排除的项目"))
                .child(action("返回项目列表", move || {
                    store.page.set(Page::Projects)
                })),
        )
        .child(scroll().flex_1().child(dynamic(move || {
            let paths = store.data.get().config.excluded_projects.clone();
            if paths.is_empty() {
                return caption("没有已排除的项目").into_element();
            }
            view()
                .gap_3()
                .children(paths.into_iter().map(move |path| {
                    row()
                        .child(text(path.clone()).flex_1().text_sm())
                        .child(action("恢复", move || {
                            let path = path.clone();
                            store.edit("正在恢复…", move |lib| {
                                lib.config.excluded_projects.retain(|p| *p != path);
                                lib.scan()
                            });
                        }))
                }))
                .into_element()
        })))
}
