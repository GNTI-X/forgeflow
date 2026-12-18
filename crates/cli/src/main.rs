use anyhow::Result;
use chrono::Utc;
use clap::{Parser, Subcommand};
use colored::Colorize;
use forgeflow_core::agents::{detect_agents, install_skills, CodingAgent};
use forgeflow_core::agents_md::{
    count_agents_md_lines, inject_agents_md, is_brownfield, MANAGED_START,
};
use forgeflow_core::board::{build_board_state, write_static_board};
use forgeflow_core::browser::{board_url, ensure_live_board, open_in_browser};
use forgeflow_core::config::{IndexerMode, ProjectConfig, WorkflowDepth};
use forgeflow_core::continuity::{build_handoff_brief, write_handoff_md, HandoffOptions};
use forgeflow_core::mcp_config::{install_mcp_configs, mcp_config_status, McpReport};
use forgeflow_core::registry::ProjectRegistry;
use forgeflow_core::tracker::{
    active_md_path, append_event, create_plan_file, init_workflow_dirs, load_projected_items,
    next_feature_id, sync_active_md, TrackerEvent, WORKFLOW_IGNORE_ENTRIES,
};
use forgeflow_indexer::embedder::build_embedder;
use forgeflow_indexer::mcp::run_mcp_stdio;
use forgeflow_indexer::store::ContextIndex;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(
    name = "forgeflow",
    version,
    about = "Universal coding-agent workflow CLI, sharded tracker, HTML notice board & EmbeddingGemma 2 context indexer"
)]
struct Cli {
    /// Target project directory (defaults to current working directory)
    #[arg(long, global = true)]
    dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize ForgeFlow skills, AGENTS.md managed block, sharded tracker, and optional indexer
    Init {
        /// Project name (defaults to directory name)
        #[arg(long)]
        name: Option<String>,
        /// Comma-separated agents (universal,claude-code,opencode,antigravity,cursor,codex,gemini-cli,windsurf,cline)
        #[arg(long, value_delimiter = ',')]
        agents: Vec<String>,
        /// Install skills for ALL supported coding agents
        #[arg(long)]
        all_agents: bool,
        /// Install skills globally into user home directories
        #[arg(long)]
        global: bool,
        /// Workflow depth: prototype | alpha | beta | ga
        #[arg(long, default_value = "alpha")]
        depth: String,
        /// Optional local context indexer add-on: disabled | text-only | multimodal
        #[arg(long, default_value = "disabled")]
        indexer: String,
        /// Install agent lifecycle hooks (Claude Code, OpenCode, git post-commit)
        #[arg(long, default_value_t = true)]
        hooks: bool,
        /// Skip wiring ForgeFlow's local MCP server into agent configs
        #[arg(long)]
        no_mcp: bool,
        /// Skip generating .workflow/board.html notice board
        #[arg(long)]
        no_board: bool,
    },
    /// Wire ForgeFlow's local MCP server into detected (or chosen) coding agents
    Connect {
        /// Comma-separated agents to configure (defaults to auto-detected)
        #[arg(long, value_delimiter = ',')]
        agents: Vec<String>,
        /// Configure ALL supported coding agents
        #[arg(long)]
        all_agents: bool,
        /// Write user-level configs in home directories instead of project configs
        #[arg(long)]
        global: bool,
    },
    /// Show current project workflow status
    Status {
        /// Compact single-line output for session-start hooks
        #[arg(long)]
        compact: bool,
    },
    /// Verify AGENTS.md 170-line budget, installed skills, and tracker health
    Doctor,
    /// Idempotently upgrade embedded skills, AGENTS.md managed block, and board.html
    Upgrade,
    /// Manage the scalable sharded project tracker
    Track {
        #[command(subcommand)]
        action: TrackAction,
    },
    /// Generate or serve the local HTML Notice Board
    Board {
        /// Serve live HTTP board instead of only writing static .workflow/board.html
        #[arg(long)]
        serve: bool,
        /// Start the live board in the background (if needed) and open it in the default browser
        #[arg(long)]
        open: bool,
        /// Port for live HTTP board
        #[arg(long, default_value_t = 4321)]
        port: u16,
    },
    /// Incrementally index context files (.workflow/, AGENTS.md, docs/) using BLAKE3 hashing
    Index {
        #[arg(long)]
        quiet: bool,
        #[arg(long)]
        changed_only: bool,
    },
    /// Sub-second semantic + lexical search across project context
    Search {
        /// Search query
        query: String,
        /// Max results
        #[arg(short, long, default_value_t = 6)]
        limit: usize,
        /// Use EmbeddingGemma 2 code retrieval prefix
        #[arg(long)]
        code: bool,
    },
    /// Run the JSON-RPC 2.0 MCP stdio server for coding agents
    Mcp,
    /// List all ForgeFlow projects registered on this machine
    Projects,
    /// Show where work stands across ForgeFlow and every local coding-agent harness
    Handoff {
        /// Write the brief to .workflow/HANDOFF.md (gitignored, local only)
        #[arg(long)]
        write: bool,
        /// Emit structured JSON instead of markdown
        #[arg(long)]
        json: bool,
        /// Limit to harnesses: opencode, claude-code, codex, antigravity, antigravity-cli, copilot (comma-separated)
        #[arg(long)]
        harness: Option<String>,
        /// Maximum sessions per harness
        #[arg(long, default_value_t = 3)]
        limit: usize,
        /// Include recent sessions from other projects too
        #[arg(long)]
        all_projects: bool,
    },
}

#[derive(Subcommand)]
enum TrackAction {
    /// Add a new feature/task and scaffold its sharded plan file
    Add {
        /// Feature or task title
        title: String,
        /// Phase: scope | architect | develop | verify | done
        #[arg(long, default_value = "scope")]
        phase: String,
        /// Agent or owner name
        #[arg(long, default_value = "human")]
        agent: String,
        /// Also scaffold .workflow/plans/NNN-slug.md
        #[arg(long, default_value_t = true)]
        with_plan: bool,
        /// Optional notes
        #[arg(long)]
        notes: Option<String>,
    },
    /// Update phase or status of an existing feature ID
    Update {
        /// Feature ID (e.g. F-001)
        id: String,
        /// New phase: scope | architect | develop | verify | done
        #[arg(long)]
        phase: Option<String>,
        /// New status: open | in_progress | blocked | accepted | done
        #[arg(long)]
        status: Option<String>,
        /// Agent name (defaults to keeping the current value on update)
        #[arg(long)]
        agent: Option<String>,
        /// Optional notes
        #[arg(long)]
        notes: Option<String>,
    },
    /// List projected tracker items
    List {
        #[arg(long)]
        phase: Option<String>,
    },
    /// Regenerate capped ACTIVE.md, static board-data.js, and global project registry
    Sync {
        #[arg(long)]
        quiet: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let root = match cli.dir {
        Some(d) => d,
        None => env::current_dir()?,
    };

    match cli.command {
        Commands::Init {
            name,
            agents,
            all_agents,
            global,
            depth,
            indexer,
            hooks,
            no_mcp,
            no_board,
        } => cmd_init(
            &root, name, agents, all_agents, global, depth, indexer, hooks, no_mcp, no_board,
        ),
        Commands::Connect {
            agents,
            all_agents,
            global,
        } => cmd_connect(&root, agents, all_agents, global),
        Commands::Status { compact } => cmd_status(&root, compact),
        Commands::Doctor => cmd_doctor(&root),
        Commands::Upgrade => cmd_upgrade(&root),
        Commands::Track { action } => cmd_track(&root, action),
        Commands::Board { serve, open, port } => cmd_board(&root, serve, open, port),
        Commands::Index {
            quiet,
            changed_only: _,
        } => cmd_index(&root, quiet),
        Commands::Search { query, limit, code } => cmd_search(&root, &query, limit, code),
        Commands::Mcp => run_mcp_stdio(&root),
        Commands::Projects => cmd_projects(),
        Commands::Handoff {
            write,
            json,
            harness,
            limit,
            all_projects,
        } => cmd_handoff(&root, write, json, harness, limit, all_projects),
    }
}

#[allow(clippy::too_many_arguments)]
fn cmd_init(
    root: &Path,
    name: Option<String>,
    agent_args: Vec<String>,
    all_agents: bool,
    global: bool,
    depth_str: String,
    indexer_str: String,
    hooks: bool,
    no_mcp: bool,
    no_board: bool,
) -> Result<()> {
    let project_name = name.unwrap_or_else(|| {
        root.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project")
            .to_string()
    });
    let brownfield = is_brownfield(root);
    let depth: WorkflowDepth = depth_str.parse()?;
    let indexer_mode: IndexerMode = indexer_str.parse()?;

    let target_agents: Vec<CodingAgent> = if all_agents {
        CodingAgent::all().to_vec()
    } else if !agent_args.is_empty() {
        agent_args
            .iter()
            .map(|s| s.parse::<CodingAgent>())
            .collect::<Result<Vec<_>>>()?
    } else {
        detect_agents(root)
    };

    init_workflow_dirs(root)?;
    let install_report = install_skills(root, &target_agents, global, hooks)?;
    let mcp_report = if no_mcp {
        McpReport::default()
    } else {
        install_mcp_configs(root, &target_agents, global)?
    };
    let agents_md = inject_agents_md(root, 170, true)?;

    let mut cfg = ProjectConfig::new(project_name, brownfield);
    cfg.depth = depth;
    cfg.indexer_mode = indexer_mode;
    cfg.installed_agents = target_agents.iter().map(|a| a.slug().to_string()).collect();
    cfg.save(root)?;

    sync_active_md(root, &cfg)?;
    if !no_board {
        write_static_board(root, &cfg)?;
    }
    let _ = ProjectRegistry::register_project(root, &cfg);

    println!(
        "{} Initialized ForgeFlow for {}",
        "✓".green().bold(),
        cfg.project_name.bold()
    );
    println!(
        "  Mode: {} | Depth: {} | Indexer: {}",
        if brownfield {
            "Brownfield (run /audit first)"
        } else {
            "Greenfield (run /scope first)"
        },
        cfg.depth.as_str(),
        cfg.indexer_mode.as_str()
    );
    println!(
        "  Skills: {} installed across {} target(s)",
        install_report.skill_count,
        install_report.target_dirs.len()
    );
    for d in &install_report.target_dirs {
        println!("    - {}", d.display());
    }
    println!(
        "  AGENTS.md: {} ({} / {} lines)",
        agents_md.path.display(),
        agents_md.line_count,
        cfg.agents_md_budget
    );
    if !no_mcp {
        println!(
            "  MCP: {}/{} configs written (server: `forgeflow mcp`)",
            mcp_report.written(),
            mcp_report.configured()
        );
        print_mcp_report(root, &mcp_report);
    }
    if !no_board {
        println!(
            "  Notice Board: .workflow/board.html (run `forgeflow board --serve` for live mode)"
        );
    }

    if cfg.indexer_mode != IndexerMode::Disabled {
        let embedder = build_embedder(cfg.indexer_mode, cfg.embedding_dim);
        let mut idx = ContextIndex::open(root)?;
        let stats = idx.reindex_incremental(root, cfg.indexer_mode, embedder.as_ref())?;
        println!(
            "  Context Index: {} files indexed ({} chunks) in {}ms [{}]",
            stats.files_reindexed, stats.chunks_written, stats.elapsed_ms, stats.backend
        );
    }

    Ok(())
}

fn cmd_status(root: &Path, compact: bool) -> Result<()> {
    let cfg = ProjectConfig::load(root)?;
    let items = load_projected_items(root)?;
    let shipped = items
        .iter()
        .filter(|i| i.phase == "done" || i.status == "done")
        .count();
    let active = items.len().saturating_sub(shipped);
    let lines = count_agents_md_lines(root);

    if compact {
        println!(
            "[ForgeFlow] {} | depth={} | active={} shipped={} | AGENTS.md={}/{}L | read .workflow/ACTIVE.md",
            cfg.project_name, cfg.depth.as_str(), active, shipped, lines, cfg.agents_md_budget
        );
        return Ok(());
    }

    println!(
        "{} ({})",
        cfg.project_name.bold(),
        cfg.depth.as_str().cyan()
    );
    println!("  AGENTS.md : {} / {} lines", lines, cfg.agents_md_budget);
    println!(
        "  Tracker   : {} active, {} shipped ({} total)",
        active,
        shipped,
        items.len()
    );
    println!("  Indexer   : {}", cfg.indexer_mode.as_str());
    println!("  Active Win: {}", active_md_path(root).display());
    Ok(())
}

fn cmd_handoff(
    root: &Path,
    write: bool,
    json: bool,
    harness: Option<String>,
    limit: usize,
    all_projects: bool,
) -> Result<()> {
    let opts = HandoffOptions {
        limit,
        harness,
        all_projects,
        home: None,
    };
    let mut brief = build_handoff_brief(root, &opts)?;
    if write {
        let path = write_handoff_md(root, &brief.markdown)?;
        brief.written_path = Some(path.display().to_string());
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&brief)?);
    } else {
        print!("{}", brief.markdown);
        if let Some(path) = &brief.written_path {
            println!("\nWritten locally to {path} (gitignored).");
        }
    }
    Ok(())
}

fn cmd_doctor(root: &Path) -> Result<()> {
    let cfg = ProjectConfig::load(root)?;
    let lines = count_agents_md_lines(root);
    let agents_content = fs::read_to_string(root.join("AGENTS.md")).unwrap_or_default();
    let has_block = agents_content.contains(MANAGED_START);
    let active_lines = fs::read_to_string(active_md_path(root))
        .map(|s| s.lines().count())
        .unwrap_or(0);

    let mut issues = 0;
    if has_block {
        println!(
            "{} AGENTS.md contains ForgeFlow managed router block",
            "✓".green()
        );
    } else {
        println!(
            "{} AGENTS.md is missing managed block (run `forgeflow upgrade`)",
            "✗".red()
        );
        issues += 1;
    }

    let installed: Vec<CodingAgent> = cfg
        .installed_agents
        .iter()
        .filter_map(|s| s.parse::<CodingAgent>().ok())
        .collect();
    let agents = if installed.is_empty() {
        detect_agents(root)
    } else {
        installed
    };
    for agent in agents {
        if let Some((path, configured)) = mcp_config_status(root, agent) {
            if configured {
                println!(
                    "{} MCP {} wired ({})",
                    "✓".green(),
                    agent.slug(),
                    rel_display(root, &path)
                );
            } else {
                println!(
                    "{} MCP {} not wired ({}) — run `forgeflow connect`",
                    "!".yellow().bold(),
                    agent.slug(),
                    rel_display(root, &path)
                );
            }
        }
    }

    if lines <= cfg.agents_md_budget {
        println!(
            "{} AGENTS.md line budget OK ({lines} / {})",
            "✓".green(),
            cfg.agents_md_budget
        );
    } else {
        println!(
            "{} AGENTS.md over budget ({lines} > {} lines) — run `/sync` to prune stale truths",
            "!".yellow().bold(),
            cfg.agents_md_budget
        );
        issues += 1;
    }

    let wf_ignore = fs::read_to_string(root.join(".workflow/.gitignore")).unwrap_or_default();
    let wf_ignore_lines: Vec<&str> = wf_ignore.lines().map(str::trim).collect();
    let private_ignored = WORKFLOW_IGNORE_ENTRIES
        .iter()
        .all(|entry| wf_ignore_lines.contains(entry));
    if private_ignored {
        println!(
            "{} Private security/review/handoff files are gitignored (.workflow/.gitignore)",
            "✓".green()
        );
    } else {
        println!(
            "{} Private security/review/handoff files may not be ignored — run `forgeflow upgrade` to refresh .workflow/.gitignore",
            "!".yellow().bold()
        );
        issues += 1;
    }

    if active_lines <= cfg.active_md_max_lines {
        println!(
            "{} .workflow/ACTIVE.md capped cleanly ({active_lines} / {})",
            "✓".green(),
            cfg.active_md_max_lines
        );
    } else {
        println!(
            "{} .workflow/ACTIVE.md exceeds cap (run `forgeflow track sync`)",
            "!".yellow()
        );
        issues += 1;
    }

    let emb = forgeflow_indexer::embedder::embedding_model_status(cfg.indexer_mode);
    if emb.mode == "disabled" {
        println!(
            "• Context indexer disabled (enable with `forgeflow init --indexer text-only|multimodal`)"
        );
    } else if emb.cached {
        println!(
            "{} EmbeddingGemma 2 ready ({} {}, ~{} MB, cached at {})",
            "✓".green(),
            emb.mode,
            emb.precision,
            emb.download_mb,
            emb.cache_dir
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        );
    } else {
        println!(
            "{} EmbeddingGemma 2 model not cached yet ({} {}, ~{} MB download within {} MB budget; will fetch on next index)",
            "!".yellow().bold(),
            emb.mode,
            emb.precision,
            emb.download_mb,
            emb.max_download_mb
        );
        if !emb.fits_budget() {
            println!(
                "  ! Planned download exceeds the budget — raise FORGEFLOW_EMBEDDING_MAX_MB or reuse a local copy via FORGEFLOW_EMBEDDING_MODEL_DIR"
            );
        }
    }
    if emb.mode != "disabled" && !emb.runtime_available {
        println!(
            "  • This binary was built without `--features onnx`; using the local hash + FTS5 embedder"
        );
    }
    if let Some(note) = &emb.note {
        println!("  • {note}");
    }

    if issues == 0 {
        println!("\nAll ForgeFlow checks passed.");
    }
    Ok(())
}

fn cmd_upgrade(root: &Path) -> Result<()> {
    let cfg = ProjectConfig::load(root)?;
    let agents: Vec<CodingAgent> = cfg
        .installed_agents
        .iter()
        .filter_map(|s| s.parse::<CodingAgent>().ok())
        .collect();
    let agents = if agents.is_empty() {
        detect_agents(root)
    } else {
        agents
    };

    init_workflow_dirs(root)?;
    install_skills(root, &agents, false, true)?;
    let mcp_report = install_mcp_configs(root, &agents, false)?;
    inject_agents_md(root, cfg.agents_md_budget, true)?;
    sync_active_md(root, &cfg)?;
    write_static_board(root, &cfg)?;
    let _ = ProjectRegistry::register_project(root, &cfg);
    println!(
        "{} Upgraded ForgeFlow skills, hooks, MCP configs ({} written), AGENTS.md block, ACTIVE.md, private findings ignore, and board.html.",
        "✓".green(),
        mcp_report.written()
    );
    Ok(())
}

fn cmd_connect(root: &Path, agent_args: Vec<String>, all_agents: bool, global: bool) -> Result<()> {
    let target_agents: Vec<CodingAgent> = if all_agents {
        CodingAgent::all().to_vec()
    } else if !agent_args.is_empty() {
        agent_args
            .iter()
            .map(|s| s.parse::<CodingAgent>())
            .collect::<Result<Vec<_>>>()?
    } else {
        detect_agents(root)
    };

    let report = install_mcp_configs(root, &target_agents, global)?;
    println!(
        "{} ForgeFlow MCP wiring complete ({} scope, server: `forgeflow mcp`)",
        "✓".green().bold(),
        if global { "global" } else { "project" }
    );
    print_mcp_report(root, &report);
    if report.configured() == 0 {
        println!(
            "  No agent config targets found. Pass `--agents opencode,claude-code,cursor,gemini-cli,codex,antigravity,windsurf`."
        );
    }
    Ok(())
}

fn rel_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn print_mcp_report(root: &Path, report: &McpReport) {
    for entry in &report.entries {
        match (&entry.path, &entry.note) {
            (Some(path), Some(note)) => println!(
                "    ! {} → {} — {}",
                entry.agent.slug(),
                rel_display(root, path),
                note
            ),
            (Some(path), None) => println!(
                "    ✓ {} → {} ({})",
                entry.agent.slug(),
                rel_display(root, path),
                if entry.changed {
                    "written"
                } else {
                    "already configured"
                }
            ),
            (None, Some(note)) => println!("    ! {} — {}", entry.agent.slug(), note),
            (None, None) => println!("    ! {} — skipped", entry.agent.slug()),
        }
    }
}

fn cmd_track(root: &Path, action: TrackAction) -> Result<()> {
    let cfg = ProjectConfig::load(root)?;
    match action {
        TrackAction::Add {
            title,
            phase,
            agent,
            with_plan,
            notes,
        } => {
            let id = next_feature_id(root)?;
            let spec_path = if with_plan {
                let p = create_plan_file(root, &id, &title, cfg.depth.as_str())?;
                Some(
                    p.strip_prefix(root)
                        .unwrap_or(&p)
                        .to_string_lossy()
                        .replace('\\', "/"),
                )
            } else {
                None
            };
            let ev = TrackerEvent {
                id: id.clone(),
                title: title.clone(),
                phase,
                status: "open".to_string(),
                agent,
                spec_path: spec_path.clone(),
                notes,
                updated_at: Utc::now(),
            };
            append_event(root, &ev)?;
            sync_active_md(root, &cfg)?;
            let _ = write_static_board(root, &cfg);
            let _ = ProjectRegistry::register_project(root, &cfg);
            println!("{} Added {} — {}", "✓".green(), id.bold(), title);
            if let Some(sp) = spec_path {
                println!("  Spec scaffolded: {sp}");
            }
        }
        TrackAction::Update {
            id,
            phase,
            status,
            agent,
            notes,
        } => {
            let items = load_projected_items(root)?;
            let current = items
                .into_iter()
                .find(|i| i.id.eq_ignore_ascii_case(&id))
                .ok_or_else(|| anyhow::anyhow!("Tracker item not found: {id}"))?;
            let updated = TrackerEvent {
                id: current.id.clone(),
                title: current.title,
                phase: phase.unwrap_or(current.phase),
                status: status.unwrap_or(current.status),
                agent: agent.unwrap_or(current.agent),
                spec_path: current.spec_path,
                notes: notes.or(current.notes),
                updated_at: Utc::now(),
            };
            append_event(root, &updated)?;
            sync_active_md(root, &cfg)?;
            let _ = write_static_board(root, &cfg);
            let _ = ProjectRegistry::register_project(root, &cfg);
            println!(
                "{} Updated {} -> [{}/{}]",
                "✓".green(),
                updated.id.bold(),
                updated.phase,
                updated.status
            );
        }
        TrackAction::List { phase } => {
            let mut items = load_projected_items(root)?;
            if let Some(p) = phase {
                items.retain(|i| i.phase.eq_ignore_ascii_case(&p));
            }
            if items.is_empty() {
                println!("No tracker items found.");
            } else {
                for item in items {
                    println!(
                        "{:<7} [{:<9} / {:<11}] {} ({})",
                        item.id.bold(),
                        item.phase,
                        item.status,
                        item.title,
                        item.agent
                    );
                }
            }
        }
        TrackAction::Sync { quiet } => {
            sync_active_md(root, &cfg)?;
            let _ = write_static_board(root, &cfg);
            let _ = ProjectRegistry::register_project(root, &cfg);
            if !quiet {
                println!(
                    "{} Synced .workflow/ACTIVE.md, board-data.js, and global registry.",
                    "✓".green()
                );
            }
        }
    }
    Ok(())
}

fn cmd_board(root: &Path, serve: bool, open: bool, port: u16) -> Result<()> {
    if port == 0 {
        anyhow::bail!("Port must be between 1 and 65535");
    }
    let cfg = ProjectConfig::load(root)?;
    let html_path = write_static_board(root, &cfg)?;
    if !serve && !open {
        println!(
            "{} Notice Board written to {}",
            "✓".green(),
            html_path.display()
        );
        println!(
            "  Open it in your browser with `forgeflow board --open`, or run `forgeflow board --serve` for live updates."
        );
        return Ok(());
    }

    if serve {
        let addr = format!("127.0.0.1:{port}");
        let server = tiny_http::Server::http(&addr)
            .map_err(|e| anyhow::anyhow!("Failed to bind {addr}: {e}"))?;
        let url = board_url(port);
        println!(
            "{} ForgeFlow Notice Board live at {}",
            "✓".green().bold(),
            url
        );
        if open {
            match open_in_browser(&url) {
                Ok(_) => println!("  Opened in the default browser."),
                Err(e) => println!(
                    "  {} Could not open browser automatically: {e}",
                    "!".yellow()
                ),
            }
        }

        for request in server.incoming_requests() {
            let req_url = request.url().to_string();
            let (body, content_type) = match req_url.as_str() {
                "/api/state" => {
                    let state = build_board_state(root, &cfg)?;
                    (serde_json::to_string(&state)?, "application/json")
                }
                "/board-data.js" => {
                    let state = build_board_state(root, &cfg)?;
                    (
                        format!(
                            "window.__FORGEFLOW_DATA__ = {};\n",
                            serde_json::to_string(&state)?
                        ),
                        "application/javascript; charset=utf-8",
                    )
                }
                _ => (
                    fs::read_to_string(&html_path).unwrap_or_default(),
                    "text/html; charset=utf-8",
                ),
            };
            let header =
                tiny_http::Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes())
                    .unwrap();
            let _ = request.respond(tiny_http::Response::from_string(body).with_header(header));
        }
        return Ok(());
    }

    let live = ensure_live_board(root, port)?;
    match open_in_browser(&live.url) {
        Ok(launch) => {
            println!(
                "{} Opened ForgeFlow Notice Board in the default browser at {}",
                "✓".green().bold(),
                live.url
            );
            if live.started {
                println!("  Live server started in the background (port {port}).");
            } else {
                println!("  Reusing the live server already running on port {port}.");
            }
            println!(
                "  Browser command: {} (pid {})",
                launch.program,
                launch.pid.unwrap_or_default()
            );
        }
        Err(e) => {
            return Err(e.context(format!(
                "Live Notice Board is running at {}, but the browser could not be opened automatically",
                live.url
            )));
        }
    }
    Ok(())
}

fn cmd_index(root: &Path, quiet: bool) -> Result<()> {
    let cfg = ProjectConfig::load(root)?;
    let embedder = build_embedder(cfg.indexer_mode, cfg.embedding_dim);
    let mut idx = ContextIndex::open(root)?;
    let stats = idx.reindex_incremental(root, cfg.indexer_mode, embedder.as_ref())?;
    if !quiet {
        println!(
            "{} Indexed {} changed / {} unchanged / {} deleted ({} chunks) in {}ms [{}]",
            "✓".green(),
            stats.files_reindexed,
            stats.files_skipped_unchanged,
            stats.files_deleted,
            stats.chunks_written,
            stats.elapsed_ms,
            stats.backend
        );
    }
    Ok(())
}

fn cmd_search(root: &Path, query: &str, limit: usize, code: bool) -> Result<()> {
    let cfg = ProjectConfig::load(root)?;
    let embedder = build_embedder(cfg.indexer_mode, cfg.embedding_dim);
    let idx = ContextIndex::open(root)?;
    let hits = idx.search(query, limit, code, embedder.as_ref())?;
    if hits.is_empty() {
        println!("No matching context chunks found. Run `forgeflow index` first.");
        return Ok(());
    }
    for (i, hit) in hits.iter().enumerate() {
        println!(
            "{}. {} :: {} (score {:.3}, {})",
            i + 1,
            hit.path.cyan().bold(),
            hit.heading,
            hit.score,
            hit.modality
        );
        println!("   {}\n", hit.snippet.replace('\n', " "));
    }
    Ok(())
}

fn cmd_projects() -> Result<()> {
    let reg = ProjectRegistry::load()?;
    if reg.projects.is_empty() {
        println!("No ForgeFlow projects registered yet. Run `forgeflow init` inside any repo.");
        return Ok(());
    }
    for p in reg.projects {
        println!(
            "{:<22} {:<10} active={:<3} shipped={:<3} AGENTS.md={}/{}L  {}",
            p.name.bold(),
            p.depth.cyan(),
            p.active_items,
            p.shipped_items,
            p.agents_md_lines,
            p.agents_md_budget,
            p.path.display()
        );
    }
    Ok(())
}
