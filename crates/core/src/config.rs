use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkflowDepth {
    Prototype,
    Alpha,
    Beta,
    Ga,
}

impl WorkflowDepth {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Prototype => "Prototype",
            Self::Alpha => "Alpha",
            Self::Beta => "Beta",
            Self::Ga => "GA",
        }
    }
}

impl std::str::FromStr for WorkflowDepth {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_lowercase().as_str() {
            "prototype" | "proto" => Ok(Self::Prototype),
            "alpha" => Ok(Self::Alpha),
            "beta" => Ok(Self::Beta),
            "ga" | "production" | "prod" => Ok(Self::Ga),
            other => {
                anyhow::bail!("Unknown workflow depth: {other} (expected prototype|alpha|beta|ga)")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IndexerMode {
    Disabled,
    TextOnly,
    Multimodal,
}

impl IndexerMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::TextOnly => "text-only (EmbeddingGemma 2 q8 text)",
            Self::Multimodal => "multimodal (EmbeddingGemma 2 q8 text+image)",
        }
    }
}

impl std::str::FromStr for IndexerMode {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_lowercase().as_str() {
            "none" | "disabled" | "off" => Ok(Self::Disabled),
            "text" | "text-only" | "low" => Ok(Self::TextOnly),
            "multimodal" | "images" | "full" => Ok(Self::Multimodal),
            other => anyhow::bail!(
                "Unknown indexer mode: {other} (expected disabled|text-only|multimodal)"
            ),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectConfig {
    pub project_name: String,
    pub depth: WorkflowDepth,
    pub workflow_dir: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_dir: Option<String>,
    pub agents_md_budget: usize,
    pub active_md_max_lines: usize,
    pub indexer_mode: IndexerMode,
    pub embedding_dim: usize,
    pub installed_agents: Vec<String>,
    pub brownfield: bool,
}

impl ProjectConfig {
    pub fn new(project_name: impl Into<String>, brownfield: bool) -> Self {
        Self {
            project_name: project_name.into(),
            depth: WorkflowDepth::Alpha,
            workflow_dir: ".workflow".to_string(),
            context_dir: None,
            agents_md_budget: 170,
            active_md_max_lines: 120,
            indexer_mode: IndexerMode::Disabled,
            embedding_dim: 256,
            installed_agents: Vec::new(),
            brownfield,
        }
    }

    /// Resolve the active human-facing context directory (e.g. `context/`).
    /// Returns the explicit `context_dir` when configured, or auto-detects a
    /// top-level `context/` folder if it exists.
    pub fn resolved_context_dir(&self, root: &Path) -> Option<String> {
        if let Some(dir) = self
            .context_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(dir.trim_end_matches('/').replace('\\', "/"));
        }
        let default_ctx = root.join("context");
        if matches!(fs::symlink_metadata(&default_ctx), Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink())
        {
            Some("context".to_string())
        } else {
            None
        }
    }

    pub fn config_path(root: &Path) -> PathBuf {
        root.join(".workflow").join("config.json")
    }

    pub fn load(root: &Path) -> Result<Self> {
        let path = Self::config_path(root);
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        let cfg: Self = serde_json::from_str(&raw)?;
        Ok(cfg)
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        let path = Self::config_path(root);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(self)?;
        fs::write(&path, body)?;
        Ok(())
    }
}
