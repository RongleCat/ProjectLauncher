use super::*;
use crate::{launcher_service::PRESETS, models::launcher::Launcher};

pub(super) fn launchers(store: Store) -> impl IntoElement {
    view()
        .flex_1()
        .gap_4()
        .child(
            row()
                .justify_between()
                .child(heading("启动器"))
                .child(primary("添加启动器", move || {
                    store.page.set(Page::Launcher(None))
                })),
        )
        .child(caption(
            "列表首项为默认启动器。每个启动器都可以通过独立的全局快捷键唤起搜索。",
        ))
        .child(scroll().flex_1().child(dynamic(move || {
            let data = store.data.get();
            if data.config.launchers.is_empty() {
                return caption("尚未配置启动器").into_element();
            }
            view()
                .gap_3()
                .children(data.config.launchers.iter().enumerate().map(|(i, l)| {
                    let id = stored(l.id.clone());
                    let detail = if l.is_command {
                        l.command.clone().unwrap_or_default()
                    } else {
                        l.path.clone()
                    };
                    let mut item = row()
                        .p_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(move || theme().border)
                        .child(
                            view()
                                .flex_1()
                                .gap_1()
                                .child(text(l.name.clone()).font_weight(FontWeight::MEDIUM))
                                .child(
                                    text(detail)
                                        .text_xs()
                                        .truncate()
                                        .text_color(move || theme().muted_foreground),
                                ),
                        )
                        .child(caption(l.shortcut.clone().unwrap_or_default()));
                    if i == 0 {
                        item = item.child(caption("默认"));
                    } else {
                        item = item.child(action("设为默认", move || {
                            let id = id.get();
                            store.edit("正在保存…", move |lib| {
                                if let Some(index) =
                                    lib.config.launchers.iter().position(|l| l.id == id)
                                {
                                    lib.config.launchers[..=index].rotate_right(1);
                                }
                                Ok(())
                            });
                        }));
                    }
                    item.child(action("编辑", move || {
                        store.page.set(Page::Launcher(Some(id.get())))
                    }))
                    .child(action("删除", move || {
                        let id = id.get();
                        confirm(
                            "删除启动器？",
                            "关联的项目将改用默认启动器。",
                            "删除",
                            move || {
                                store.edit("正在保存…", move |lib| {
                                    lib.config.launchers.retain(|l| l.id != id);
                                    Ok(())
                                });
                            },
                        );
                    }))
                }))
                .into_element()
        })))
}

fn record(shortcut: Signal<String>, event: &KeyEvent, recording: Signal<bool>) {
    if event.key.as_str() == "Escape" {
        recording.set(false);
        return;
    }
    let m = event.modifiers;
    if !(m.holds_shortcut() || m.shift) || event.repeat {
        return;
    }
    let key = event
        .code
        .strip_prefix("Key")
        .or_else(|| event.code.strip_prefix("Digit"))
        .unwrap_or(match event.key.as_str() {
            "Meta" | "Alt" | "Control" | "Shift" => return,
            " " => "Space",
            other => other.strip_prefix("Arrow").unwrap_or(other),
        });
    let mut keys = Vec::new();
    if m.cmd {
        keys.push("Command");
    }
    if m.ctrl {
        keys.push("Ctrl");
    }
    if m.alt {
        keys.push("Alt");
    }
    if m.shift {
        keys.push("Shift");
    }
    keys.push(key);
    shortcut.set(keys.join("+"));
    recording.set(false);
}

pub(super) fn editor(store: Store, id: Option<String>) -> impl IntoElement {
    let data = store.data.get_untracked();
    let original = data
        .config
        .launchers
        .iter()
        .find(|l| Some(&l.id) == id.as_ref())
        .cloned()
        .unwrap_or_default();
    let name = signal(original.name.clone());
    let path = signal(original.path.clone());
    let cmd = signal(original.command.clone().unwrap_or_default());
    let command = signal(original.is_command);
    let shortcut = signal(original.shortcut.clone().unwrap_or_default());
    let recording = signal(false);
    let capture = element_ref();
    let mut presets = row().flex_wrap().child(caption("预设"));
    for &(label, template) in PRESETS {
        presets = presets.child(action(label, move || {
            name.set(label.to_owned());
            cmd.set(template.to_owned());
            command.set(true);
        }));
    }
    let choose = move || {
        let answer = file_dialog().title("选择应用程序").open_file();
        spawn(async move {
            match answer.await {
                Ok(Some(file)) => {
                    if name.get().is_empty() {
                        name.set(
                            file.file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                        );
                    }
                    path.set(file.to_string_lossy().into_owned());
                }
                Ok(None) => {}
                Err(e) => store.status.set(e),
            }
        });
    };
    let save = move || {
        let mut launcher = Launcher {
            name: name.get().trim().to_owned(),
            path: path.get().trim().to_owned(),
            is_command: command.get(),
            command: command.get().then(|| cmd.get().trim().to_owned()),
            shortcut: Some(shortcut.get().trim().to_owned()).filter(|s| !s.is_empty()),
            ..original.clone()
        };
        store.commit(
            "正在保存…",
            move |lib| {
                if launcher.id.is_empty() {
                    launcher.id = uuid::Uuid::new_v4().to_string();
                    lib.config.launchers.push(launcher);
                } else {
                    let current = lib
                        .config
                        .launchers
                        .iter_mut()
                        .find(|l| l.id == launcher.id)
                        .context("找不到要编辑的启动器")?;
                    *current = launcher;
                }
                Ok(())
            },
            move || store.page.set(Page::Launchers),
        );
    };

    scroll().flex_1().child(
        view()
            .gap_5()
            .child(heading(if id.is_some() {
                "编辑启动器"
            } else {
                "新建启动器"
            }))
            .child(presets)
            .child(
                row()
                    .child(caption("名称"))
                    .child(field(name, "例如 VS Code")),
            )
            .child(
                row()
                    .child(choice(
                        "应用程序",
                        move || !command.get(),
                        move || command.set(false),
                    ))
                    .child(choice(
                        "自定义命令",
                        move || command.get(),
                        move || command.set(true),
                    )),
            )
            .child(
                when(command, move || {
                    view()
                        .gap_2()
                        .child(row().child(field(cmd, "code \"{project}\"")))
                        .child(caption("使用 {project} 作为项目路径。仅运行你信任的命令。"))
                })
                .otherwise(move || {
                    row()
                        .child(field(path, "应用程序路径"))
                        .child(action("选择应用", choose))
                }),
            )
            .child(
                row()
                    .child(caption("全局快捷键"))
                    .child(field(shortcut, "例如 Mod+Shift+Space"))
                    .child(action("录制", move || {
                        recording.set(true);
                        capture.focus();
                    }))
                    .child(action("清除", move || {
                        recording.set(false);
                        shortcut.set(String::new());
                    })),
            )
            .child(
                view()
                    .element_ref(&capture)
                    .focusable(true)
                    .capture_keys(move || {
                        if recording.get() {
                            KeyCapture::All
                        } else {
                            KeyCapture::None
                        }
                    })
                    .on_key_down(move |event: &KeyEvent| {
                        if recording.get() {
                            record(shortcut, event, recording);
                        }
                    })
                    .child(
                        text(move || {
                            if recording.get() {
                                "请按下组合键，Esc 取消"
                            } else {
                                "Mod 在 macOS 对应 Command，在 Windows 对应 Ctrl。"
                            }
                        })
                        .text_sm()
                        .text_color(move || theme().muted_foreground),
                    ),
            )
            .child(
                row()
                    .child(primary("保存启动器", save))
                    .child(action("取消", move || store.page.set(Page::Launchers))),
            ),
    )
}
