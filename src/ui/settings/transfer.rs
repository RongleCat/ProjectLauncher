use super::*;
use crate::{library, models::export::ExportOptions};

pub(super) fn transfer(store: Store) -> impl IntoElement {
    let general = signal(true);
    let workspaces = signal(true);
    let launchers = signal(true);
    let cache = signal(true);
    let selected = move || ExportOptions {
        general_settings: general.get(),
        workspaces: workspaces.get(),
        launchers: launchers.get(),
        cache: cache.get(),
    };
    let mut options = row().flex_wrap();
    for (label, value) in [
        ("通用设置", general),
        ("工作区和排除项", workspaces),
        ("启动器", launchers),
        ("项目缓存", cache),
    ] {
        options = options.child(choice(
            label,
            move || value.get(),
            move || value.update(|v| *v = !*v),
        ));
    }
    let dialog = || file_dialog().filter(FileFilter::new("JSON", ["json"]));
    let message = signal(String::new());
    let export = move || {
        let options = selected();
        if options == ExportOptions::default() {
            message.set("请至少选择一项".into());
            return;
        }
        let answer = dialog()
            .title("导出配置")
            .file_name("project-launcher.json")
            .save_file();
        spawn(async move {
            let path = match answer.await {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(e) => {
                    message.set(e);
                    return;
                }
            };
            let data = store.data.get_untracked();
            let result = blocking(move || library::write(&path, &data.export(options))).await;
            message.set(match result {
                Ok(Ok(())) => "导出成功".into(),
                Ok(Err(e)) => format!("{e:#}"),
                Err(e) => e.to_string(),
            });
        });
    };
    let import = move || {
        let options = selected();
        if options == ExportOptions::default() {
            message.set("请至少选择一项".into());
            return;
        }
        let answer = dialog().title("选择备份文件").open_file();
        spawn(async move {
            let path = match answer.await {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(e) => {
                    message.set(e);
                    return;
                }
            };
            let data = match blocking(move || library::preview(&path)).await {
                Ok(Ok(data)) => data,
                Ok(Err(e)) => {
                    message.set(format!("{e:#}"));
                    return;
                }
                Err(e) => {
                    message.set(e.to_string());
                    return;
                }
            };
            let mut parts = vec![];
            if options.general_settings && data.general_settings.is_some() {
                parts.push("通用设置".into());
            }
            if let Some(ws) = data.workspaces.as_ref().filter(|_| options.workspaces) {
                parts.push(format!("{} 个工作区", ws.workspaces.len()));
            }
            if let Some(ls) = data.launchers.as_ref().filter(|_| options.launchers) {
                parts.push(format!("{} 个启动器", ls.len()));
            }
            if let Some(c) = data.cache.as_ref().filter(|_| options.cache) {
                parts.push(format!("{} 个项目", c.projects.len()));
            }
            if parts.is_empty() {
                message.set("文件中没有所选内容".into());
                return;
            }
            let detail = format!(
                "备份时间 {}。将替换{}。",
                data.exported_at,
                parts.join("、")
            );
            confirm("确认导入？", &detail, "导入", move || {
                let login = data
                    .general_settings
                    .as_ref()
                    .filter(|_| options.general_settings)
                    .map(|g| g.autostart);
                store.commit(
                    "正在导入…",
                    move |lib| lib.import(data, options),
                    move || {
                        if let Some(enable) = login.filter(|&v| v != store.login.get()) {
                            spawn(async move {
                                if let Err(e) = desktop::set_launch_at_login(enable).await {
                                    store.status.set(format!("已导入，开机启动未生效。{e}"));
                                }
                                store.login.set(desktop::launch_at_login().await);
                            });
                        }
                        if message.try_get().is_some() {
                            message.set("导入成功".into());
                        }
                    },
                );
            });
        });
    };
    view()
        .gap_5()
        .child(heading("导入导出"))
        .child(caption(
            "选择需要备份或恢复的内容，支持旧版 JSON 配置备份。",
        ))
        .child(options)
        .child(
            row()
                .child(primary("导出配置", export))
                .child(action("导入配置", import)),
        )
        .child(caption(
            "导入会覆盖选中的内容。启动器可以执行命令，请仅导入来源可信的备份。",
        ))
        .child(text(move || message.get()).text_sm())
}
