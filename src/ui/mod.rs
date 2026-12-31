mod controls;
mod icons;
mod palette;
mod settings;
mod updates;

use crate::library::Library;
use anyhow::{Context, Result};
use nsh_core::{
    desktop::{QuitMode, WindowAttributes, WindowKind, WindowPosition},
    element::desktop::{self, MenuItem},
    notifications::{Notification, NotificationPermission},
    prelude::*,
};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
enum Page {
    General,
    Projects,
    Project(String),
    Excluded,
    Launchers,
    Launcher(Option<String>),
    Transfer,
    About,
}

/// The two native windows share this state. Tasks that change data belong
/// to the app so a popup losing focus cannot cancel a write in progress.
#[derive(Clone, Copy)]
struct Store {
    owner: Owner,
    data: Signal<Arc<Library>>,
    busy: Signal<bool>,
    status: Signal<String>,
    page: Signal<Page>,
    search: Signal<bool>,
    active: Signal<Option<String>>,
    login: Signal<bool>,
    update_status: Signal<Option<&'static str>>,
    load_error: bool,
}

pub fn root() -> impl IntoElement {
    let loaded = data_dir()
        .context("找不到应用数据目录")
        .and_then(Library::load);
    let error = loaded.as_ref().err().map(|e| format!("{e:#}"));
    let data = loaded.unwrap_or_default();
    let first = data.config.workspaces.is_empty() && data.cache.projects.is_empty();
    let store = Store {
        owner: Owner::current(),
        data: signal_with(Arc::new(data), SignalEquals::Never),
        busy: signal(false),
        status: signal(error.clone().unwrap_or_default()),
        page: signal(Page::General),
        search: signal(first),
        active: signal(None),
        login: signal(false),
        update_status: signal(None),
        load_error: error.is_some(),
    };
    desktop::set_quit_mode(QuitMode::Explicit);
    desktop::on_reopen(move || store.show(None));
    desktop::set_tray(
        desktop::tray()
            .icon(icons::tray())
            .tooltip("Project Launcher")
            .on_click(move |_| store.show(None))
            .menu([
                MenuItem::new("显示搜索框").on_select(move || store.show(None)),
                MenuItem::new("打开设置").on_select(move || store.settings(Page::General)),
                MenuItem::new("刷新项目缓存").on_select(move || store.rescan()),
                MenuItem::new("检查更新…").on_select(move || {
                    store.settings(Page::About);
                    store.check_updates();
                }),
                MenuItem::separator(),
                MenuItem::new("退出").on_select(desktop::quit),
            ]),
    );
    store.apply_theme();
    store.shortcuts();
    store.check_updates_on_startup();
    // The command palette draws its own shape over the transparent popup.
    let mut popup = WindowAttributes::default();
    popup.transparent = Some(true);
    desktop::window()
        .id("search")
        .title("Project Launcher".to_string())
        .kind(WindowKind::Popup)
        .attributes(popup)
        .default_position(WindowPosition::Center)
        .default_size(size(px(720.0), px(500.0)))
        .open(store.search)
        .on_open_change(move |change| store.search.set(change.open))
        .content(move || palette::palette(store))
}

impl Store {
    fn show(self, launcher: Option<String>) {
        self.active.set(launcher);
        self.search.set(true);
    }

    fn settings(self, page: Page) {
        self.search.set(false);
        self.page.set(page);
        let mut attributes = WindowAttributes::default();
        attributes.min_size = Some(Some(size(px(780.0), px(540.0))));
        desktop::open_window(
            desktop::window()
                .id("settings")
                .title("Project Launcher · 设置".to_owned())
                .default_position(WindowPosition::Center)
                .default_size(size(px(960.0), px(680.0)))
                .attributes(attributes)
                .content(move || settings::settings(self)),
        );
    }

    fn apply_theme(self) {
        set_color_scheme(match self.data.get_untracked().config.theme.as_str() {
            "light" => Appearance::Light,
            "dark" => Appearance::Dark,
            _ => Appearance::System,
        });
    }

    fn shortcuts(self) {
        desktop::unregister_all_global_shortcuts();
        for launcher in &self.data.get_untracked().config.launchers {
            let Some(key) = launcher.shortcut.clone() else {
                continue;
            };
            let id = launcher.id.clone();
            let registered =
                desktop::register_global_shortcut(&key, move || self.show(Some(id.clone())));
            spawn(async move {
                if !registered.await {
                    self.status
                        .set(format!("快捷键 {key} 不可用，请更换组合键"));
                }
            });
        }
    }

    fn edit(
        self,
        label: &'static str,
        change: impl FnOnce(&mut Library) -> Result<()> + Send + 'static,
    ) {
        self.commit(label, change, || {});
    }

    fn commit(
        self,
        label: &'static str,
        change: impl FnOnce(&mut Library) -> Result<()> + Send + 'static,
        done: impl FnOnce() + 'static,
    ) {
        if self.load_error || self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.status.set(label.into());
        self.owner.run(|| {
            spawn(async move {
                let old = self.data.get_untracked();
                let base = old.clone();
                let result = blocking(move || base.edit(change))
                    .await
                    .context("后台任务失败")
                    .and_then(|r| r);
                self.busy.set(false);
                match result {
                    Ok(next) => {
                        let shortcuts = old.config.launchers != next.config.launchers;
                        let theme = old.config.theme != next.config.theme;
                        self.data.set(Arc::new(next));
                        self.status.set(String::new());
                        if theme {
                            self.apply_theme();
                        }
                        if shortcuts {
                            self.shortcuts();
                        }
                        done();
                    }
                    Err(error) => {
                        let message = format!("{error:#}");
                        self.status.set(message.clone());
                        if label == "正在启动…" {
                            notify_error(message).await;
                        }
                    }
                }
            });
        });
    }

    fn rescan(self) {
        self.edit("正在扫描项目…", Library::scan);
    }
}

async fn notify_error(message: String) {
    let mut permission = notification_permission().await;
    if permission == NotificationPermission::Default {
        permission = request_notification_permission().await;
    }
    if permission == NotificationPermission::Granted {
        show_notification(Notification::new(
            "launch-error",
            "Project Launcher",
            message,
        ))
        .await;
    }
}
