use crate::agents::CodingAgent;
use crate::EMBEDDED_ASSETS;
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// One agent config file touched (or intentionally skipped) by MCP wiring.
#[derive(Debug, Clone)]
pub struct McpEntry {
    pub agent: CodingAgent,
    /// Config file path. `None` when the agent has no safe project-local config.
    pub path: Option<PathBuf>,
    /// Whether this run wrote changes to the file.
    pub changed: bool,
    /// Human-readable caveat, e.g. manual setup guidance or an unparsable file.
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct McpReport {
    pub entries: Vec<McpEntry>,
}

impl McpReport {
    pub fn configured(&self) -> usize {
        self.entries.iter().filter(|e| e.path.is_some()).count()
    }

    pub fn written(&self) -> usize {
        self.entries.iter().filter(|e| e.changed).count()
    }
}

/// Canonical stdio server entry for clients that use `mcpServers.<name>`.
fn stdio_server() -> Value {
    json!({
        "command": "forgeflow",
        "args": ["mcp"]
    })
}

fn unchanged_note(agent: CodingAgent, path: &Path, note: impl Into<String>) -> McpEntry {
    McpEntry {
        agent,
        path: Some(path.to_path_buf()),
        changed: false,
        note: Some(note.into()),
    }
}

/// Wire ForgeFlow's local MCP server into each agent's project (or user-level) config.
/// Never clobbers unrelated settings; idempotent and safe to re-run.
pub fn install_mcp_configs(root: &Path, agents: &[CodingAgent], global: bool) -> Result<McpReport> {
    let home = dirs::home_dir().context("Unable to resolve home directory")?;
    let mut report = McpReport::default();
    let mut seen = Vec::new();

    for &agent in agents {
        if seen.contains(&agent) {
            continue;
        }
        seen.push(agent);

        let entry = match agent {
            // Universal is a shared skills directory, not an agent with its own MCP config.
            CodingAgent::Universal => continue,
            CodingAgent::OpenCode => merge_opencode_config(root, &home, global)?,
            CodingAgent::ClaudeCode => {
                if global {
                    McpEntry {
                        agent,
                        path: None,
                        changed: false,
                        note: Some(
                            "user-scope MCP lives in ~/.claude.json; run `claude mcp add --scope user forgeflow -- forgeflow mcp`".into(),
                        ),
                    }
                } else {
                    merge_json_mcp(agent, &root.join(".mcp.json"), "mcpServers")?
                }
            }
            CodingAgent::Cursor => {
                let path = if global {
                    home.join(".cursor").join("mcp.json")
                } else {
                    root.join(".cursor").join("mcp.json")
                };
                merge_json_mcp(agent, &path, "mcpServers")?
            }
            CodingAgent::GeminiCli => {
                let path = if global {
                    home.join(".gemini").join("settings.json")
                } else {
                    root.join(".gemini").join("settings.json")
                };
                merge_json_mcp(agent, &path, "mcpServers")?
            }
            CodingAgent::Antigravity => {
                let path = if global {
                    home.join(".gemini").join("config").join("mcp_config.json")
                } else {
                    root.join(".agents").join("mcp_config.json")
                };
                merge_json_mcp(agent, &path, "mcpServers")?
            }
            CodingAgent::Codex => {
                let path = if global {
                    home.join(".codex").join("config.toml")
                } else {
                    root.join(".codex").join("config.toml")
                };
                merge_codex_config(agent, &path)?
            }
            CodingAgent::Windsurf => {
                // Windsurf is now Devin Desktop; both read project `.devin/mcp_config.json`
                // and user `~/.config/devin/mcp_config.json`.
                let path = if global {
                    home.join(".config").join("devin").join("mcp_config.json")
                } else {
                    root.join(".devin").join("mcp_config.json")
                };
                merge_json_mcp(agent, &path, "mcpServers")?
            }
            CodingAgent::Cline => McpEntry {
                agent,
                path: None,
                changed: false,
                note: Some(
                    "Cline keeps MCP config in editor globalStorage (cline_mcp_settings.json); add command `forgeflow` with args [\"mcp\"] via Cline's MCP settings panel".into(),
                ),
            },
        };

        report.entries.push(entry);
    }

    Ok(report)
}

/// Status of a project-level MCP config for an agent: `(path, contains_forgeflow)`.
pub fn mcp_config_status(root: &Path, agent: CodingAgent) -> Option<(PathBuf, bool)> {
    let path = match agent {
        CodingAgent::OpenCode => opencode_project_path(root),
        CodingAgent::ClaudeCode => root.join(".mcp.json"),
        CodingAgent::Cursor => root.join(".cursor").join("mcp.json"),
        CodingAgent::GeminiCli => root.join(".gemini").join("settings.json"),
        CodingAgent::Antigravity => root.join(".agents").join("mcp_config.json"),
        CodingAgent::Codex => root.join(".codex").join("config.toml"),
        CodingAgent::Windsurf => root.join(".devin").join("mcp_config.json"),
        CodingAgent::Universal | CodingAgent::Cline => return None,
    };
    if !path.exists() {
        return Some((path, false));
    }
    let text = fs::read_to_string(&path).ok()?;
    let configured = match agent {
        CodingAgent::OpenCode => text.contains("\"forgeflow\"") && text.contains("\"mcp\""),
        CodingAgent::Codex => {
            text.contains("[mcp_servers.forgeflow]")
                || (text.contains("forgeflow") && text.contains("\"mcp\""))
        }
        _ => text.contains("\"forgeflow\""),
    };
    Some((path, configured))
}

fn opencode_project_path(root: &Path) -> PathBuf {
    let root_cfg = root.join("opencode.json");
    let dot_cfg = root.join(".opencode").join("opencode.json");
    if root_cfg.exists() {
        root_cfg
    } else if dot_cfg.exists() {
        dot_cfg
    } else {
        root_cfg
    }
}

/// Merge ForgeFlow's local MCP server plus session-bootstrap `instructions`
/// (`AGENTS.md` + `.workflow/ACTIVE.md`) into the project's OpenCode config
/// (`opencode.json` or `.opencode/opencode.json`). OpenCode is a first-class target.
/// Preserves existing keys and is idempotent.
fn merge_opencode_config(root: &Path, home: &Path, global: bool) -> Result<McpEntry> {
    let asset = EMBEDDED_ASSETS
        .get_file("hooks/opencode-hooks.json")
        .context("Missing embedded hooks/opencode-hooks.json")?;
    let snippet: Value = serde_json::from_slice(asset.contents())?;

    let path = if global {
        home.join(".config").join("opencode").join("opencode.json")
    } else {
        opencode_project_path(root)
    };
    let existed = path.exists();

    if !existed {
        let jsonc = path.with_extension("jsonc");
        if jsonc.exists() {
            return Ok(unchanged_note(
                CodingAgent::OpenCode,
                &path,
                format!(
                    "{} exists; add forgeflow to mcp.servers and instructions manually (JSONC left untouched)",
                    jsonc.display()
                ),
            ));
        }
    }

    let mut cfg: Value = if existed {
        match serde_json::from_str(&fs::read_to_string(&path)?) {
            Ok(v) => v,
            Err(_) => {
                return Ok(unchanged_note(
                    CodingAgent::OpenCode,
                    &path,
                    "existing OpenCode config is not valid JSON; left untouched",
                ))
            }
        }
    } else {
        let mut fresh = serde_json::Map::new();
        fresh.insert("$schema".into(), json!("https://opencode.ai/config.json"));
        Value::Object(fresh)
    };
    let Some(obj) = cfg.as_object_mut() else {
        return Ok(unchanged_note(
            CodingAgent::OpenCode,
            &path,
            "existing OpenCode config root is not a JSON object; left untouched",
        ));
    };

    let mut changed = !existed;

    if let Some(server) = snippet.pointer("/mcp/servers/forgeflow") {
        let mcp_val = obj.entry("mcp".to_string()).or_insert_with(|| json!({}));
        if let Some(mcp_obj) = mcp_val.as_object_mut() {
            let servers_val = mcp_obj
                .entry("servers".to_string())
                .or_insert_with(|| json!({}));
            if let Some(servers_obj) = servers_val.as_object_mut() {
                if !servers_obj.contains_key("forgeflow") {
                    servers_obj.insert("forgeflow".to_string(), server.clone());
                    changed = true;
                }
            }
        }
    }

    if let Some(instructions) = snippet.get("instructions").and_then(|v| v.as_array()) {
        let arr_val = obj
            .entry("instructions".to_string())
            .or_insert_with(|| json!([]));
        if let Some(arr) = arr_val.as_array_mut() {
            for item in instructions {
                if !arr.contains(item) {
                    arr.push(item.clone());
                    changed = true;
                }
            }
        }
    }

    if changed {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, serde_json::to_string_pretty(&cfg)? + "\n")?;
    }
    Ok(McpEntry {
        agent: CodingAgent::OpenCode,
        path: Some(path),
        changed,
        note: None,
    })
}

/// Insert `mcpServers.forgeflow` into a JSON client config without touching other keys.
fn merge_json_mcp(agent: CodingAgent, path: &Path, container_key: &str) -> Result<McpEntry> {
    let existed = path.exists();
    let mut cfg: Value = if existed {
        match serde_json::from_str(&fs::read_to_string(path)?) {
            Ok(v) => v,
            Err(_) => {
                return Ok(unchanged_note(
                    agent,
                    path,
                    "existing file is not valid JSON; left untouched",
                ))
            }
        }
    } else {
        json!({})
    };
    let Some(obj) = cfg.as_object_mut() else {
        return Ok(unchanged_note(
            agent,
            path,
            "existing JSON root is not an object; left untouched",
        ));
    };

    let container = obj
        .entry(container_key.to_string())
        .or_insert_with(|| json!({}));
    let Some(container_obj) = container.as_object_mut() else {
        return Ok(unchanged_note(
            agent,
            path,
            format!("existing `{container_key}` value is not an object; left untouched"),
        ));
    };

    let mut changed = !existed;
    if !container_obj.contains_key("forgeflow") {
        container_obj.insert("forgeflow".to_string(), stdio_server());
        changed = true;
    }

    if changed {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_string_pretty(&cfg)? + "\n")?;
    }
    Ok(McpEntry {
        agent,
        path: Some(path.to_path_buf()),
        changed,
        note: None,
    })
}

const CODEX_START: &str = "# forgeflow:start";
const CODEX_END: &str = "# forgeflow:end";

fn codex_block() -> String {
    format!(
        "{CODEX_START}\n[mcp_servers.forgeflow]\ncommand = \"forgeflow\"\nargs = [\"mcp\"]\n{CODEX_END}\n"
    )
}

/// Merge `[mcp_servers.forgeflow]` into Codex's `config.toml` inside a marked block.
fn merge_codex_config(agent: CodingAgent, path: &Path) -> Result<McpEntry> {
    let existed = path.exists();
    let existing = if existed {
        fs::read_to_string(path)?
    } else {
        String::new()
    };
    let block = codex_block();

    let next = if let Some(start_idx) = existing.find(CODEX_START) {
        if let Some(rel_end) = existing[start_idx..].find(CODEX_END) {
            let end_idx = start_idx + rel_end + CODEX_END.len();
            let after = &existing[end_idx..];
            let after = after.strip_prefix('\n').unwrap_or(after);
            let mut out = String::new();
            out.push_str(&existing[..start_idx]);
            out.push_str(&block);
            out.push_str(after);
            out
        } else {
            return Ok(unchanged_note(
                agent,
                path,
                "found forgeflow start marker without end marker; left untouched",
            ));
        }
    } else if existing.contains("[mcp_servers.forgeflow]") {
        return Ok(unchanged_note(
            agent,
            path,
            "existing [mcp_servers.forgeflow] table kept (no managed block added)",
        ));
    } else if existing.is_empty() {
        block
    } else {
        let mut out = existing.clone();
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
        out.push_str(&block);
        out
    };

    let changed = next != existing;
    if changed {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, next)?;
    }
    Ok(McpEntry {
        agent,
        path: Some(path.to_path_buf()),
        changed,
        note: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn wires_all_project_agents_and_is_idempotent() {
        let dir = tempdir().unwrap();
        let agents = [
            CodingAgent::OpenCode,
            CodingAgent::ClaudeCode,
            CodingAgent::Cursor,
            CodingAgent::GeminiCli,
            CodingAgent::Antigravity,
            CodingAgent::Codex,
            CodingAgent::Windsurf,
            CodingAgent::Cline,
        ];
        let report = install_mcp_configs(dir.path(), &agents, false).unwrap();
        assert_eq!(report.configured(), 7);
        assert_eq!(report.written(), 7);

        // OpenCode is first-class: MCP server + bootstrap instructions + schema.
        let oc: Value =
            serde_json::from_str(&fs::read_to_string(dir.path().join("opencode.json")).unwrap())
                .unwrap();
        assert_eq!(
            oc.pointer("/mcp/servers/forgeflow/command"),
            Some(&json!(["forgeflow", "mcp"]))
        );
        assert_eq!(
            oc.pointer("/mcp/servers/forgeflow/type"),
            Some(&json!("local"))
        );
        let instructions = oc["instructions"].as_array().unwrap();
        assert!(instructions.contains(&json!("AGENTS.md")));
        assert!(instructions.contains(&json!(".workflow/ACTIVE.md")));

        // Each JSON client got mcpServers.forgeflow.
        for rel in [
            ".mcp.json",
            ".cursor/mcp.json",
            ".gemini/settings.json",
            ".agents/mcp_config.json",
            ".devin/mcp_config.json",
        ] {
            let value: Value = serde_json::from_str(
                &fs::read_to_string(dir.path().join(rel)).unwrap_or_else(|e| {
                    panic!("missing {rel}: {e}");
                }),
            )
            .unwrap();
            assert_eq!(
                value.pointer("/mcpServers/forgeflow/command"),
                Some(&json!("forgeflow")),
                "{rel} missing forgeflow server"
            );
            assert_eq!(
                value.pointer("/mcpServers/forgeflow/args"),
                Some(&json!(["mcp"])),
                "{rel} missing args"
            );
        }

        // Codex uses TOML.
        let codex = fs::read_to_string(dir.path().join(".codex/config.toml")).unwrap();
        assert!(codex.contains("[mcp_servers.forgeflow]"));
        assert!(codex.contains("command = \"forgeflow\""));
        assert!(codex.contains("args = [\"mcp\"]"));

        // Cline is disclosed as manual-only.
        let cline = report
            .entries
            .iter()
            .find(|e| e.agent == CodingAgent::Cline)
            .unwrap();
        assert!(cline.path.is_none());
        assert!(cline.note.is_some());

        // Second run changes nothing.
        let snapshot: Vec<(String, String)> = [
            "opencode.json",
            ".mcp.json",
            ".cursor/mcp.json",
            ".gemini/settings.json",
            ".agents/mcp_config.json",
            ".devin/mcp_config.json",
            ".codex/config.toml",
        ]
        .iter()
        .map(|rel| {
            (
                rel.to_string(),
                fs::read_to_string(dir.path().join(rel)).unwrap(),
            )
        })
        .collect();
        let second = install_mcp_configs(dir.path(), &agents, false).unwrap();
        assert_eq!(second.written(), 0);
        for (rel, before) in snapshot {
            assert_eq!(
                before,
                fs::read_to_string(dir.path().join(&rel)).unwrap(),
                "{rel} changed on second run"
            );
        }
    }

    #[test]
    fn preserves_user_content_and_skips_unparsable_files() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".opencode")).unwrap();
        fs::write(
            dir.path().join(".opencode/opencode.json"),
            r#"{"model":"x","instructions":["CUSTOM.md"],"mcp":{"servers":{"other":{"type":"local","command":["other"]}}}}"#,
        )
        .unwrap();
        fs::create_dir_all(dir.path().join(".cursor")).unwrap();
        fs::write(
            dir.path().join(".cursor/mcp.json"),
            r#"{"mcpServers":{"other":{"command":"other"}}}"#,
        )
        .unwrap();
        fs::write(dir.path().join(".mcp.json"), "{ invalid jsonc // keep me").unwrap();
        fs::create_dir_all(dir.path().join(".codex")).unwrap();
        fs::write(
            dir.path().join(".codex/config.toml"),
            "model = \"o3\"\n\n[mcp_servers.other]\ncommand = \"other\"\n",
        )
        .unwrap();

        let agents = [
            CodingAgent::OpenCode,
            CodingAgent::Cursor,
            CodingAgent::ClaudeCode,
            CodingAgent::Codex,
        ];
        let report = install_mcp_configs(dir.path(), &agents, false).unwrap();

        // Existing `.opencode/opencode.json` is reused rather than shadowed.
        assert!(!dir.path().join("opencode.json").exists());
        let oc: Value = serde_json::from_str(
            &fs::read_to_string(dir.path().join(".opencode/opencode.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(oc["model"], "x");
        assert!(oc["instructions"]
            .as_array()
            .unwrap()
            .contains(&json!("CUSTOM.md")));
        assert!(oc["instructions"]
            .as_array()
            .unwrap()
            .contains(&json!(".workflow/ACTIVE.md")));
        assert_eq!(
            oc.pointer("/mcp/servers/forgeflow/type"),
            Some(&json!("local"))
        );
        assert!(oc.pointer("/mcp/servers/other").is_some());

        let cursor: Value =
            serde_json::from_str(&fs::read_to_string(dir.path().join(".cursor/mcp.json")).unwrap())
                .unwrap();
        assert!(cursor.pointer("/mcpServers/other").is_some());
        assert!(cursor.pointer("/mcpServers/forgeflow").is_some());

        // Invalid JSON is preserved untouched with a note instead of clobbering it.
        assert_eq!(
            fs::read_to_string(dir.path().join(".mcp.json")).unwrap(),
            "{ invalid jsonc // keep me"
        );
        let claude_entry = report
            .entries
            .iter()
            .find(|e| e.agent == CodingAgent::ClaudeCode)
            .unwrap();
        assert!(!claude_entry.changed);
        assert!(claude_entry
            .note
            .as_deref()
            .unwrap()
            .contains("not valid JSON"));

        // Existing Codex TOML survives and forgeflow is appended once.
        let codex = fs::read_to_string(dir.path().join(".codex/config.toml")).unwrap();
        assert!(codex.contains("model = \"o3\""));
        assert!(codex.contains("[mcp_servers.other]"));
        assert_eq!(codex.matches("[mcp_servers.forgeflow]").count(), 1);
        // Second run is a no-op, including the managed block.
        install_mcp_configs(dir.path(), &agents, false).unwrap();
        assert_eq!(
            codex,
            fs::read_to_string(dir.path().join(".codex/config.toml")).unwrap()
        );
    }
}
