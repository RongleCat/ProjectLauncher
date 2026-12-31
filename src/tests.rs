use crate::{
    library::{Library, preview, write},
    models::{
        export::ExportOptions,
        launcher::Launcher,
        project::{Project, VersionControl},
    },
    search,
};
use std::fs;

fn launcher(name: &str) -> Launcher {
    Launcher {
        id: name.into(),
        name: name.into(),
        path: name.into(),
        ..Default::default()
    }
}

fn project(name: &str) -> Project {
    Project::new(format!("/work/{name}"), name.into(), VersionControl::Git)
}

#[test]
fn desktop_icons_render_from_the_shared_svg() {
    let manifest: serde_json::Value = serde_json::from_str(include_str!("../nsh.json")).unwrap();
    assert_eq!(manifest["icon"], "src/assets/icon.svg");
    let icon = include_bytes!("assets/icon.svg");
    let tray = include_bytes!("assets/tray.svg");
    for (source, side) in [
        (icon.as_slice(), 1024),
        (icon.as_slice(), 16),
        (tray.as_slice(), 22),
    ] {
        let raster = nsh_core::svg::rasterize(source, side).unwrap();
        assert_eq!((raster.width, raster.height), (side, side));
        assert_eq!(raster.pixels[3], 0, "the corner should be transparent");
        assert!(raster.pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
    }
}

#[test]
fn scan_merges_metadata_and_prunes_ignored_trees() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("workspace with spaces");
    let repo = root.join("nested").join("rust app");
    let custom = root.join("manual");
    for path in [
        "nested/rust app/.git",
        "svn/.svn",
        "mercurial/.hg",
        "manual",
        "target/hidden/.git",
        ".ignored/child/.git",
        "excluded/.git",
        "a/b/c/d/e/.git",
    ] {
        fs::create_dir_all(root.join(path))?;
    }
    fs::write(repo.join("Cargo.toml"), "")?;
    let library = Library::load(dir.path().to_owned())?.edit(|lib| {
        lib.config.workspaces = vec![
            root.display().to_string(),
            root.join("nested").display().to_string(),
        ];
        lib.config
            .excluded_projects
            .push(root.join("excluded").display().to_string());
        lib.config.launchers.push(launcher("Editor"));
        lib.add_folder(&custom)?;
        lib.scan()
    })?;
    assert_eq!(library.cache.projects.len(), 4);
    let library = library.edit(|lib| {
        let p = lib.project_mut(repo.to_str().unwrap())?;
        p.hits = 18;
        p.alias = Some("启动器".into());
        p.launcher_id = Some("Editor".into());
        p.top = true;
        p.last_opened = Some("2025-01-01T00:00:00Z".into());
        lib.scan()
    })?;
    let cached = Library::load(dir.path().to_owned())?;
    assert_eq!(library.cache, cached.cache);
    let first = &cached.cache.projects[0];
    assert_eq!(first.project_type.as_deref(), Some("rust"));
    assert_eq!(first.alias.as_deref(), Some("启动器"));
    assert!(first.top && first.hits == 18 && first.last_opened.is_some());
    assert_eq!(first.launcher_id.as_deref(), Some("Editor"));
    assert!(
        cached
            .cache
            .projects
            .iter()
            .any(|p| p.is_custom && p.name == "manual")
    );
    let updated = cached.edit(|lib| {
        lib.config.launchers.clear();
        lib.config.excluded_projects.clear();
        lib.scan()
    })?;
    assert_eq!(updated.cache.projects.len(), 5);
    assert_eq!(updated.cache.projects[0].launcher_id, None);
    Ok(())
}

#[test]
fn old_config_and_selective_backups_round_trip() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    fs::write(
        dir.path().join("config.json"),
        r#"{"workspaces":["/old"],"ignore_dirs":["out"],"theme":"dark","autostart":false,"launchers":[]}"#,
    )?;
    let lib = Library::load(dir.path().to_owned())?;
    assert_eq!(lib.config.scan_depth, 4);
    assert!(lib.config.check_updates_on_startup);
    assert_eq!(lib.config.project_sort_by, "hits");
    let path = dir.path().join("backup.json");
    let options = ExportOptions {
        workspaces: true,
        ..Default::default()
    };
    write(&path, &lib.export(options))?;
    let backup = preview(&path)?;
    assert!(
        backup.cache.is_none() && backup.general_settings.is_none() && backup.launchers.is_none()
    );
    let mut restored = Library::default();
    restored.import(backup, options)?;
    assert_eq!(restored.config.workspaces, lib.config.workspaces);
    assert_eq!(restored.config.theme, "light");
    fs::write(
        &path,
        r#"{"version":"1.0","exported_at":"","workspaces":{"workspaces":["/v1"],"ignore_dirs":[]}}"#,
    )?;
    restored.import(preview(&path)?, options)?;
    assert_eq!(restored.config.workspaces, ["/v1"]);
    fs::write(&path, r#"{"version":"2","exported_at":""}"#)?;
    assert!(preview(&path).is_err());
    fs::write(dir.path().join("config.json"), "broken")?;
    assert!(Library::load(dir.path().to_owned()).is_err());
    assert_eq!(
        fs::read_to_string(dir.path().join("config.json"))?,
        "broken"
    );
    Ok(())
}

#[test]
fn update_preference_round_trips_and_survives_legacy_import() -> anyhow::Result<()> {
    let options = ExportOptions {
        general_settings: true,
        ..Default::default()
    };
    let mut source = Library::default();
    source.config.check_updates_on_startup = false;
    let mut restored = Library::default();
    restored.import(source.export(options), options)?;
    assert!(!restored.config.check_updates_on_startup);
    let legacy = serde_json::from_str(
        r#"{"version":"1.0","exported_at":"",
        "general_settings":{"theme":"dark","autostart":false,"project_sort_by":"hits"}}"#,
    )?;
    restored.import(legacy, options)?;
    assert_eq!(restored.config.theme, "dark");
    assert!(!restored.config.check_updates_on_startup);
    Ok(())
}

#[test]
fn search_prefers_name_or_alias_prefix_and_matches_paths() {
    let mut projects = vec![project("MyProject"), project("Blue"), project("Planet")];
    projects[1].alias = Some("Project launcher".into());
    assert_eq!(search::matches(&projects, "PROJ"), vec![1, 0]);
    assert_eq!(search::matches(&projects, "plnt"), vec![2]);
    assert_eq!(search::matches(&projects, "work/blue"), vec![1]);
    assert_eq!(search::matches(&projects, " "), vec![0, 1, 2]);
}

#[test]
fn launcher_priority() {
    let mut lib = Library::default();
    lib.config.launchers = ["Default", "Bound", "Shortcut", "Finder"]
        .map(launcher)
        .into();
    let mut p = project("demo");
    assert_eq!(lib.launcher(&p, None, None).unwrap().id, "Default");
    assert_eq!(
        lib.launcher(&p, Some("Shortcut"), None).unwrap().id,
        "Shortcut"
    );
    p.launcher_id = Some("Bound".into());
    assert_eq!(
        lib.launcher(&p, Some("Shortcut"), None).unwrap().id,
        "Bound"
    );
    assert_eq!(lib.launcher(&p, Some("Finder"), None).unwrap().id, "Finder");
    assert_eq!(
        lib.launcher(&p, Some("Finder"), Some("Shortcut"))
            .unwrap()
            .id,
        "Shortcut"
    );
}

#[test]
fn conflicting_shortcuts_are_rejected_before_writing() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let lib = Library::load(dir.path().to_owned())?;
    let result = lib.edit(|lib| {
        for (name, key) in [("One", "CommandOrControl+Shift+P"), ("Two", "mod+shift+p")] {
            lib.config.launchers.push(Launcher {
                shortcut: Some(key.into()),
                ..launcher(name)
            });
        }
        Ok(())
    });
    assert!(result.is_err());
    assert!(!dir.path().join("config.json").exists());
    Ok(())
}

#[test]
fn failed_cache_write_restores_config() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let library = Library::load(dir.path().to_owned())?.edit(|lib| {
        lib.config.theme = "dark".into();
        Ok(())
    })?;
    // A directory cannot be replaced by the temporary cache file.
    fs::create_dir(dir.path().join("cache.json"))?;
    let update = library.edit(|lib| {
        lib.config.theme = "light".into();
        lib.cache.projects.push(project("Test"));
        Ok(())
    });
    assert!(update.is_err());
    let saved: crate::models::config::Config =
        serde_json::from_slice(&fs::read(dir.path().join("config.json"))?)?;
    assert_eq!(saved, library.config);
    assert!(library.cache.projects.is_empty());
    Ok(())
}

#[test]
fn pins_win_over_hits_and_recent_open_time() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let lib = Library::load(dir.path().to_owned())?.edit(|lib| {
        let mut p = ["Z", "B", "A"].map(project);
        p[0].top = true;
        p[1].hits = 20;
        p[2].last_opened = Some("2026-01-01T00:00:00Z".into());
        lib.cache.projects = p.into();
        Ok(())
    })?;
    assert_eq!(lib.cache.projects[0].name, "Z");
    assert_eq!(lib.cache.projects[1].name, "B");
    let lib = lib.edit(|lib| {
        lib.config.project_sort_by = "last_opened".into();
        Ok(())
    })?;
    assert_eq!(lib.cache.projects[0].name, "Z");
    assert_eq!(lib.cache.projects[1].name, "A");
    Ok(())
}
