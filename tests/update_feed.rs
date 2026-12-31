//! Exercise the release job and the exact client library together, offline.
use serde_json::{Value, json};
use std::{fs, process::Command};

#[test]
#[ignore = "requires Python 3.11+ and the pinned NSH CLI, run by desktop CI"]
fn release_feed_is_consumable_by_each_desktop_client() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let assets = root.join("release-assets");
    fs::create_dir(&assets)?;
    for file in [
        "nsh.json",
        "Cargo.toml",
        "Cargo.lock",
        ".github/scripts/release.py",
    ] {
        let path = std::path::Path::new(file);
        fs::copy(path, root.join(path.file_name().unwrap()))?;
    }
    let run = |action: &str| {
        Command::new("python3")
            .current_dir(root)
            .env("GITHUB_REPOSITORY", "example/ProjectLauncher")
            .env("VERSION", "1.2.3")
            .args(["release.py", action])
            .status()
    };
    assert!(run("stamp")?.success());
    let app: Value = serde_json::from_slice(&fs::read(root.join("nsh.json"))?)?;
    let mut client: nsh_updater::Config = serde_json::from_value(json!({
        "id": app["id"], "github": app["updater"]["github"], "version": "1.2.2",
    }))?;
    assert_eq!(
        client.manifest_url(),
        "https://github.com/example/ProjectLauncher/releases/latest/download/latest.json"
    );
    fs::write(root.join("notes.md"), "Release notes")?;
    let write = |suffix: &str| {
        fs::write(
            assets.join(format!("Project-Launcher-1.2.3-{suffix}")),
            suffix,
        )
    };
    write("macos-universal.dmg")?;
    let mut platforms = vec![];
    for arch in ["aarch64", "x86_64"] {
        write(&format!("windows-{arch}-setup.exe"))?;
        write(&format!("linux-{arch}.AppImage"))?;
        for os in ["macos", "windows", "linux"] {
            let platform = format!("{os}-{arch}");
            let ext = if os == "windows" { "zip" } else { "tar.gz" };
            let name = format!("{platform}.{ext}");
            platforms.push((platform, name));
        }
    }
    // An incomplete release must never advertise an update.
    assert!(!run("manifest")?.success());
    assert!(!assets.join("latest.json").exists());
    for (_, name) in &platforms {
        write(name)?;
    }
    assert!(run("manifest")?.success());
    let feed = fs::read(assets.join("latest.json"))?;
    for (platform, name) in platforms {
        let update = client.check(&feed, None, &platform)?.expect("new update");
        assert_eq!(update.version, "1.2.3");
        assert_eq!(
            update.url,
            format!(
                "https://github.com/example/ProjectLauncher/releases/download/v1.2.3/Project-Launcher-1.2.3-{name}"
            )
        );
        let hash = update.sha256.unwrap();
        let mut download = nsh_updater::Download::new(&hash, update.size);
        download.update(name.as_bytes())?;
        download.finish()?;
        let mut corrupt = nsh_updater::Download::new(&hash, update.size);
        corrupt.update(&vec![0; name.len()])?;
        assert!(corrupt.finish().is_err());
    }
    client.version = app["version"].as_str().unwrap().to_owned();
    assert!(client.check(&feed, None, "linux-x86_64")?.is_none());
    client.id = "wrong.app".into();
    assert!(client.check(&feed, None, "linux-x86_64").is_err());
    Ok(())
}
