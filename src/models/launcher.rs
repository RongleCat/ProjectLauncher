use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Launcher {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default)]
    pub is_command: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
}

impl Launcher {
    pub fn is_file_manager(&self) -> bool {
        let name = self.name.to_lowercase();
        let cmd = self.command.as_deref().unwrap_or_default().to_lowercase();
        matches!(self.id.as_str(), "finder" | "explorer")
            || ["finder", "explorer", "文件管理"]
                .iter()
                .any(|s| name.contains(s))
            || [
                "open \"{project}\"",
                "explorer ",
                "explorer.exe",
                "nautilus",
                "dolphin",
                "thunar",
                "xdg-open ",
            ]
            .iter()
            .any(|s| cmd.contains(s))
    }
}
