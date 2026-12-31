use super::launcher::Launcher;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub scan_depth: usize,
    pub workspaces: Vec<String>,
    pub ignore_dirs: Vec<String>,
    /// 排除的项目路径列表（重新扫描也不显示）
    pub excluded_projects: Vec<String>,
    pub launchers: Vec<Launcher>,
    pub autostart: bool,
    pub check_updates_on_startup: bool,
    pub theme: String,
    /// 项目列表排序方式: "hits" | "last_opened" | "name"
    pub project_sort_by: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            scan_depth: 4,
            workspaces: Vec::new(),
            ignore_dirs: vec![
                "node_modules".to_string(),
                "dist".to_string(),
                "build".to_string(),
                "target".to_string(),
                ".git".to_string(),
            ],
            excluded_projects: Vec::new(),
            launchers: Vec::new(),
            autostart: false,
            check_updates_on_startup: true,
            theme: "light".to_string(),
            project_sort_by: "hits".to_string(),
        }
    }
}
