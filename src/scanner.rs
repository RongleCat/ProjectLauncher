use crate::models::{
    config::Config,
    project::{Project, VersionControl},
};
use crate::type_detector::TypeDetector;
use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
use walkdir::WalkDir;

fn version_control(path: &Path) -> VersionControl {
    if path.join(".git").exists() {
        VersionControl::Git
    } else if path.join(".svn").exists() {
        VersionControl::Svn
    } else if path.join(".hg").exists() {
        VersionControl::Mercurial
    } else {
        VersionControl::None
    }
}

pub fn custom(path: &Path) -> Result<Project> {
    ensure!(path.is_dir(), "项目目录不存在");
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .context("无效的目录名")?;
    let mut project = Project::new(
        path.to_str().context("无效的路径")?.into(),
        name.into(),
        version_control(path),
    );
    project.is_custom = true;
    project.project_type = TypeDetector::detect(&project.path);
    Ok(project)
}

pub fn scan(config: &Config, previous: &[Project]) -> Vec<Project> {
    let excluded: HashSet<_> = config
        .excluded_projects
        .iter()
        .map(String::as_str)
        .collect();
    let ignored: HashSet<_> = config.ignore_dirs.iter().map(String::as_str).collect();
    let old: HashMap<_, _> = previous.iter().map(|p| (p.path.as_str(), p)).collect();

    let mut projects: Vec<_> = config
        .workspaces
        .par_iter()
        .flat_map(|workspace| {
            WalkDir::new(workspace)
                .max_depth(config.scan_depth)
                .into_iter()
                // Prune entire trees before handing candidates to the workers.
                .filter_entry(|e| {
                    let name = e.file_name().to_string_lossy();
                    e.depth() == 0
                        || (e.file_type().is_dir()
                            && !name.starts_with('.')
                            && !ignored.contains(name.as_ref()))
                })
                .filter_map(Result::ok)
                .par_bridge()
                .filter_map(|entry| {
                    let path = entry.path();
                    let key = path.to_str()?;
                    if excluded.contains(key) {
                        return None;
                    }
                    let vc = version_control(path);
                    if vc == VersionControl::None {
                        return None;
                    }
                    let mut project = match old.get(key) {
                        Some(p) => (*p).clone(),
                        None => Project::new(key.into(), path.file_name()?.to_str()?.into(), vc),
                    };
                    project.version_control = vc;
                    if project.project_type.is_none() {
                        project.project_type = TypeDetector::detect(key);
                    }
                    Some(project)
                })
        })
        .collect();
    projects.extend(
        previous
            .iter()
            .filter(|p| p.is_custom && !excluded.contains(p.path.as_str()))
            .cloned(),
    );
    projects.sort_by(|a, b| a.path.cmp(&b.path));
    projects.dedup_by(|a, b| a.path == b.path);
    projects
}

pub fn detect_all(projects: &mut [Project]) {
    projects
        .par_iter_mut()
        .for_each(|p| p.project_type = TypeDetector::detect(&p.path));
}
