use crate::EMBEDDED_ASSETS;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

pub const MANAGED_START: &str = "<!-- forgeflow:start -->";
pub const MANAGED_END: &str = "<!-- forgeflow:end -->";
pub const DEFAULT_LINE_BUDGET: usize = 170;

#[derive(Debug, Clone)]
pub struct AgentsMdResult {
    pub path: PathBuf,
    pub created_from_starter: bool,
    pub updated_existing_block: bool,
    pub line_count: usize,
    pub over_budget: bool,
    pub pointers_written: Vec<PathBuf>,
}

pub fn is_brownfield(root: &Path) -> bool {
    const MANIFESTS: &[&str] = &[
        "package.json",
        "Cargo.toml",
        "go.mod",
        "pyproject.toml",
        "requirements.txt",
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "composer.json",
        "Gemfile",
        "src",
        "app",
    ];
    MANIFESTS.iter().any(|m| root.join(m).exists())
}

pub fn inject_agents_md(
    root: &Path,
    budget: usize,
    write_compat_pointers: bool,
) -> Result<AgentsMdResult> {
    let managed_block = EMBEDDED_ASSETS
        .get_file("templates/AGENTS.managed-block.md")
        .context("Missing embedded AGENTS.managed-block.md")?
        .contents_utf8()
        .context("Invalid UTF-8 in embedded template")?
        .trim()
        .to_string();

    let starter = EMBEDDED_ASSETS
        .get_file("templates/AGENTS.starter.md")
        .context("Missing embedded AGENTS.starter.md")?
        .contents_utf8()
        .context("Invalid UTF-8 in embedded template")?
        .trim_end()
        .to_string();

    let agents_path = root.join("AGENTS.md");
    let (final_content, created_from_starter, updated_existing_block) = if agents_path.exists() {
        let existing = fs::read_to_string(&agents_path)?;
        if let (Some(start_idx), Some(end_idx)) =
            (existing.find(MANAGED_START), existing.find(MANAGED_END))
        {
            if end_idx > start_idx {
                let after_end = end_idx + MANAGED_END.len();
                let mut rebuilt = String::with_capacity(existing.len() + managed_block.len());
                rebuilt.push_str(&existing[..start_idx]);
                rebuilt.push_str(&managed_block);
                rebuilt.push_str(&existing[after_end..]);
                (rebuilt, false, true)
            } else {
                (
                    format!("{}\n\n{}\n", existing.trim_end(), managed_block),
                    false,
                    false,
                )
            }
        } else {
            (
                format!("{}\n\n{}\n", existing.trim_end(), managed_block),
                false,
                false,
            )
        }
    } else {
        (format!("{starter}\n\n{managed_block}\n"), true, false)
    };

    fs::write(&agents_path, &final_content)?;
    let line_count = final_content.lines().count();

    let mut pointers_written = Vec::new();
    if write_compat_pointers {
        let claude_md = root.join("CLAUDE.md");
        if !claude_md.exists() {
            fs::write(
                &claude_md,
                "# Claude Code Context\n\nRead and follow `AGENTS.md` and `.workflow/ACTIVE.md` before making changes.\n",
            )?;
            pointers_written.push(claude_md);
        }

        let cursor_rules_dir = root.join(".cursor").join("rules");
        if root.join(".cursor").exists() {
            fs::create_dir_all(&cursor_rules_dir)?;
            let rule_file = cursor_rules_dir.join("forgeflow.mdc");
            if !rule_file.exists() {
                fs::write(
                    &rule_file,
                    "---\ndescription: ForgeFlow engineering workflow pointer\nalwaysApply: true\n---\nRead and follow `AGENTS.md` and `.workflow/ACTIVE.md` before writing code.\n",
                )?;
                pointers_written.push(rule_file);
            }
        }
    }

    Ok(AgentsMdResult {
        path: agents_path,
        created_from_starter,
        updated_existing_block,
        line_count,
        over_budget: line_count > budget,
        pointers_written,
    })
}

pub fn count_agents_md_lines(root: &Path) -> usize {
    let p = root.join("AGENTS.md");
    fs::read_to_string(p)
        .map(|c| c.lines().count())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn injects_idempotently_without_clobbering_user_rules() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("AGENTS.md");
        fs::write(&path, "# My Custom Repo Rules\n- Always use pnpm.\n").unwrap();

        let first = inject_agents_md(dir.path(), 170, true).unwrap();
        assert!(!first.created_from_starter);
        assert!(!first.updated_existing_block);

        let content1 = fs::read_to_string(&path).unwrap();
        assert!(content1.contains("Always use pnpm."));
        assert!(content1.contains(MANAGED_START));

        let second = inject_agents_md(dir.path(), 170, true).unwrap();
        assert!(second.updated_existing_block);
        let content2 = fs::read_to_string(&path).unwrap();
        assert_eq!(content1, content2);
        assert_eq!(content2.matches(MANAGED_START).count(), 1);
    }
}
