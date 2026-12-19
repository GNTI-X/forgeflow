use crate::{EMBEDDED_ASSETS, SKILL_NAMES};
use anyhow::{Context, Result};
use include_dir::{Dir, DirEntry};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CodingAgent {
    Universal,
    ClaudeCode,
    OpenCode,
    Antigravity,
    Cursor,
    Codex,
    GeminiCli,
    Windsurf,
    Cline,
}

impl CodingAgent {
    pub fn all() -> &'static [CodingAgent] {
        &[
            Self::Universal,
            Self::ClaudeCode,
            Self::OpenCode,
            Self::Antigravity,
            Self::Cursor,
            Self::Codex,
            Self::GeminiCli,
            Self::Windsurf,
            Self::Cline,
        ]
    }

    pub fn slug(&self) -> &'static str {
        match self {
            Self::Universal => "universal",
            Self::ClaudeCode => "claude-code",
            Self::OpenCode => "opencode",
            Self::Antigravity => "antigravity",
            Self::Cursor => "cursor",
            Self::Codex => "codex",
            Self::GeminiCli => "gemini-cli",
            Self::Windsurf => "windsurf",
            Self::Cline => "cline",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Universal => "Universal (.agents/skills)",
            Self::ClaudeCode => "Claude Code",
            Self::OpenCode => "OpenCode",
            Self::Antigravity => "Antigravity",
            Self::Cursor => "Cursor",
            Self::Codex => "OpenAI Codex",
            Self::GeminiCli => "Gemini CLI",
            Self::Windsurf => "Windsurf",
            Self::Cline => "Cline",
        }
    }

    pub fn project_skills_dir(&self, root: &Path) -> PathBuf {
        match self {
            Self::Universal | Self::Codex => root.join(".agents").join("skills"),
            Self::ClaudeCode => root.join(".claude").join("skills"),
            Self::OpenCode => root.join(".opencode").join("skills"),
            Self::Antigravity => root.join(".agent").join("skills"),
            Self::Cursor => root.join(".cursor").join("skills"),
            Self::GeminiCli => root.join(".gemini").join("skills"),
            Self::Windsurf => root.join(".windsurf").join("skills"),
            Self::Cline => root.join(".clinerules").join("skills"),
        }
    }

    pub fn global_skills_dir(&self, home: &Path) -> PathBuf {
        match self {
            Self::Universal | Self::Codex => home.join(".agents").join("skills"),
            Self::ClaudeCode => home.join(".claude").join("skills"),
            Self::OpenCode => home.join(".config").join("opencode").join("skills"),
            Self::Antigravity => home.join(".gemini").join("antigravity").join("skills"),
            Self::Cursor => home.join(".cursor").join("skills"),
            Self::GeminiCli => home.join(".gemini").join("skills"),
            Self::Windsurf => home.join(".codeium").join("windsurf").join("skills"),
            Self::Cline => home.join(".cline").join("skills"),
        }
    }
}

impl std::str::FromStr for CodingAgent {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_lowercase().as_str() {
            "universal" | "agents" => Ok(Self::Universal),
            "claude" | "claude-code" => Ok(Self::ClaudeCode),
            "opencode" | "open-code" => Ok(Self::OpenCode),
            "antigravity" | "anti-gravity" => Ok(Self::Antigravity),
            "cursor" => Ok(Self::Cursor),
            "codex" => Ok(Self::Codex),
            "gemini" | "gemini-cli" => Ok(Self::GeminiCli),
            "windsurf" => Ok(Self::Windsurf),
            "cline" => Ok(Self::Cline),
            other => anyhow::bail!("Unknown coding agent: {other}"),
        }
    }
}

pub fn detect_agents(root: &Path) -> Vec<CodingAgent> {
    let mut found = vec![CodingAgent::Universal];
    let home = dirs::home_dir();

    let checks: &[(CodingAgent, &[&str], &[&str])] = &[
        (
            CodingAgent::ClaudeCode,
            &[".claude", "CLAUDE.md"],
            &[".claude"],
        ),
        (
            CodingAgent::OpenCode,
            &[".opencode", "opencode.json"],
            &[".config/opencode"],
        ),
        (
            CodingAgent::Antigravity,
            &[".agent"],
            &[".gemini/antigravity"],
        ),
        (
            CodingAgent::Cursor,
            &[".cursor", ".cursorrules"],
            &[".cursor"],
        ),
        (CodingAgent::Codex, &[".codex"], &[".codex"]),
        (CodingAgent::GeminiCli, &[".gemini"], &[".gemini"]),
        (
            CodingAgent::Windsurf,
            &[".windsurf", ".windsurfrules", ".devin"],
            &[".codeium/windsurf", ".devin"],
        ),
        (CodingAgent::Cline, &[".clinerules"], &[".cline"]),
    ];

    for (agent, local_markers, home_markers) in checks {
        let local_hit = local_markers.iter().any(|m| root.join(m).exists());
        let home_hit = home
            .as_ref()
            .map(|h| home_markers.iter().any(|m| h.join(m).exists()))
            .unwrap_or(false);
        if local_hit || home_hit {
            found.push(*agent);
        }
    }

    found
}

fn write_embedded_dir(dir: &Dir<'_>, dest: &Path, prefix: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for entry in dir.entries() {
        match entry {
            DirEntry::Dir(subdir) => write_embedded_dir(subdir, dest, prefix)?,
            DirEntry::File(file) => {
                let rel = file.path().strip_prefix(prefix).with_context(|| {
                    format!("Unexpected embedded asset path: {}", file.path().display())
                })?;
                let out_path = dest.join(rel);
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&out_path, file.contents())?;
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct InstallReport {
    pub installed_agents: Vec<CodingAgent>,
    pub skill_count: usize,
    pub target_dirs: Vec<PathBuf>,
    pub hooks_written: Vec<PathBuf>,
}

pub fn install_skills(
    root: &Path,
    agents: &[CodingAgent],
    global: bool,
    with_hooks: bool,
) -> Result<InstallReport> {
    let home = dirs::home_dir().context("Unable to resolve home directory")?;
    let mut target_dirs = Vec::new();
    let mut hooks_written = Vec::new();

    for agent in agents {
        let dest_root = if global {
            agent.global_skills_dir(&home)
        } else {
            agent.project_skills_dir(root)
        };

        if target_dirs.contains(&dest_root) {
            continue;
        }

        for skill in SKILL_NAMES {
            let embedded_path = format!("skills/{skill}");
            let embedded_dir = EMBEDDED_ASSETS
                .get_dir(&embedded_path)
                .with_context(|| format!("Missing embedded skill directory: {embedded_path}"))?;

            let out_dir = dest_root.join(skill);
            write_embedded_dir(embedded_dir, &out_dir, Path::new(&embedded_path))?;
        }

        target_dirs.push(dest_root);
    }

    if with_hooks && !global {
        if agents.contains(&CodingAgent::ClaudeCode) {
            if let Some(p) = merge_claude_hooks(root)? {
                hooks_written.push(p);
            }
        }
        if let Some(p) = install_git_post_commit_hook(root)? {
            hooks_written.push(p);
        }
    }

    Ok(InstallReport {
        installed_agents: agents.to_vec(),
        skill_count: SKILL_NAMES.len(),
        target_dirs,
        hooks_written,
    })
}

/// Merge ForgeFlow's SessionStart/PostToolUse hooks into `.claude/settings.json`
/// without clobbering user-authored settings or hooks. Idempotent.
fn merge_claude_hooks(root: &Path) -> Result<Option<PathBuf>> {
    let asset = EMBEDDED_ASSETS
        .get_file("hooks/claude-hooks.json")
        .context("Missing embedded hooks/claude-hooks.json")?;
    let snippet: serde_json::Value = serde_json::from_slice(asset.contents())?;
    let snippet_hooks = match snippet.get("hooks").and_then(|h| h.as_object()) {
        Some(h) => h.clone(),
        None => return Ok(None),
    };

    let claude_dir = root.join(".claude");
    let path = claude_dir.join("settings.json");
    let mut settings: serde_json::Value = if path.exists() {
        match serde_json::from_str(&fs::read_to_string(&path)?) {
            Ok(v) => v,
            // Never clobber settings we cannot parse (e.g. JSONC with comments).
            Err(_) => return Ok(None),
        }
    } else {
        serde_json::json!({})
    };
    let Some(obj) = settings.as_object_mut() else {
        return Ok(None);
    };
    let hooks_val = obj
        .entry("hooks".to_string())
        .or_insert_with(|| serde_json::json!({}));
    let Some(hooks_obj) = hooks_val.as_object_mut() else {
        return Ok(None);
    };

    for (event, entries) in snippet_hooks {
        let arr = hooks_obj
            .entry(event)
            .or_insert_with(|| serde_json::json!([]));
        if let Some(list) = arr.as_array_mut() {
            let already = list.iter().any(|e| e.to_string().contains("forgeflow"));
            if !already {
                if let Some(new_entries) = entries.as_array() {
                    list.extend(new_entries.iter().cloned());
                }
            }
        }
    }

    fs::create_dir_all(&claude_dir)?;
    fs::write(&path, serde_json::to_string_pretty(&settings)? + "\n")?;
    Ok(Some(path))
}

/// Install a real executable `.git/hooks/post-commit` hook (not `.forgeflow.sh`,
/// which git never executes). Appends to an existing non-ForgeFlow hook instead
/// of clobbering it. Idempotent.
fn install_git_post_commit_hook(root: &Path) -> Result<Option<PathBuf>> {
    let git_hooks = root.join(".git").join("hooks");
    if !git_hooks.exists() {
        return Ok(None);
    }
    let hook_path = git_hooks.join("post-commit");
    let asset = EMBEDDED_ASSETS
        .get_file("hooks/post-commit.sh")
        .context("Missing embedded hooks/post-commit.sh")?;
    let script = String::from_utf8_lossy(asset.contents()).to_string();
    let body = script
        .lines()
        .filter(|l| !l.starts_with("#!"))
        .collect::<Vec<_>>()
        .join("\n");

    if hook_path.exists() {
        let existing = fs::read_to_string(&hook_path)?;
        if !existing.contains("forgeflow") {
            let appended = format!(
                "{}\n# forgeflow:start\n{}\n# forgeflow:end\n",
                existing.trim_end(),
                body
            );
            fs::write(&hook_path, appended)?;
        }
    } else {
        fs::write(&hook_path, &script)?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&hook_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&hook_path, perms)?;
    }

    Ok(Some(hook_path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn installs_all_thirteen_skills_for_multiple_agents() {
        let dir = tempdir().unwrap();
        let report = install_skills(
            dir.path(),
            &[
                CodingAgent::Universal,
                CodingAgent::OpenCode,
                CodingAgent::Antigravity,
                CodingAgent::ClaudeCode,
            ],
            false,
            true,
        )
        .unwrap();

        assert_eq!(report.skill_count, 13);
        assert!(dir.path().join(".agents/skills/scope/SKILL.md").exists());
        let onboard =
            fs::read_to_string(dir.path().join(".agents/skills/onboard/SKILL.md")).unwrap();
        assert!(onboard.contains("No placeholders or boilerplate"));
        assert!(onboard.contains(".workflow/scope/scope.md"));
        assert!(dir.path().join(".agents/skills/audit/SKILL.md").exists());
        assert!(dir
            .path()
            .join(".opencode/skills/architect/SKILL.md")
            .exists());
        assert!(dir.path().join(".agent/skills/sync/SKILL.md").exists());
        assert!(dir.path().join(".claude/skills/debug/SKILL.md").exists());
        assert!(dir
            .path()
            .join(".agents/skills/security-audit/SKILL.md")
            .exists());
        assert!(dir
            .path()
            .join(".opencode/skills/security-audit/advise.cjs")
            .exists());
        assert!(dir
            .path()
            .join(".claude/skills/security-audit/unit-review/verify.md")
            .exists());
        assert!(dir
            .path()
            .join(".agent/skills/security-audit/LICENSE")
            .exists());
        let security_skill =
            fs::read_to_string(dir.path().join(".agents/skills/security-audit/SKILL.md")).unwrap();
        assert!(security_skill.contains(".workflow/security/"));
        assert!(security_skill.contains("ForgeFlow integration"));

        // Claude hooks are merged into the real settings file.
        let claude = fs::read_to_string(dir.path().join(".claude/settings.json")).unwrap();
        assert!(claude.contains("forgeflow status --compact"));
        assert!(claude.contains("forgeflow index --quiet --changed-only"));

        // MCP configs are wired into each agent's real config files.
        let report = crate::mcp_config::install_mcp_configs(
            dir.path(),
            &[CodingAgent::OpenCode, CodingAgent::ClaudeCode],
            false,
        )
        .unwrap();
        assert_eq!(report.configured(), 2);
        let oc = fs::read_to_string(dir.path().join("opencode.json")).unwrap();
        assert!(oc.contains("\"forgeflow\""));
        assert!(oc.contains("\"mcp\""));
        assert!(oc.contains(".workflow/ACTIVE.md"));
        let mcp = fs::read_to_string(dir.path().join(".mcp.json")).unwrap();
        assert!(mcp.contains("\"forgeflow\""));
        assert!(mcp.contains("\"mcp\""));
    }

    #[test]
    fn hook_merges_preserve_user_content_and_are_idempotent() {
        let dir = tempdir().unwrap();

        // Pre-existing user settings, OpenCode config, and git hook.
        fs::create_dir_all(dir.path().join(".claude")).unwrap();
        fs::write(
            dir.path().join(".claude/settings.json"),
            r#"{"model":"opus","hooks":{"PostToolUse":[{"matcher":"Write","hooks":[{"type":"command","command":"echo user"}]}]}}"#,
        )
        .unwrap();
        fs::write(
            dir.path().join("opencode.json"),
            r#"{"model":"x","mcp":{"servers":{"other":{"type":"local","command":["other"]}}}}"#,
        )
        .unwrap();
        fs::create_dir_all(dir.path().join(".git/hooks")).unwrap();
        fs::write(
            dir.path().join(".git/hooks/post-commit"),
            "#!/bin/sh\necho user-hook\n",
        )
        .unwrap();

        let agents = [CodingAgent::ClaudeCode, CodingAgent::OpenCode];
        install_skills(dir.path(), &agents, false, true).unwrap();
        crate::mcp_config::install_mcp_configs(dir.path(), &agents, false).unwrap();
        let first_claude = fs::read_to_string(dir.path().join(".claude/settings.json")).unwrap();
        let first_oc = fs::read_to_string(dir.path().join("opencode.json")).unwrap();
        let first_hook = fs::read_to_string(dir.path().join(".git/hooks/post-commit")).unwrap();

        // Second run must not duplicate anything.
        install_skills(dir.path(), &agents, false, true).unwrap();
        crate::mcp_config::install_mcp_configs(dir.path(), &agents, false).unwrap();
        assert_eq!(
            first_claude,
            fs::read_to_string(dir.path().join(".claude/settings.json")).unwrap()
        );
        assert_eq!(
            first_oc,
            fs::read_to_string(dir.path().join("opencode.json")).unwrap()
        );
        assert_eq!(
            first_hook,
            fs::read_to_string(dir.path().join(".git/hooks/post-commit")).unwrap()
        );

        // User content survives and forgeflow entries appear once.
        assert!(first_claude.contains("\"model\": \"opus\""));
        assert!(first_claude.contains("echo user"));
        assert_eq!(
            first_claude.matches("forgeflow status --compact").count(),
            1
        );
        assert!(first_oc.contains("\"other\""));
        assert!(first_oc.contains("\"model\": \"x\""));
        assert!(first_hook.contains("echo user-hook"));
        assert!(first_hook.contains("forgeflow track sync --quiet"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.path().join(".git/hooks/post-commit"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o111, 0o111);
        }
    }
}
