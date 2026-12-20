use crate::embedder::build_embedder;
use crate::store::ContextIndex;
use anyhow::Result;
use chrono::Utc;
use forgeflow_core::agents_md::count_agents_md_lines;
use forgeflow_core::board::write_static_board;
use forgeflow_core::browser::{board_deep_url, ensure_live_board, open_in_browser};
use forgeflow_core::comments::{add_comment, list_comments, reply_to_comment, set_comment_status};
use forgeflow_core::config::ProjectConfig;
use forgeflow_core::context::{discover_context_files, load_context_files, read_context_file};
use forgeflow_core::continuity::{build_handoff_brief, write_handoff_md, HandoffOptions};
use forgeflow_core::onboarding::{build_onboarding_recon, onboarding_status};
use forgeflow_core::tracker::{
    append_event, load_projected_items, next_feature_id, sync_active_md, TrackerEvent,
};
use forgeflow_core::update::{cached_update_info, check_for_update, update_notice, UpdateInfo};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::Path;

/// Run a standards-compliant MCP (Model Context Protocol) JSON-RPC 2.0 stdio server
/// so OpenCode, Claude Code, Antigravity, Cursor, Codex, and Gemini CLI can query
/// and re-index project context in sub-seconds.
pub fn run_mcp_stdio(root: &Path) -> Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let update_info = check_for_update(env!("CARGO_PKG_VERSION"));
    let instructions = mcp_instructions(update_info.as_ref());

    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(json!({}));

        let resp = match method {
            "initialize" => Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": {} },
                    "serverInfo": {
                        "name": "forgeflow-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "instructions": instructions
                }
            })),
            "notifications/initialized" => None,
            "tools/list" => Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": [
                        {
                            "name": "context_search",
                            "description": "Sub-second semantic + lexical search across .workflow/, AGENTS.md, plans, and docs.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "query": { "type": "string" },
                                    "limit": { "type": "integer", "default": 6 },
                                    "code_mode": { "type": "boolean", "default": false }
                                },
                                "required": ["query"]
                            }
                        },
                        {
                            "name": "context_reindex",
                            "description": "Incrementally re-index only modified context files using BLAKE3 hashing.",
                            "inputSchema": { "type": "object", "properties": {} }
                        },
                        {
                            "name": "context_files",
                            "description": "List every discoverable project context file the Notice Board and desktop Mission Control expose: ACTIVE.md, AGENTS.md, design/HANDOFF docs, plans, specs, and docs. Set include_content=true to read all bounded file contents in one call.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "include_content": { "type": "boolean", "default": false }
                                }
                            }
                        },
                        {
                            "name": "context_read",
                            "description": "Read one discoverable project context file by repository-relative path (as returned by context_files). Refuses arbitrary files and path traversal.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "path": { "type": "string" }
                                },
                                "required": ["path"]
                            }
                        },
                        {
                            "name": "tracker_query",
                            "description": "List or filter sharded project tracker items without loading raw logs into context.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "phase": { "type": "string" },
                                    "limit": { "type": "integer", "default": 25 }
                                }
                            }
                        },
                        {
                            "name": "tracker_log",
                            "description": "Append a feature or status transition to .workflow/tracker.jsonl and refresh ACTIVE.md + board.html.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "id": { "type": "string" },
                                    "title": { "type": "string" },
                                    "phase": { "type": "string" },
                                    "status": { "type": "string" },
                                    "agent": { "type": "string" },
                                    "notes": { "type": "string" }
                                },
                                "required": ["title", "phase", "status"]
                            }
                        },
                        {
                            "name": "project_status",
                            "description": "Return compact project health: workflow depth, AGENTS.md line budget, active item counts, and onboarding readiness.",
                            "inputSchema": { "type": "object", "properties": {} }
                        },
                        {
                            "name": "onboarding_report",
                            "description": "Read-only deterministic onboarding recon: readiness of AGENTS.md, README.md, docs/ARCHITECTURE.md, .workflow/design.md, and .workflow/scope/scope.md (placeholder/TBD detection, budget checks) plus detected manifests, package scripts, languages, test files, configs, CI, env key names, docs, and git state. Use before /onboard and to verify completion.",
                            "inputSchema": { "type": "object", "properties": {} }
                        },
                        {
                            "name": "handoff_brief",
                            "description": "Read-only cross-harness handoff: summarizes this project's tracker/git state plus the latest user request, assistant stopping point, and resume hint from local coding-agent session stores (OpenCode, Claude Code, Codex, Antigravity desktop/CLI, GitHub Copilot). Use when asked where another harness stopped, to catch up, or to continue work from a different agent. Set write=true to also save the brief to gitignored .workflow/HANDOFF.md (stays local).",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "write": { "type": "boolean", "default": false },
                                    "harness": { "type": "string" },
                                    "limit": { "type": "integer", "default": 3 },
                                    "all_projects": { "type": "boolean", "default": false }
                                }
                            }
                        },
                        {
                            "name": "board_open",
                            "description": "Refresh the Notice Board and open the live board/status report in the user's default browser. Starts the local HTTP server in the background if needed. Deep-link to a specific context file (file), tracker item drawer (item), or tab (board|context|history).",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "port": { "type": "integer", "default": 4321 },
                                    "tab": { "type": "string" },
                                    "file": { "type": "string" },
                                    "item": { "type": "string" }
                                }
                            }
                        },
                        {
                            "name": "comments_list",
                            "description": "Read the local highlight-to-agent comment backlog inbox (`.workflow/comments.json`) with optional status (open|resolved|all) and file filters.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "status": { "type": "string", "default": "all" },
                                    "file": { "type": "string" },
                                    "limit": { "type": "integer" }
                                }
                            }
                        },
                        {
                            "name": "comments_add",
                            "description": "Leave a comment anchored to highlighted text in a context file. Stored locally in gitignored `.workflow/comments.json` for agents to pick up.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "file": { "type": "string" },
                                    "quote": { "type": "string" },
                                    "body": { "type": "string" },
                                    "author": { "type": "string", "default": "user" }
                                },
                                "required": ["file", "quote", "body"]
                            }
                        },
                        {
                            "name": "comments_reply",
                            "description": "Reply to a comment in the local backlog inbox and optionally mark it resolved in one call.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "id": { "type": "string" },
                                    "body": { "type": "string" },
                                    "author": { "type": "string", "default": "agent" },
                                    "resolve": { "type": "boolean" }
                                },
                                "required": ["id", "body"]
                            }
                        },
                        {
                            "name": "comments_resolve",
                            "description": "Move a backlog comment between open and resolved (default resolved) without adding a reply.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "id": { "type": "string" },
                                    "status": { "type": "string", "default": "resolved" }
                                },
                                "required": ["id"]
                            }
                        }
                    ]
                }
            })),
            "tools/call" => {
                let tool_name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                let result_text = handle_tool_call(root, tool_name, &args)
                    .unwrap_or_else(|e| format!("Error: {e}"));
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": result_text }]
                    }
                }))
            }
            _ => id.map(|req_id| {
                json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": { "code": -32601, "message": format!("Method not found: {method}") }
                })
            }),
        };

        if let Some(payload) = resp {
            writeln!(stdout, "{}", serde_json::to_string(&payload)?)?;
            stdout.flush()?;
        }
    }

    Ok(())
}

fn mcp_instructions(update: Option<&UpdateInfo>) -> String {
    let mut instructions = String::from(
        "ForgeFlow project context server. Use context_search / context_files / context_read for repository context, \
         tracker_query / tracker_log / project_status for project state, onboarding_report before /onboard, \
         handoff_brief when switching harnesses, board_open to show the Notice Board, and comments_* for the local \
         highlight-to-agent inbox. Keep AGENTS.md <= 170 lines and .workflow/ACTIVE.md <= 120 lines. For upstream bugs \
         or feature requests, use the /feedback skill or `forgeflow feedback` and get explicit user approval before \
         submitting; report security vulnerabilities only through the private GitHub security advisory form.",
    );
    if let Some(info) = update.filter(|info| info.update_available) {
        instructions.push_str("\n\n");
        instructions.push_str(&update_notice(info));
    }
    instructions
}

#[derive(Debug)]
struct BoardOpenArgs {
    port: u16,
    tab: Option<String>,
    file: Option<String>,
    item: Option<String>,
}

fn resolve_board_open_args(root: &Path, args: &Value) -> Result<BoardOpenArgs> {
    let raw_port = args.get("port").and_then(|v| v.as_u64()).unwrap_or(4321);
    let port = u16::try_from(raw_port)
        .ok()
        .filter(|p| *p != 0)
        .ok_or_else(|| anyhow::anyhow!("port must be between 1 and 65535"))?;
    let tab_arg = args
        .get("tab")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    if let Some(tab) = &tab_arg {
        if !matches!(tab.as_str(), "board" | "context" | "history") {
            anyhow::bail!("Unknown board tab: {tab} (expected board|context|history)");
        }
    }
    let file = args
        .get("file")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(path) = &file {
        // Validate the file is a discoverable context file.
        let target = read_context_file(root, path)?;
        let _ = target;
    }
    let item = args
        .get("item")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(id) = &item {
        let items = load_projected_items(root)?;
        if !items.iter().any(|i| i.id == *id) {
            anyhow::bail!("Unknown tracker item: {id}");
        }
    }
    let tab = tab_arg.or_else(|| {
        if file.is_some() {
            Some("context".to_string())
        } else if item.is_some() {
            Some("board".to_string())
        } else {
            None
        }
    });
    Ok(BoardOpenArgs {
        port,
        tab,
        file,
        item,
    })
}

fn handle_tool_call(root: &Path, name: &str, args: &Value) -> Result<String> {
    let cfg = ProjectConfig::load(root)?;
    match name {
        "context_search" => {
            let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(6) as usize;
            let code_mode = args
                .get("code_mode")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let embedder = build_embedder(cfg.indexer_mode, cfg.embedding_dim);
            let idx = ContextIndex::open(root)?;
            let hits = idx.search(query, limit, code_mode, embedder.as_ref())?;
            Ok(serde_json::to_string_pretty(&hits)?)
        }
        "context_reindex" => {
            let embedder = build_embedder(cfg.indexer_mode, cfg.embedding_dim);
            let mut idx = ContextIndex::open(root)?;
            let stats = idx.reindex_incremental(root, cfg.indexer_mode, embedder.as_ref())?;
            Ok(serde_json::to_string_pretty(&stats)?)
        }
        "context_files" => {
            let include_content = args
                .get("include_content")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if include_content {
                let files = load_context_files(root)?;
                Ok(serde_json::to_string_pretty(&files)?)
            } else {
                let files = discover_context_files(root)?;
                Ok(serde_json::to_string_pretty(&files)?)
            }
        }
        "context_read" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let file = read_context_file(root, path)?;
            Ok(serde_json::to_string_pretty(&file)?)
        }
        "tracker_query" => {
            let phase_filter = args.get("phase").and_then(|v| v.as_str());
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(25) as usize;
            let mut items = load_projected_items(root)?;
            if let Some(phase) = phase_filter {
                items.retain(|i| i.phase.eq_ignore_ascii_case(phase));
            }
            items.truncate(limit);
            Ok(serde_json::to_string_pretty(&items)?)
        }
        "tracker_log" => {
            let id = match args.get("id").and_then(|v| v.as_str()) {
                Some(s) if !s.trim().is_empty() => s.to_string(),
                _ => next_feature_id(root)?,
            };
            let ev = TrackerEvent {
                id,
                title: args
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Untitled")
                    .to_string(),
                phase: args
                    .get("phase")
                    .and_then(|v| v.as_str())
                    .unwrap_or("scope")
                    .to_string(),
                status: args
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("open")
                    .to_string(),
                agent: args
                    .get("agent")
                    .and_then(|v| v.as_str())
                    .unwrap_or("agent")
                    .to_string(),
                spec_path: None,
                milestone: args
                    .get("milestone")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                notes: args
                    .get("notes")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                updated_at: Utc::now(),
            };
            append_event(root, &ev)?;
            sync_active_md(root, &cfg)?;
            let _ = write_static_board(root, &cfg);
            Ok(serde_json::to_string_pretty(&ev)?)
        }
        "project_status" => {
            let items = load_projected_items(root)?;
            let shipped = items
                .iter()
                .filter(|i| i.phase == "done" || i.status == "done")
                .count();
            let onboarding = onboarding_status(root);
            let update = match cached_update_info(env!("CARGO_PKG_VERSION")) {
                Some(info) => {
                    let notice = info.update_available.then(|| update_notice(&info));
                    json!({
                        "available": info.update_available,
                        "current_version": info.current_version,
                        "latest_version": info.latest_version,
                        "release_url": info.release_url,
                        "notice": notice
                    })
                }
                None => json!({
                    "available": false,
                    "current_version": env!("CARGO_PKG_VERSION")
                }),
            };
            let status = json!({
                "project": cfg.project_name,
                "depth": cfg.depth.as_str(),
                "agents_md_lines": count_agents_md_lines(root),
                "agents_md_budget": cfg.agents_md_budget,
                "indexer_mode": cfg.indexer_mode.as_str(),
                "active_items": items.len().saturating_sub(shipped),
                "shipped_items": shipped,
                "onboarding_complete": onboarding.complete,
                "onboarding_ready": onboarding.ready,
                "onboarding_total": onboarding.total,
                "onboarding_issues": onboarding.issues,
                "onboarding_next_step": onboarding.next_step,
                "update": update
            });
            Ok(serde_json::to_string_pretty(&status)?)
        }
        "onboarding_report" => {
            let recon = build_onboarding_recon(root)?;
            Ok(serde_json::to_string_pretty(&recon)?)
        }
        "handoff_brief" => {
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(3)
                .clamp(1, 20) as usize;
            let harness = args
                .get("harness")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let all_projects = args
                .get("all_projects")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let write = args.get("write").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut brief = build_handoff_brief(
                root,
                &HandoffOptions {
                    limit,
                    harness,
                    all_projects,
                    home: None,
                },
            )?;
            let mut text = brief.markdown.clone();
            if write {
                let path = write_handoff_md(root, &brief.markdown)?;
                brief.written_path = Some(path.display().to_string());
                text.push_str(&format!(
                    "\nWritten locally to {} (gitignored).\n",
                    path.display()
                ));
            }
            Ok(text)
        }
        "board_open" => {
            let link = resolve_board_open_args(root, args)?;
            let _ = write_static_board(root, &cfg);
            let live = ensure_live_board(root, link.port)?;
            let target_url = board_deep_url(
                link.port,
                link.tab.as_deref(),
                link.file.as_deref(),
                link.item.as_deref(),
            );
            let launch = open_in_browser(&target_url)
                .map_err(|e| anyhow::anyhow!("{} (live board URL: {target_url})", e))?;
            let result = json!({
                "url": target_url,
                "started": live.started,
                "browser": launch.program,
                "browser_pid": launch.pid
            });
            Ok(serde_json::to_string_pretty(&result)?)
        }
        "comments_list" => {
            let status = args.get("status").and_then(|v| v.as_str());
            let file = args.get("file").and_then(|v| v.as_str());
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .map(|n| n.clamp(1, 500) as usize);
            let comments = list_comments(root, status, file, limit)?;
            Ok(serde_json::to_string_pretty(&comments)?)
        }
        "comments_add" => {
            let file = args.get("file").and_then(|v| v.as_str()).unwrap_or("");
            let quote = args.get("quote").and_then(|v| v.as_str()).unwrap_or("");
            let body = args.get("body").and_then(|v| v.as_str()).unwrap_or("");
            let author = args.get("author").and_then(|v| v.as_str());
            let comment = add_comment(root, file, quote, body, author)?;
            let _ = write_static_board(root, &cfg);
            Ok(serde_json::to_string_pretty(&comment)?)
        }
        "comments_reply" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let body = args.get("body").and_then(|v| v.as_str()).unwrap_or("");
            let author = args.get("author").and_then(|v| v.as_str());
            let resolve = args.get("resolve").and_then(|v| v.as_bool());
            let comment = reply_to_comment(root, id, body, author, resolve)?;
            let _ = write_static_board(root, &cfg);
            Ok(serde_json::to_string_pretty(&comment)?)
        }
        "comments_resolve" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let status = args
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("resolved");
            let comment = set_comment_status(root, id, status)?;
            let _ = write_static_board(root, &cfg);
            Ok(serde_json::to_string_pretty(&comment)?)
        }
        other => anyhow::bail!("Unknown MCP tool: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn fixture() -> tempfile::TempDir {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let cfg = ProjectConfig::new("demo", false);
        cfg.save(root).unwrap();
        fs::create_dir_all(root.join(".workflow/plans")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(
            root.join(".workflow/ACTIVE.md"),
            "# Active Context\n\nFocus on the inbox.\n",
        )
        .unwrap();
        fs::write(root.join("AGENTS.md"), "# Agents\n\nBe concise.\n").unwrap();
        fs::write(
            root.join("docs/ARCH.md"),
            "# Architecture\n\nEvent sourcing for billing mutations.\n",
        )
        .unwrap();
        fs::write(
            root.join(".workflow/tracker.jsonl"),
            concat!(
                r#"{"id":"F-001","title":"Ship context inbox","phase":"develop","status":"in_progress","agent":"opencode","spec_path":null,"notes":null,"updated_at":"2026-12-18T12:00:00Z"}"#,
                "\n"
            ),
        )
        .unwrap();
        dir
    }

    fn parse(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn context_tools_list_all_files_and_read_one() {
        let dir = fixture();
        let root = dir.path();

        let listed = parse(&handle_tool_call(root, "context_files", &json!({})).unwrap());
        let arr = listed.as_array().unwrap();
        let paths: Vec<&str> = arr.iter().map(|f| f["path"].as_str().unwrap()).collect();
        assert!(paths.contains(&".workflow/ACTIVE.md"));
        assert!(paths.contains(&"AGENTS.md"));
        assert!(paths.contains(&"docs/ARCH.md"));
        let arch = arr.iter().find(|f| f["path"] == "docs/ARCH.md").unwrap();
        assert_eq!(arch["kind"], "doc");
        assert_eq!(arch["title"], "ARCH.md");
        assert!(arch.get("content").is_none());

        let full = parse(
            &handle_tool_call(root, "context_files", &json!({"include_content": true})).unwrap(),
        );
        let arch = full
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == "docs/ARCH.md")
            .unwrap();
        assert_eq!(
            arch["content"],
            "# Architecture\n\nEvent sourcing for billing mutations.\n"
        );
        assert_eq!(arch["kind"], "doc");

        let one = parse(
            &handle_tool_call(root, "context_read", &json!({"path": "docs/ARCH.md"})).unwrap(),
        );
        assert_eq!(one["path"], "docs/ARCH.md");
        assert_eq!(one["kind"], "doc");
        assert!(one["content"].as_str().unwrap().contains("Event sourcing"));
        assert_eq!(one["lines"], 3);

        let normalized = parse(
            &handle_tool_call(root, "context_read", &json!({"path": "./docs//ARCH.md"})).unwrap(),
        );
        assert_eq!(normalized["path"], "docs/ARCH.md");

        let err = handle_tool_call(root, "context_read", &json!({"path": "../AGENTS.md"}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("may not contain '..'"));
        let err = handle_tool_call(root, "context_read", &json!({"path": "docs/NOPE.md"}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Unknown context file"));
        let err = handle_tool_call(root, "context_read", &json!({}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Context file path is required"));
    }

    #[test]
    fn comments_tools_add_list_reply_and_resolve() {
        let dir = fixture();
        let root = dir.path();

        let empty = parse(&handle_tool_call(root, "comments_list", &json!({})).unwrap());
        assert_eq!(empty.as_array().unwrap().len(), 0);

        let c1 = parse(
            &handle_tool_call(
                root,
                "comments_add",
                &json!({
                    "file": "docs/ARCH.md",
                    "quote": "Event sourcing for billing mutations.",
                    "body": "Does this cover refunds?",
                    "author": "maya"
                }),
            )
            .unwrap(),
        );
        assert_eq!(c1["id"], "c-001");
        assert_eq!(c1["file"], "docs/ARCH.md");
        assert_eq!(c1["status"], "open");
        assert_eq!(c1["author"], "maya");
        assert_eq!(c1["replies"].as_array().unwrap().len(), 0);
        assert!(root.join(".workflow/board-data.js").exists());

        let c2 = parse(
            &handle_tool_call(
                root,
                "comments_add",
                &json!({
                    "file": "AGENTS.md",
                    "quote": "Be concise.",
                    "body": "Second note"
                }),
            )
            .unwrap(),
        );
        assert_eq!(c2["id"], "c-002");
        assert_eq!(c2["author"], "user");

        let list =
            parse(&handle_tool_call(root, "comments_list", &json!({"status": "open"})).unwrap());
        let ids: Vec<&str> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&"c-001"));
        assert!(ids.contains(&"c-002"));

        let filtered = parse(
            &handle_tool_call(
                root,
                "comments_list",
                &json!({"status": "open", "file": "docs/ARCH.md", "limit": 1}),
            )
            .unwrap(),
        );
        let filtered = filtered.as_array().unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0]["id"], "c-001");

        let replied = parse(
            &handle_tool_call(
                root,
                "comments_reply",
                &json!({
                    "id": "c-001",
                    "body": "Yes, refunds included.",
                    "resolve": true
                }),
            )
            .unwrap(),
        );
        assert_eq!(replied["status"], "resolved");
        assert_eq!(replied["replies"][0]["id"], "c-001-r-001");
        assert_eq!(replied["replies"][0]["author"], "agent");
        assert_eq!(replied["replies"][0]["body"], "Yes, refunds included.");

        let open =
            parse(&handle_tool_call(root, "comments_list", &json!({"status": "open"})).unwrap());
        let open = open.as_array().unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0]["id"], "c-002");
        let resolved = parse(
            &handle_tool_call(root, "comments_list", &json!({"status": "resolved"})).unwrap(),
        );
        let resolved = resolved.as_array().unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0]["id"], "c-001");

        let second_reply = parse(
            &handle_tool_call(
                root,
                "comments_reply",
                &json!({"id": "c-001", "body": "Follow-up", "author": "codex"}),
            )
            .unwrap(),
        );
        assert_eq!(second_reply["replies"][1]["author"], "codex");
        assert_eq!(second_reply["status"], "resolved");

        let reopened = parse(
            &handle_tool_call(
                root,
                "comments_resolve",
                &json!({"id": "c-001", "status": "open"}),
            )
            .unwrap(),
        );
        assert_eq!(reopened["status"], "open");
        let re_resolved =
            parse(&handle_tool_call(root, "comments_resolve", &json!({"id": "c-001"})).unwrap());
        assert_eq!(re_resolved["status"], "resolved");
        let done = parse(
            &handle_tool_call(
                root,
                "comments_resolve",
                &json!({"id": "c-002", "status": "done"}),
            )
            .unwrap(),
        );
        assert_eq!(done["status"], "resolved");
        let all = parse(&handle_tool_call(root, "comments_list", &json!({})).unwrap());
        assert_eq!(all.as_array().unwrap().len(), 2);

        let err = handle_tool_call(
            root,
            "comments_add",
            &json!({"file": "docs/ARCH.md", "quote": "", "body": "x"}),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("Highlighted text is required"));
        let err = handle_tool_call(
            root,
            "comments_add",
            &json!({"file": "../x", "quote": "x", "body": "x"}),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("may not contain '..'"));
        let err = handle_tool_call(root, "comments_reply", &json!({"id": "c-999", "body": "x"}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Unknown comment id: c-999"));
        let err = handle_tool_call(root, "comments_reply", &json!({"id": "c-001", "body": " "}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Reply body is required"));
        let err = handle_tool_call(
            root,
            "comments_resolve",
            &json!({"id": "c-001", "status": "bogus"}),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("Unknown comment status"));
        let err = handle_tool_call(root, "comments_list", &json!({"status": "bogus"}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Unknown comment status"));
        let err = handle_tool_call(root, "nope", &json!({}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Unknown MCP tool: nope"));
    }

    #[test]
    fn board_open_args_validate_deep_links() {
        let dir = fixture();
        let root = dir.path();

        let args = resolve_board_open_args(root, &json!({"file": "docs/ARCH.md"})).unwrap();
        assert_eq!(args.port, 4321);
        assert_eq!(args.tab.as_deref(), Some("context"));
        assert_eq!(args.file.as_deref(), Some("docs/ARCH.md"));
        assert!(args.item.is_none());

        let args = resolve_board_open_args(
            root,
            &json!({"port": 5000, "item": " F-001 ", "tab": "Context"}),
        )
        .unwrap();
        assert_eq!(args.port, 5000);
        assert_eq!(args.tab.as_deref(), Some("context"));
        assert_eq!(args.item.as_deref(), Some("F-001"));

        let args = resolve_board_open_args(root, &json!({"item": "F-001"})).unwrap();
        assert_eq!(args.tab.as_deref(), Some("board"));

        let args =
            resolve_board_open_args(root, &json!({"tab": "  ", "file": "  ", "item": ""})).unwrap();
        assert!(args.tab.is_none());
        assert!(args.file.is_none());
        assert!(args.item.is_none());

        let args =
            resolve_board_open_args(root, &json!({"tab": "history", "file": "AGENTS.md"})).unwrap();
        assert_eq!(args.tab.as_deref(), Some("history"));
        assert_eq!(args.file.as_deref(), Some("AGENTS.md"));

        let err = resolve_board_open_args(root, &json!({"port": 0}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("port must be between 1 and 65535"));
        let err = resolve_board_open_args(root, &json!({"port": 70000}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("port must be between 1 and 65535"));
        let err = resolve_board_open_args(root, &json!({"tab": "bogus"}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Unknown board tab: bogus"));
        let err = resolve_board_open_args(root, &json!({"file": "../x"}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("may not contain '..'"));
        let err = resolve_board_open_args(root, &json!({"item": "F-999"}))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Unknown tracker item: F-999"));
    }

    #[test]
    fn project_status_and_onboarding_report_expose_readiness() {
        let dir = fixture();
        let root = dir.path();

        let status = parse(&handle_tool_call(root, "project_status", &json!({})).unwrap());
        assert_eq!(status["project"], "demo");
        assert_eq!(status["onboarding_complete"], false);
        assert_eq!(status["onboarding_ready"], 0);
        assert_eq!(status["onboarding_total"], 5);
        assert!(!status["onboarding_issues"].as_array().unwrap().is_empty());
        assert!(status["onboarding_next_step"]
            .as_str()
            .unwrap()
            .contains("/onboard"));

        let recon = parse(&handle_tool_call(root, "onboarding_report", &json!({})).unwrap());
        assert_eq!(recon["project"], "demo");
        assert_eq!(recon["onboarding"]["complete"], false);
        let paths: Vec<&str> = recon["onboarding"]["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap())
            .collect();
        assert!(paths.contains(&"AGENTS.md"));
        assert!(paths.contains(&".workflow/scope/scope.md"));
        assert!(recon["onboarding"]["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == "docs/ARCHITECTURE.md" && f["exists"] == false));
        assert!(status["update"].is_object());
        assert_eq!(status["update"]["available"], false);
    }

    #[test]
    fn mcp_instructions_include_update_notice_and_ask_first_rule() {
        let base = mcp_instructions(None);
        assert!(base.contains("get explicit user approval before submitting"));
        assert!(!base.contains("forgeflow update"));

        let info = UpdateInfo {
            current_version: "0.1.2".into(),
            latest_version: "0.2.0".into(),
            update_available: true,
            release_url: "https://github.com/GNTI-X/forgeflow/releases/tag/v0.2.0".into(),
        };
        let with_update = mcp_instructions(Some(&info));
        assert!(with_update.contains("ForgeFlow v0.2.0 is available"));
        assert!(with_update.contains("ask whether they want to update"));
        assert!(with_update.contains("Never update without the user's approval"));

        let up_to_date = UpdateInfo {
            update_available: false,
            ..info
        };
        assert!(!mcp_instructions(Some(&up_to_date)).contains("forgeflow update"));
    }
}
