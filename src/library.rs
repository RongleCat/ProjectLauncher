use crate::models::{
    cache::CacheData,
    config::Config,
    export::{ExportData, ExportOptions, GeneralSettings, WorkspaceSettings},
    launcher::Launcher,
    project::Project,
};
use crate::{launcher_service, scanner};
use anyhow::{Context, Result, ensure};
use chrono::Utc;
use nsh_core::desktop::Shortcut;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::HashSet,
    fs,
    io::{BufWriter, ErrorKind, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Clone, Default)]
pub struct Library {
    pub config: Config,
    pub cache: CacheData,
    dir: PathBuf,
}

fn read<T: DeserializeOwned + Default>(path: &Path) -> Result<T> {
    match fs::read(path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).with_context(|| format!("无法解析 {}", path.display()))
        }
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(err) => Err(err).with_context(|| format!("无法读取 {}", path.display())),
    }
}

pub fn write(path: &Path, value: &impl Serialize) -> Result<()> {
    let parent = path.parent().context("文件路径无效")?;
    fs::create_dir_all(parent)?;
    let mut temp = NamedTempFile::new_in(parent)?;
    {
        let mut writer = BufWriter::new(temp.as_file_mut());
        serde_json::to_writer_pretty(&mut writer, value)?;
        writer.flush()?;
    }
    temp.as_file().sync_all()?;
    temp.persist(path)
        .with_context(|| format!("无法保存 {}", path.display()))?;
    Ok(())
}

pub fn preview(path: &Path) -> Result<ExportData> {
    let data: ExportData = serde_json::from_slice(&fs::read(path)?).context("无法解析备份文件")?;
    ensure!(data.version == "1.0", "不支持的备份版本 {}", data.version);
    Ok(data)
}

impl Library {
    pub fn load(dir: PathBuf) -> Result<Self> {
        let mut library = Self {
            config: read(&dir.join("config.json"))?,
            cache: read(&dir.join("cache.json"))?,
            dir,
        };
        for launcher in &mut library.config.launchers {
            if launcher.id.is_empty() {
                launcher.id = uuid::Uuid::new_v4().to_string();
            }
        }
        library.normalize();
        Ok(library)
    }

    /// A failed edit never replaces the visible snapshot. Each file is
    /// replaced atomically and the previous config is restored if needed.
    pub fn edit(&self, change: impl FnOnce(&mut Self) -> Result<()>) -> Result<Self> {
        let mut next = self.clone();
        change(&mut next)?;
        next.normalize();
        if next.config.launchers != self.config.launchers {
            validate_launchers(&next.config.launchers)?;
        }
        let config = self.dir.join("config.json");
        let changed = next.config != self.config;
        if changed {
            write(&config, &next.config)?;
        }
        if next.cache != self.cache {
            next.cache.version = env!("CARGO_PKG_VERSION").into();
            if let Err(error) = write(&self.dir.join("cache.json"), &next.cache) {
                if changed {
                    write(&config, &self.config)?;
                }
                return Err(error);
            }
        }
        Ok(next)
    }

    fn normalize(&mut self) {
        let config = &self.config;
        let excluded: HashSet<_> = config.excluded_projects.iter().collect();
        let valid: HashSet<_> = config.launchers.iter().map(|l| &l.id).collect();
        self.cache.projects.retain(|p| !excluded.contains(&p.path));
        for p in &mut self.cache.projects {
            if p.launcher_id.as_ref().is_some_and(|id| !valid.contains(id)) {
                p.launcher_id = None;
            }
        }
        self.cache.projects.sort_by(|a, b| {
            b.top
                .cmp(&a.top)
                .then_with(|| match config.project_sort_by.as_str() {
                    "name" => std::cmp::Ordering::Equal,
                    "last_opened" => b.last_opened.cmp(&a.last_opened),
                    _ => b.hits.cmp(&a.hits),
                })
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.path.cmp(&b.path))
        });
    }

    pub fn scan(&mut self) -> Result<()> {
        self.cache.projects = scanner::scan(&self.config, &self.cache.projects);
        self.cache.last_scan = Utc::now().to_rfc3339();
        Ok(())
    }

    pub fn add_folder(&mut self, path: &Path) -> Result<()> {
        let project = scanner::custom(path)?;
        ensure!(
            !self.cache.projects.iter().any(|p| p.path == project.path),
            "项目已存在"
        );
        self.config.excluded_projects.retain(|p| *p != project.path);
        self.cache.projects.push(project);
        Ok(())
    }

    pub fn project_mut(&mut self, path: &str) -> Result<&mut Project> {
        self.cache
            .projects
            .iter_mut()
            .find(|p| p.path == path)
            .context("项目不存在")
    }

    pub fn launcher(
        &self,
        project: &Project,
        active: Option<&str>,
        explicit: Option<&str>,
    ) -> Option<&Launcher> {
        let launchers = &self.config.launchers;
        let find = |id: &str| launchers.iter().find(|l| l.id == id);
        if let Some(id) = explicit {
            return find(id);
        }
        let shortcut = active.and_then(find);
        shortcut
            .filter(|l| l.is_file_manager())
            .or_else(|| project.launcher_id.as_deref().and_then(find))
            .or(shortcut)
            .or_else(|| launchers.first())
    }

    pub fn launch(&mut self, path: &str, launcher_id: &str) -> Result<()> {
        let launcher = self
            .config
            .launchers
            .iter()
            .find(|l| l.id == launcher_id)
            .context("启动器不存在")?;
        ensure!(
            self.cache.projects.iter().any(|p| p.path == path),
            "项目不存在"
        );
        launcher_service::launch(launcher, path)?;
        let project = self.project_mut(path)?;
        project.hits = project.hits.saturating_add(1);
        project.last_opened = Some(Utc::now().to_rfc3339());
        Ok(())
    }

    pub fn export(&self, options: ExportOptions) -> ExportData {
        let c = &self.config;
        ExportData {
            version: "1.0".into(),
            exported_at: Utc::now().to_rfc3339(),
            general_settings: options.general_settings.then(|| GeneralSettings {
                theme: c.theme.clone(),
                autostart: c.autostart,
                check_updates_on_startup: Some(c.check_updates_on_startup),
                project_sort_by: c.project_sort_by.clone(),
            }),
            workspaces: options.workspaces.then(|| WorkspaceSettings {
                workspaces: c.workspaces.clone(),
                ignore_dirs: c.ignore_dirs.clone(),
                excluded_projects: Some(c.excluded_projects.clone()),
                scan_depth: Some(c.scan_depth),
            }),
            launchers: options.launchers.then(|| c.launchers.clone()),
            cache: options.cache.then(|| self.cache.clone()),
        }
    }

    pub fn import(&mut self, data: ExportData, options: ExportOptions) -> Result<()> {
        ensure!(data.version == "1.0", "不支持的备份版本");
        let c = &mut self.config;
        if let Some(g) = data.general_settings.filter(|_| options.general_settings) {
            c.theme = g.theme;
            c.autostart = g.autostart;
            if let Some(enabled) = g.check_updates_on_startup {
                c.check_updates_on_startup = enabled;
            }
            c.project_sort_by = g.project_sort_by;
        }
        if let Some(ws) = data.workspaces.filter(|_| options.workspaces) {
            c.workspaces = ws.workspaces;
            c.ignore_dirs = ws.ignore_dirs;
            if let Some(excluded) = ws.excluded_projects {
                c.excluded_projects = excluded;
            }
            if let Some(depth) = ws.scan_depth {
                c.scan_depth = depth;
            }
        }
        if let Some(launchers) = data.launchers.filter(|_| options.launchers) {
            c.launchers = launchers;
        }
        if let Some(cache) = data.cache.filter(|_| options.cache) {
            self.cache = cache;
        }
        Ok(())
    }
}

fn validate_launchers(launchers: &[Launcher]) -> Result<()> {
    let mut shortcuts = HashSet::new();
    let mut ids = HashSet::new();
    for l in launchers {
        ensure!(
            !l.id.is_empty() && ids.insert(&l.id),
            "启动器标识为空或重复"
        );
        ensure!(!l.name.trim().is_empty(), "请输入启动器名称");
        if l.is_command {
            ensure!(
                l.command.as_ref().is_some_and(|s| !s.trim().is_empty()),
                "请输入启动命令"
            );
        } else {
            ensure!(!l.path.trim().is_empty(), "请选择应用程序");
        }
        if let Some(key) = &l.shortcut {
            let shortcut = Shortcut::parse(key, cfg!(target_os = "macos"))
                .map_err(|_| anyhow::anyhow!("无效的快捷键 {key}"))?;
            ensure!(
                shortcut.ctrl || shortcut.alt || shortcut.meta || shortcut.shift,
                "请使用组合键"
            );
            ensure!(shortcuts.insert(shortcut), "快捷键重复 {key}");
        }
    }
    Ok(())
}
