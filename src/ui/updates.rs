use super::{controls::*, *};
use nsh_core::runtime::{UpdatePromptOptions, prompt_for_update};
use std::{fs, path::Path, time::Duration};

const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

fn packaged() -> bool {
    app_info().is_some_and(|info| !info.development)
}

fn releases_url() -> String {
    // Release builds set this to the repository that produced the package.
    let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../nsh.json")).expect("invalid nsh.json");
    let repo = manifest["updater"]["github"]
        .as_str()
        .expect("missing updater.github");
    format!("https://github.com/{repo}/releases")
}

// This timestamp limits automatic attempts only. A user-initiated check
// always goes through, even if the last startup check failed offline.
fn start_check(dir: &Path) -> bool {
    let stamp = dir.join("last-update-check");
    let age = fs::metadata(&stamp)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    if age.is_some_and(|age| age < CHECK_INTERVAL) {
        return false;
    }
    let _ = fs::create_dir_all(dir).and_then(|_| fs::write(stamp, []));
    true
}

impl Store {
    pub(super) fn check_updates_on_startup(self) {
        if !packaged()
            || self.load_error
            || !self.data.get_untracked().config.check_updates_on_startup
        {
            return;
        }
        let Some(dir) = data_dir() else { return };
        spawn(async move {
            if blocking(move || start_check(&dir)).await.unwrap_or(false) {
                prompt_for_update(UpdatePromptOptions::default().quiet(true)).await;
            }
        });
    }

    pub(super) fn check_updates(self) {
        if self.update_status.get_untracked().is_some() {
            return;
        }
        if !packaged() {
            self.update_status
                .set(Some("开发模式下请从发布页下载新版本。"));
            return;
        }
        self.update_status.set(Some("正在检查更新…"));
        // Keep the check alive if the user leaves the About page.
        self.owner.run(|| {
            spawn(async move {
                prompt_for_update(UpdatePromptOptions::default()).await;
                self.update_status.set(None);
            });
        });
    }
}

pub(super) fn controls(store: Store) -> impl IntoElement {
    let enabled = move || store.data.get().config.check_updates_on_startup;
    view()
        .gap_2()
        .child(
            row()
                .child(primary("检查更新", move || store.check_updates()))
                .child(action("查看发布页", move || {
                    let opened = open_url(releases_url());
                    spawn(async move {
                        if !opened.await {
                            store
                                .status
                                .set("无法打开发布页，请检查默认浏览器。".into());
                        }
                    });
                }))
                .child(dynamic(move || store.update_status.get().map(caption))),
        )
        .child(
            row()
                .child(choice("启动时检查更新", enabled, move || {
                    store.edit("正在保存…", |lib| {
                        lib.config.check_updates_on_startup = !lib.config.check_updates_on_startup;
                        Ok(())
                    });
                }))
                .child(caption("每 6 小时最多自动检查一次，可随时手动检查。")),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_checks_are_throttled_across_launches() {
        let dir = tempfile::tempdir().unwrap();
        assert!(start_check(dir.path()));
        assert!(!start_check(dir.path()));
        let stamp = fs::File::options()
            .write(true)
            .open(dir.path().join("last-update-check"))
            .unwrap();
        stamp
            .set_modified(std::time::SystemTime::now() - CHECK_INTERVAL)
            .unwrap();
        assert!(start_check(dir.path()));
    }
}
