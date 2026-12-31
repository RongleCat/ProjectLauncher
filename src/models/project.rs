use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub name: String,
    pub path: String,
    pub project_type: Option<String>,
    pub version_control: VersionControl,
    pub hits: u32,
    pub launcher_id: Option<String>,
    pub top: bool,
    pub is_custom: bool,
    pub last_opened: Option<String>,
    pub alias: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Copy, Default)]
pub enum VersionControl {
    Git,
    Svn,
    Mercurial,
    #[default]
    None,
}

impl Project {
    pub fn new(path: String, name: String, vc: VersionControl) -> Self {
        Self {
            name,
            path,
            project_type: None,
            version_control: vc,
            hits: 0,
            launcher_id: None,
            top: false,
            is_custom: false,
            last_opened: None,
            alias: None,
        }
    }
}

impl Project {
    pub fn display_name(&self) -> String {
        let prefix = if self.top { "★  " } else { "" };
        let alias = self
            .alias
            .as_deref()
            .map(|a| format!("  ({a})"))
            .unwrap_or_default();
        format!("{prefix}{}{alias}", self.name)
    }

    pub fn details(&self) -> String {
        let vcs = match self.version_control {
            VersionControl::Git => "Git",
            VersionControl::Svn => "SVN",
            VersionControl::Mercurial => "Mercurial",
            VersionControl::None => "文件夹",
        };
        format!("{vcs}   ·   {} 次", self.hits)
    }
}
