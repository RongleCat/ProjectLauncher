use crate::models::launcher::Launcher;
use anyhow::{Context, Result, ensure};
use std::{
    path::Path,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

#[cfg(target_os = "macos")]
pub const PRESETS: &[(&str, &str)] = &[
    ("Finder", r#"open "{project}""#),
    ("Terminal", r#"open -a Terminal "{project}""#),
];
#[cfg(windows)]
pub const PRESETS: &[(&str, &str)] = &[
    ("Explorer", r#"explorer "{project}""#),
    ("Windows Terminal", r#"wt -d "{project}""#),
    ("CMD", r#"cmd /k cd /d "{project}""#),
    (
        "PowerShell",
        r#"powershell -NoExit -Command "Set-Location -LiteralPath $env:PROJECT_LAUNCHER_PATH""#,
    ),
];
#[cfg(target_os = "linux")]
pub const PRESETS: &[(&str, &str)] = &[("文件管理器", r#"xdg-open "{project}""#)];

#[cfg(not(windows))]
fn custom_command(template: &str, path: &str) -> Command {
    // Pass the folder as a positional parameter. A quote or dollar sign in
    // a project name must never become part of the user's shell script.
    let script = template
        .replace("\"{project}\"", "{project}")
        .replace("'{project}'", "{project}")
        .replace("{project}", "\"$1\"");
    let mut command = Command::new("sh");
    command.args(["-c", &script, "project-launcher", path]);
    command
}

#[cfg(windows)]
fn custom_command(template: &str, path: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let (exe, args) = if let Some(quoted) = template.strip_prefix('"') {
        quoted.split_once('"').unwrap_or((quoted, ""))
    } else {
        template
            .split_once(char::is_whitespace)
            .unwrap_or((template, ""))
    };
    let mut command = Command::new(exe);
    command
        .env("PROJECT_LAUNCHER_PATH", path)
        .raw_arg(args.trim().replace("{project}", path))
        .creation_flags(0x08000000);
    command
}

fn application(app: &str, path: &str) -> Command {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = Command::new("open");
        c.args(["-a", app]);
        c
    };
    #[cfg(not(target_os = "macos"))]
    let mut command = Command::new(app);
    #[cfg(windows)]
    if Path::new(app)
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| {
            n.eq_ignore_ascii_case("wt.exe") || n.eq_ignore_ascii_case("windowsterminal.exe")
        })
    {
        command.arg("-d");
    }
    command.arg(path);
    command
}

pub fn launch(launcher: &Launcher, path: &str) -> Result<()> {
    ensure!(Path::new(path).is_dir(), "项目目录不存在，{path}");
    let mut command = if launcher.is_command {
        let template = launcher.command.as_deref().unwrap_or_default().trim();
        ensure!(!template.is_empty(), "启动命令为空");
        custom_command(template, path)
    } else {
        ensure!(!launcher.path.is_empty(), "应用程序路径为空");
        application(&launcher.path, path)
    };
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("无法启动 {}", launcher.name))?;
    // Drain stderr even for a long-lived editor and reap it when it exits.
    let (send, receive) = std::sync::mpsc::channel();
    thread::spawn(move || {
        use std::io::Read;
        let mut child = child;
        let mut error = Vec::new();
        if let Some(mut stderr) = child.stderr.take() {
            let _ = stderr.by_ref().take(4096).read_to_end(&mut error);
            let _ = std::io::copy(&mut stderr, &mut std::io::sink());
        }
        let _ = send.send((child.wait(), error));
    });
    if let Ok((status, error)) = receive.recv_timeout(Duration::from_millis(300)) {
        let status = status?;
        ensure!(
            status.success(),
            "启动失败（{status}） {}",
            String::from_utf8_lossy(&error).trim()
        );
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn passes_special_characters_literally() {
        let path = "/work/a b's \"notes\" $HOME";
        for argument in ["{project}", "'{project}'", "\"{project}\""] {
            let output = custom_command(&format!("printf %s {argument}"), path)
                .output()
                .unwrap();
            assert_eq!(output.stdout, path.as_bytes());
        }
    }

    #[test]
    fn reports_an_immediate_failure() {
        let launcher = Launcher {
            is_command: true,
            command: Some("echo unavailable >&2; exit 1".into()),
            ..Default::default()
        };
        assert!(
            launch(&launcher, ".")
                .unwrap_err()
                .to_string()
                .contains("unavailable")
        );
    }
}
