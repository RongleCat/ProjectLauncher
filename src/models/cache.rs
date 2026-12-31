use super::project::Project;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct CacheData {
    pub projects: Vec<Project>,
    pub last_scan: String,
    pub version: String,
}
