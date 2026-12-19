use crate::agents_md::count_agents_md_lines;
use crate::config::ProjectConfig;
use crate::tracker::load_projected_items;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisteredProject {
    pub name: String,
    pub path: PathBuf,
    pub depth: String,
    pub indexer_mode: String,
    pub agents_md_lines: usize,
    pub agents_md_budget: usize,
    pub active_items: usize,
    pub shipped_items: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub last_synced_at: DateTime<Utc>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ProjectRegistry {
    pub projects: Vec<RegisteredProject>,
}

impl ProjectRegistry {
    pub fn registry_path() -> Result<PathBuf> {
        let base = dirs::config_dir()
            .or_else(dirs::home_dir)
            .context("Could not determine config directory")?;
        Ok(base.join("forgeflow").join("projects.json"))
    }

    pub fn load() -> Result<Self> {
        let path = Self::registry_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(&path)?;
        let reg: Self = serde_json::from_str(&raw).unwrap_or_default();
        Ok(reg)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::registry_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(self)?;
        fs::write(&path, body)?;
        Ok(())
    }

    pub fn register_project(root: &Path, cfg: &ProjectConfig) -> Result<RegisteredProject> {
        let canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let items = load_projected_items(root).unwrap_or_default();
        let shipped = items
            .iter()
            .filter(|i| i.phase == "done" || i.status == "done")
            .count();
        let active = items.len().saturating_sub(shipped);

        let mut reg = Self::load()?;
        let existing_tags = reg
            .projects
            .iter()
            .find(|p| p.path == canonical)
            .map(|p| p.tags.clone())
            .unwrap_or_default();
        let entry = RegisteredProject {
            name: cfg.project_name.clone(),
            path: canonical.clone(),
            depth: cfg.depth.as_str().to_string(),
            indexer_mode: cfg.indexer_mode.as_str().to_string(),
            agents_md_lines: count_agents_md_lines(root),
            agents_md_budget: cfg.agents_md_budget,
            active_items: active,
            shipped_items: shipped,
            tags: existing_tags,
            last_synced_at: Utc::now(),
        };

        if let Some(existing) = reg.projects.iter_mut().find(|p| p.path == canonical) {
            *existing = entry.clone();
        } else {
            reg.projects.push(entry.clone());
        }
        reg.save()?;
        Ok(entry)
    }
}
