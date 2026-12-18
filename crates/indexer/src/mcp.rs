use crate::embedder::build_embedder;
use crate::store::ContextIndex;
use anyhow::Result;
use chrono::Utc;
use forgeflow_core::agents_md::count_agents_md_lines;
use forgeflow_core::board::write_static_board;
use forgeflow_core::browser::{ensure_live_board, open_in_browser};
use forgeflow_core::config::ProjectConfig;
use forgeflow_core::continuity::{build_handoff_brief, write_handoff_md, HandoffOptions};
use forgeflow_core::tracker::{
    append_event, load_projected_items, next_feature_id, sync_active_md, TrackerEvent,
};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::Path;

/// Run a standards-compliant MCP (Model Context Protocol) JSON-RPC 2.0 stdio server
/// so OpenCode, Claude Code, Antigravity, Cursor, Codex, and Gemini CLI can query
/// and re-index project context in sub-seconds.
pub fn run_mcp_stdio(root: &Path) -> Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();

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
                    }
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
                            "description": "Return compact project health: workflow depth, AGENTS.md line budget, and active item counts.",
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
                            "description": "Refresh the Notice Board and open the live board/status report in the user's default browser. Starts the local HTTP server in the background if needed. Use when the user asks to see the board, dashboard, status report, or what is going on.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "port": { "type": "integer", "default": 4321 }
                                }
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
            let status = json!({
                "project": cfg.project_name,
                "depth": cfg.depth.as_str(),
                "agents_md_lines": count_agents_md_lines(root),
                "agents_md_budget": cfg.agents_md_budget,
                "indexer_mode": cfg.indexer_mode.as_str(),
                "active_items": items.len().saturating_sub(shipped),
                "shipped_items": shipped
            });
            Ok(serde_json::to_string_pretty(&status)?)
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
            let raw_port = args.get("port").and_then(|v| v.as_u64()).unwrap_or(4321);
            let port = u16::try_from(raw_port)
                .ok()
                .filter(|p| *p != 0)
                .ok_or_else(|| anyhow::anyhow!("port must be between 1 and 65535"))?;
            let _ = write_static_board(root, &cfg);
            let live = ensure_live_board(root, port)?;
            let launch = open_in_browser(&live.url)
                .map_err(|e| anyhow::anyhow!("{} (live board URL: {})", e, live.url))?;
            let result = json!({
                "url": live.url,
                "started": live.started,
                "browser": launch.program,
                "browser_pid": launch.pid
            });
            Ok(serde_json::to_string_pretty(&result)?)
        }
        other => anyhow::bail!("Unknown MCP tool: {other}"),
    }
}
