use super::cache::CacheData;
use super::launcher::Launcher;
use serde::{Deserialize, Serialize};

/// 导出数据结构
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExportData {
    pub version: String,
    pub exported_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub general_settings: Option<GeneralSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspaces: Option<WorkspaceSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launchers: Option<Vec<Launcher>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache: Option<CacheData>,
}

/// 通用设置
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GeneralSettings {
    pub autostart: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_updates_on_startup: Option<bool>,
    pub theme: String,
    pub project_sort_by: String,
}

/// 工作区设置
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspaceSettings {
    pub workspaces: Vec<String>,
    pub ignore_dirs: Vec<String>,
    #[serde(default)]
    pub excluded_projects: Option<Vec<String>>,
    #[serde(default)]
    pub scan_depth: Option<usize>,
}

/// 导出/导入选项
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Copy, Default)]
pub struct ExportOptions {
    pub general_settings: bool,
    pub workspaces: bool,
    pub launchers: bool,
    pub cache: bool,
}
