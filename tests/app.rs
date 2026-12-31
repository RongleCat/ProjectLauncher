use nsh_core::{
    platform::Os,
    prelude::{px, size},
};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

fn start(dir: &std::path::Path) -> Headless {
    let mut config = EngineConfig::new(Root::of::<project_launcher::App>());
    config.data_dir = Some(dir.to_owned());
    config.environment.os = Os::MacOs;
    config.viewport = size(px(720.), px(500.));
    Headless::start(config).unwrap()
}

#[test]
fn first_run() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = start(dir.path());
    app.wait_for("还没有项目").unwrap();
    app.press("设置").unwrap();
    app.wait_for("通用设置").unwrap();
}

#[test]
fn manual_update_check_remains_available_when_startup_check_is_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = start(dir.path());
    app.wait_for("设置").unwrap();
    app.press("设置").unwrap();
    app.wait_for("关于").unwrap();
    app.press("关于").unwrap();
    app.wait_for("查看发布页").unwrap();
    app.press("启动时检查更新").unwrap();
    app.wait_for_gone("正在保存…", std::time::Duration::from_secs(2))
        .unwrap();
    let config: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.path().join("config.json")).unwrap()).unwrap();
    assert_eq!(config["check_updates_on_startup"], false);
    app.press("检查更新").unwrap();
    app.wait_for("开发模式下请从发布页下载新版本。").unwrap();
    assert!(!dir.path().join("last-update-check").exists());
}

#[test]
fn add_launcher_and_persist_its_shortcut() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = start(dir.path());
    app.wait_for("设置").unwrap();
    app.press("设置").unwrap();
    app.wait_for("通用设置").unwrap();
    app.press("启动器").unwrap();
    app.press("添加启动器").unwrap();
    app.type_text("例如 VS Code", "Editor").unwrap();
    app.type_text("应用程序路径", "/bin/echo").unwrap();
    app.type_text("例如 Mod+Shift+Space", "Mod+Shift+P")
        .unwrap();
    app.press("保存启动器").unwrap();
    app.wait_for("添加启动器").unwrap();
    app.wait_for("Editor").unwrap();
    let config: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.path().join("config.json")).unwrap()).unwrap();
    assert_eq!(config["launchers"][0]["shortcut"], "Mod+Shift+P");
    app.press("导入导出").unwrap();
    app.wait_for("导出配置").unwrap();
    app.press("关于").unwrap();
    app.wait_for("Project Launcher").unwrap();
}

fn populated(dir: &std::path::Path) -> Headless {
    let projects: Vec<_> = ["Alpha", "Bravo", "Charlie"]
        .iter()
        .map(|name| {
            serde_json::json!({
                "name": name, "path": format!("/work/{name}"), "hits": 0,
                "version_control":"Git", "top":false, "is_custom":false,
                "project_type":"rust"
            })
        })
        .collect();
    let cache = serde_json::json!({"version":"0.1.3","projects":projects,"last_scan":""});
    std::fs::write(dir.join("cache.json"), cache.to_string()).unwrap();
    let mut app = start(dir);
    app.settle();
    app.reopen().unwrap();
    app.wait_for("Alpha").unwrap();
    app
}

#[test]
fn navigate_copy_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = populated(dir.path());
    app.press_key("down").unwrap();
    app.press_key("right").unwrap();
    app.choose_menu_item("复制项目路径").unwrap();
    app.wait_for_gone("Alpha", std::time::Duration::from_secs(2))
        .unwrap();
    assert_eq!(app.screen().clipboard(), Some("/work/Bravo"));
    app.reopen().unwrap();
    app.wait_for("Alpha").unwrap();
    app.type_text("搜索项目名称、别名或路径", "chr").unwrap();
    app.wait_for("1 个项目").unwrap();
    assert!(app.screen().shows("Charlie"));
    app.press_key("escape").unwrap();
    app.wait_for_gone("Charlie", std::time::Duration::from_secs(2))
        .unwrap();
}

#[test]
fn edit_from_context_menu() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = populated(dir.path());
    app.right_click("Bravo").unwrap();
    app.choose_menu_item("项目设置").unwrap();
    app.wait_for("项目别名").unwrap();
    app.type_text("留空清除别名", "测试").unwrap();
    app.press("置顶项目").unwrap();
    app.press("保存项目").unwrap();
    app.wait_for("重置全部记录").unwrap();
    app.press("显示搜索框").unwrap();
    app.wait_for("搜索项目名称、别名或路径").unwrap();
    app.type_text("搜索项目名称、别名或路径", "测试").unwrap();
    app.wait_for("1 个项目").unwrap();
    assert!(app.screen().shows("★  Bravo  (测试)"));
}

#[cfg(unix)]
#[test]
fn enter_launches_and_commits_history_before_dismissing() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("code with spaces");
    std::fs::create_dir(&work).unwrap();
    let cache = serde_json::json!({
        "version":"0.1.3", "last_scan":"", "projects":[{
            "name":"Demo", "path":work, "hits":3, "top":false, "is_custom":true, "version_control":"None"
        }]
    });
    let config = serde_json::json!({
        "launchers":[{"name":"Check", "id":"test", "is_command":true, "command":"test -d \"{project}\""}]
    });
    let cache_path = dir.path().join("cache.json");
    std::fs::write(&cache_path, cache.to_string()).unwrap();
    std::fs::write(dir.path().join("config.json"), config.to_string()).unwrap();
    let mut app = start(dir.path());
    app.settle();
    app.reopen().unwrap();
    app.wait_for("Demo").unwrap();
    app.wait_for("Check").unwrap();
    app.press_key("enter").unwrap();
    app.wait_for_gone("Demo", std::time::Duration::from_secs(3))
        .unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(cache_path).unwrap()).unwrap();
    assert_eq!(saved["projects"][0]["hits"], 4);
    assert!(saved["projects"][0]["last_opened"].is_string());
}

#[test]
fn refreshing_keeps_search_open_and_preserves_filter() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = dir.path().join("workspace");
    std::fs::create_dir_all(workspace.join("Unrelated/.git")).unwrap();
    let config = serde_json::json!({"workspaces":[workspace]});
    std::fs::write(dir.path().join("config.json"), config.to_string()).unwrap();
    let mut app = start(dir.path());
    app.settle();
    app.reopen().unwrap();
    app.wait_for("搜索项目名称、别名或路径").unwrap();
    app.type_text("搜索项目名称、别名或路径", "演示").unwrap();

    std::fs::create_dir_all(workspace.join("演示One/.git")).unwrap();
    app.press("刷新").unwrap();
    assert!(app.screen().dialogs().is_empty());
    app.wait_for("演示One").unwrap();
    app.wait_for("1 个项目").unwrap();

    std::fs::create_dir_all(workspace.join("演示Two/.git")).unwrap();
    app.press_key("mod+r").unwrap();
    assert!(app.screen().dialogs().is_empty());
    app.wait_for("演示Two").unwrap();
    app.wait_for("2 个项目").unwrap();
    assert!(app.screen().shows("演示One"));
    assert!(!app.screen().shows("Unrelated"));
    app.press_key("n").unwrap();
    app.wait_for("1 个项目").unwrap();
    assert!(app.screen().shows("演示One"));
    assert!(!app.screen().shows("演示Two"));
}

#[test]
fn scan_from_settings_and_exclude() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample");
    std::fs::create_dir_all(path.join(".git")).unwrap();
    let config = serde_json::json!({"workspaces":[dir.path()]});
    std::fs::write(dir.path().join("config.json"), config.to_string()).unwrap();
    let mut app = start(dir.path());
    app.settle();
    app.reopen().unwrap();
    app.wait_for("设置").unwrap();
    app.press("设置").unwrap();
    app.wait_for("通用设置").unwrap();
    app.press("项目").unwrap();
    app.press("重新扫描").unwrap();
    app.wait_for("sample").unwrap();
    app.press("sample").unwrap();
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("排除项目".into()));
    app.press("移除项目…").unwrap();
    app.wait_for("共 0 个项目").unwrap();
    app.press("已排除").unwrap();
    app.press("恢复").unwrap();
    app.wait_for("没有已排除的项目").unwrap();
    app.press("返回项目列表").unwrap();
    app.wait_for("sample").unwrap();
}
