use anyhow::{Context, Result};
use chrono::Utc;
use clap::{Parser, Subcommand};
use colored::Colorize;
use forgeflow_core::agents::{detect_agents, install_skills, CodingAgent};
use forgeflow_core::agents_md::{
    count_agents_md_lines, inject_agents_md, is_brownfield, managed_block_range,
};
use forgeflow_core::board::{build_board_state, write_static_board};
use forgeflow_core::browser::{board_deep_url, board_url, ensure_live_board, open_in_browser};
use forgeflow_core::comments::{
    add_comment, list_comments, open_comment_count, reply_to_comment, set_comment_status,
};
use forgeflow_core::config::{IndexerMode, ProjectConfig, WorkflowDepth};
use forgeflow_core::context::{discover_context_files, read_context_file, read_context_section};
use forgeflow_core::continuity::{build_handoff_brief, write_handoff_md, HandoffOptions};
use forgeflow_core::feedback::{submit_with_gh, FeedbackDraft, FeedbackKind};
use forgeflow_core::mcp_config::{install_mcp_configs, mcp_config_status, McpReport};
use forgeflow_core::onboarding::{
    build_onboarding_recon, onboarding_status, render_onboarding_report,
};
use forgeflow_core::registry::ProjectRegistry;
use forgeflow_core::tracker::{
    active_md_path, append_event, create_plan_file, ensure_build_plan, init_workflow_dirs,
    load_projected_items, next_feature_id, sync_active_md, sync_progress_tracker_md, TrackerEvent,
    WORKFLOW_IGNORE_ENTRIES,
};
use forgeflow_core::update::{
    check_for_update, check_for_update_force, cli_asset_name, onnx_companion_runtime,
    release_asset_url, release_checksums_url, update_notice, UpdateInfo,
};
use forgeflow_indexer::embedder::build_embedder;
use forgeflow_indexer::mcp::run_mcp_stdio;
use forgeflow_indexer::store::ContextIndex;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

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
        /// Optional human-facing context directory (e.g. `context`); auto-detected if `context/` exists
        #[arg(long)]
        context_dir: Option<String>,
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
    /// Recon the repository and report onboarding readiness (context files, stack, tests, CI)
    Onboard {
        /// Emit structured JSON for agents and tooling
        #[arg(long)]
        json: bool,
        /// Exit non-zero while onboarding is incomplete (for CI and agent verification)
        #[arg(long)]
        check: bool,
    },
    /// Verify AGENTS.md 170-line budget, onboarding readiness, and tracker health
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
        /// Deep-link to the Context tab and open this context file (e.g. docs/ARCHITECTURE.md)
        #[arg(long)]
        file: Option<String>,
        /// Deep-link to the board and open this tracker item drawer (e.g. F-001)
        #[arg(long)]
        item: Option<String>,
        /// Deep-link to a tab: board | context | history
        #[arg(long)]
        tab: Option<String>,
    },
    /// List or show discoverable project context files (same set as the board & desktop)
    Context {
        #[command(subcommand)]
        action: ContextAction,
    },
    /// Manage the local highlight-to-agent comment backlog inbox
    Comments {
        #[command(subcommand)]
        action: CommentsAction,
    },
    /// Prepare or submit sanitized upstream feedback (bug report or feature request)
    Feedback {
        /// Feedback kind: feature | bug
        #[arg(long, default_value = "feature")]
        kind: String,
        /// Issue title (sanitized; feature/bug prefix is added automatically)
        #[arg(long)]
        title: String,
        /// Feedback body with `### Section` headings matching the GitHub issue form
        #[arg(long)]
        body: Option<String>,
        /// Read the feedback body from a file (`-` reads stdin)
        #[arg(long)]
        body_file: Option<PathBuf>,
        /// Print only the prefilled GitHub issue-form URL
        #[arg(long, conflicts_with_all = ["open", "submit"])]
        print_url: bool,
        /// Open the prefilled GitHub issue form in the default browser
        #[arg(long, conflicts_with_all = ["print_url", "submit"])]
        open: bool,
        /// Submit with the authenticated GitHub CLI (`gh`) after explicit user approval
        #[arg(long, conflicts_with_all = ["print_url", "open"])]
        submit: bool,
        /// Emit the validated draft as JSON
        #[arg(long)]
        json: bool,
    },
    /// Update the forgeflow binary to the latest GitHub Release (after user approval)
    Update {
        /// Only check whether a newer version exists
        #[arg(long)]
        check: bool,
        /// Reinstall the latest release even when already up to date
        #[arg(long)]
        force: bool,
        /// Emit JSON
        #[arg(long)]
        json: bool,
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
enum ContextAction {
    /// List discoverable context files with kind, size, and line counts
    List {
        /// Emit JSON
        #[arg(long)]
        json: bool,
    },
    /// Print one context file by repository-relative path
    Show {
        /// Repository-relative path from `forgeflow context list`
        path: String,
        /// Emit JSON with metadata + content
        #[arg(long)]
        json: bool,
    },
    /// Print a single markdown section from a context file (useful for files > 64 KiB)
    Section {
        /// Repository-relative path from `forgeflow context list`
        path: String,
        /// Heading text to extract (case-insensitive match)
        #[arg(long)]
        heading: String,
        /// Emit JSON with metadata + section content
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum CommentsAction {
    /// List comments in the local backlog inbox
    List {
        /// open | resolved | all
        #[arg(long, default_value = "all")]
        status: String,
        /// Filter to a context file path
        #[arg(long)]
        file: Option<String>,
        #[arg(long)]
        limit: Option<usize>,
        /// Emit JSON
        #[arg(long)]
        json: bool,
    },
    /// Add a highlight-to-agent comment anchored to a passage in a context file
    Add {
        /// Context file path (from `forgeflow context list`)
        file: String,
        /// Verbatim highlighted passage
        #[arg(long)]
        quote: String,
        /// Comment / question for agents
        #[arg(long)]
        body: String,
        #[arg(long)]
        author: Option<String>,
    },
    /// Reply to a comment and optionally resolve it
    Reply {
        id: String,
        #[arg(long)]
        body: String,
        #[arg(long)]
        author: Option<String>,
        /// Mark resolved at the same time
        #[arg(long)]
        resolve: bool,
    },
    /// Move a comment between open and resolved
    Resolve {
        id: String,
        #[arg(long, default_value = "resolved")]
        status: String,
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
        /// Optional milestone/phase grouping (e.g. "Phase 1 — Core")
        #[arg(long)]
        milestone: Option<String>,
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
        /// New status: open | in_progress | blocked | deferred | accepted | done
        #[arg(long)]
        status: Option<String>,
        /// Agent name (defaults to keeping the current value on update)
        #[arg(long)]
        agent: Option<String>,
        /// Optional milestone/phase grouping (e.g. "Phase 1 — Core")
        #[arg(long)]
        milestone: Option<String>,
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
            context_dir,
            no_board,
        } => cmd_init(
            &root,
            name,
            agents,
            all_agents,
            global,
            depth,
            indexer,
            hooks,
            no_mcp,
            context_dir,
            no_board,
        ),
        Commands::Connect {
            agents,
            all_agents,
            global,
        } => cmd_connect(&root, agents, all_agents, global),
        Commands::Status { compact } => cmd_status(&root, compact),
        Commands::Onboard { json, check } => cmd_onboard(&root, json, check),
        Commands::Doctor => cmd_doctor(&root),
        Commands::Upgrade => cmd_upgrade(&root),
        Commands::Track { action } => cmd_track(&root, action),
        Commands::Board {
            serve,
            open,
            port,
            file,
            item,
            tab,
        } => cmd_board(&root, serve, open, port, file, item, tab),
        Commands::Context { action } => cmd_context(&root, action),
        Commands::Comments { action } => cmd_comments(&root, action),
        Commands::Feedback {
            kind,
            title,
            body,
            body_file,
            print_url,
            open,
            submit,
            json,
        } => cmd_feedback(
            &root, &kind, &title, body, body_file, print_url, open, submit, json,
        ),
        Commands::Update { check, force, json } => cmd_update(&root, check, force, json),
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
    context_dir: Option<String>,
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
    if let Some(dir) = context_dir {
        let norm = forgeflow_core::context::normalize_rel_path(&dir)?;
        cfg.context_dir = Some(norm);
    } else if matches!(fs::symlink_metadata(root.join("context")), Ok(m) if m.is_dir() && !m.file_type().is_symlink())
    {
        cfg.context_dir = Some("context".to_string());
    }
    cfg.save(root)?;

    let _ = ensure_build_plan(root, &cfg);
    sync_active_md(root, &cfg)?;
    let _ = sync_progress_tracker_md(root, &cfg);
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
            "Brownfield (run /onboard first)"
        } else {
            "Greenfield (run /scope first, then /onboard after scaffolding)"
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
    println!(
        "  Next: run `/onboard` in your coding agent to populate AGENTS.md, README.md, docs/ARCHITECTURE.md, .workflow/design.md, and .workflow/scope/scope.md (`forgeflow onboard` shows recon + readiness)."
    );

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
    let onboard = onboarding_status(root);
    let onboard_state = if onboard.complete {
        "complete".to_string()
    } else {
        format!("needed({}/{})", onboard.ready, onboard.total)
    };
    let update = check_for_update(env!("CARGO_PKG_VERSION")).filter(|info| info.update_available);

    if compact {
        println!(
            "[ForgeFlow] {} | depth={} | active={} shipped={} | AGENTS.md={}/{}L | onboard={} | read .workflow/ACTIVE.md",
            cfg.project_name,
            cfg.depth.as_str(),
            active,
            shipped,
            lines,
            cfg.agents_md_budget,
            onboard_state
        );
        if let Some(info) = &update {
            println!("[ForgeFlow Update] {}", update_notice(info));
        }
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
    if onboard.complete {
        println!(
            "  Onboarding: {} ({}/{} context files)",
            "complete".green(),
            onboard.ready,
            onboard.total
        );
    } else {
        println!(
            "  Onboarding: {} ({}/{} context files) — run `/onboard`",
            "NEEDED".yellow().bold(),
            onboard.ready,
            onboard.total
        );
    }
    if let Some(info) = &update {
        println!("  Update    : {}", update_notice(info));
    }
    Ok(())
}

fn cmd_onboard(root: &Path, json: bool, check: bool) -> Result<()> {
    let recon = build_onboarding_recon(root)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&recon)?);
    } else {
        print!("{}", render_onboarding_report(&recon));
    }
    if check && !recon.onboarding.complete {
        anyhow::bail!(
            "onboarding incomplete ({}/{} context files ready) — run /onboard",
            recon.onboarding.ready,
            recon.onboarding.total
        );
    }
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
    let has_block = managed_block_range(&agents_content).is_some();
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

    let onboard = onboarding_status(root);
    if onboard.complete {
        println!(
            "{} Project onboarding complete ({}/{} context files)",
            "✓".green(),
            onboard.ready,
            onboard.total
        );
    } else {
        println!(
            "{} Onboarding incomplete ({}/{} context files) — run `/onboard` in your coding agent so context files contain verified project detail",
            "!".yellow().bold(),
            onboard.ready,
            onboard.total
        );
        for issue in &onboard.issues {
            println!("    - {issue}");
        }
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

    if let Some(info) =
        check_for_update(env!("CARGO_PKG_VERSION")).filter(|info| info.update_available)
    {
        println!(
            "  Update    : ForgeFlow v{} is available (you are on v{}). Ask the user before running `forgeflow update`.",
            info.latest_version, info.current_version
        );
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
            milestone,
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
                milestone,
                notes,
                updated_at: Utc::now(),
            };
            append_event(root, &ev)?;
            sync_active_md(root, &cfg)?;
            let _ = sync_progress_tracker_md(root, &cfg);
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
            milestone,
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
                milestone: milestone.or(current.milestone),
                notes: notes.or(current.notes),
                updated_at: Utc::now(),
            };
            append_event(root, &updated)?;
            sync_active_md(root, &cfg)?;
            let _ = sync_progress_tracker_md(root, &cfg);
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
            let tracker_path = sync_progress_tracker_md(root, &cfg)?;
            let _ = write_static_board(root, &cfg);
            let _ = ProjectRegistry::register_project(root, &cfg);
            if !quiet {
                let rel = tracker_path
                    .strip_prefix(root)
                    .unwrap_or(&tracker_path)
                    .to_string_lossy()
                    .replace('\\', "/");
                println!(
                    "{} Synced .workflow/ACTIVE.md, {rel}, board-data.js, and global registry.",
                    "✓".green()
                );
            }
        }
    }
    Ok(())
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hi = (bytes[i + 1] as char).to_digit(16);
                let lo = (bytes[i + 2] as char).to_digit(16);
                if let (Some(hi), Some(lo)) = (hi, lo) {
                    out.push((hi * 16 + lo) as u8);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return Some(percent_decode(v));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn resolve_board_project(
    default_root: &Path,
    default_cfg: &ProjectConfig,
    query: &str,
) -> Result<(std::path::PathBuf, ProjectConfig)> {
    let Some(requested) = query_param(query, "project")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    else {
        return Ok((default_root.to_path_buf(), default_cfg.clone()));
    };

    let default_canon =
        fs::canonicalize(default_root).unwrap_or_else(|_| default_root.to_path_buf());
    if requested == default_cfg.project_name || requested == default_canon.to_string_lossy() {
        return Ok((default_root.to_path_buf(), default_cfg.clone()));
    }

    let reg = forgeflow_core::registry::ProjectRegistry::load().unwrap_or_default();
    let matched = reg
        .projects
        .iter()
        .find(|p| p.path.to_string_lossy() == requested && p.path.is_dir())
        .or_else(|| {
            reg.projects
                .iter()
                .find(|p| p.name == requested && p.path.is_dir())
        });

    match matched {
        Some(entry) => {
            let cfg = ProjectConfig::load(&entry.path)?;
            Ok((entry.path.clone(), cfg))
        }
        None => anyhow::bail!("Unknown registered project: {requested}"),
    }
}

fn board_projects_payload(
    default_root: &Path,
    default_cfg: &ProjectConfig,
) -> Vec<serde_json::Value> {
    let reg = forgeflow_core::registry::ProjectRegistry::load().unwrap_or_default();
    let default_canon =
        fs::canonicalize(default_root).unwrap_or_else(|_| default_root.to_path_buf());
    let mut entries: Vec<(
        String,
        std::path::PathBuf,
        String,
        usize,
        usize,
        Vec<String>,
    )> = reg
        .projects
        .into_iter()
        .filter(|p| p.path.is_dir())
        .map(|p| {
            (
                p.name,
                p.path,
                p.depth,
                p.active_items,
                p.shipped_items,
                p.tags,
            )
        })
        .collect();

    if !entries.iter().any(|(_, p, _, _, _, _)| p == &default_canon) {
        entries.insert(
            0,
            (
                default_cfg.project_name.clone(),
                default_canon,
                default_cfg.depth.as_str().to_string(),
                0,
                0,
                Vec::new(),
            ),
        );
    }

    let mut name_counts: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for (name, _, _, _, _, _) in &entries {
        *name_counts.entry(name.clone()).or_insert(0) += 1;
    }

    entries
        .into_iter()
        .map(|(name, path, depth, active_items, shipped_items, tags)| {
            let key = if name_counts.get(&name).copied().unwrap_or(0) > 1 {
                path.to_string_lossy().to_string()
            } else {
                name.clone()
            };
            json!({
                "key": key,
                "name": name,
                "path": path.to_string_lossy(),
                "depth": depth,
                "active_items": active_items,
                "shipped_items": shipped_items,
                "tags": tags,
            })
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn board_response(
    root: &Path,
    cfg: &ProjectConfig,
    html_path: &Path,
    method: &str,
    path: &str,
    query: &str,
    body: &str,
    content_type: &str,
) -> (u16, String, &'static str) {
    let out: Result<(u16, String, &'static str)> = (|| match (method, path) {
        ("GET" | "HEAD", "/api/projects") => {
            let projects = board_projects_payload(root, cfg);
            Ok((
                200,
                serde_json::to_string(&projects)?,
                "application/json; charset=utf-8",
            ))
        }
        ("GET" | "HEAD", "/api/state") => {
            let (target_root, target_cfg) = resolve_board_project(root, cfg, query)?;
            let state = build_board_state(&target_root, &target_cfg)?;
            Ok((
                200,
                serde_json::to_string(&state)?,
                "application/json; charset=utf-8",
            ))
        }
        ("GET" | "HEAD", "/api/context") => {
            let (target_root, _) = resolve_board_project(root, cfg, query)?;
            let target = query_param(query, "path")
                .ok_or_else(|| anyhow::anyhow!("Missing ?path= query parameter"))?;
            let heading = query_param(query, "heading").filter(|s| !s.trim().is_empty());
            let file = match heading.as_deref() {
                Some(h) => read_context_section(&target_root, &target, h)?,
                None => read_context_file(&target_root, &target)?,
            };
            Ok((
                200,
                serde_json::to_string(&file)?,
                "application/json; charset=utf-8",
            ))
        }
        ("GET" | "HEAD", "/api/comments") => {
            let (target_root, _) = resolve_board_project(root, cfg, query)?;
            let status = query_param(query, "status");
            let file = query_param(query, "file");
            let limit = query_param(query, "limit").and_then(|v| v.parse::<usize>().ok());
            let comments = list_comments(
                &target_root,
                status.as_deref(),
                file.as_deref(),
                limit.map(|n| n.clamp(1, 500)),
            )?;
            Ok((
                200,
                serde_json::to_string(&comments)?,
                "application/json; charset=utf-8",
            ))
        }
        ("POST", "/api/comments") => {
            let (target_root, target_cfg) = resolve_board_project(root, cfg, query)?;
            if !content_type
                .to_ascii_lowercase()
                .starts_with("application/json")
            {
                return Ok((
                    415,
                    json!({ "error": "Content-Type must be application/json" }).to_string(),
                    "application/json; charset=utf-8",
                ));
            }
            if body.len() > 160 * 1024 {
                anyhow::bail!("Request body is too large");
            }
            let payload: serde_json::Value =
                serde_json::from_str(body).map_err(|e| anyhow::anyhow!("Invalid JSON: {e}"))?;
            let action = payload
                .get("action")
                .and_then(|v| v.as_str())
                .unwrap_or("add");
            let get = |key: &str| payload.get(key).and_then(|v| v.as_str()).unwrap_or("");
            let comment = match action {
                "add" => add_comment(
                    &target_root,
                    get("file"),
                    get("quote"),
                    get("body"),
                    payload.get("author").and_then(|v| v.as_str()),
                )?,
                "reply" => reply_to_comment(
                    &target_root,
                    get("id"),
                    get("body"),
                    payload.get("author").and_then(|v| v.as_str()),
                    payload.get("resolve").and_then(|v| v.as_bool()),
                )?,
                "resolve" => set_comment_status(
                    &target_root,
                    get("id"),
                    payload
                        .get("status")
                        .and_then(|v| v.as_str())
                        .unwrap_or("resolved"),
                )?,
                other => anyhow::bail!("Unknown comment action: {other}"),
            };
            let _ = write_static_board(&target_root, &target_cfg);
            let state = build_board_state(&target_root, &target_cfg)?;
            let body = serde_json::to_string(&json!({
                "comment": comment,
                "state": state,
            }))?;
            Ok((200, body, "application/json; charset=utf-8"))
        }
        ("GET" | "HEAD", "/board-data.js") => {
            let (target_root, target_cfg) = resolve_board_project(root, cfg, query)?;
            let state = build_board_state(&target_root, &target_cfg)?;
            Ok((
                200,
                format!(
                    "window.__FORGEFLOW_DATA__ = {};\n",
                    serde_json::to_string(&state)?
                ),
                "application/javascript; charset=utf-8",
            ))
        }
        ("GET" | "HEAD", _) if path.starts_with("/api/") => Ok((
            404,
            json!({ "error": format!("Unknown API route: {path}") }).to_string(),
            "application/json; charset=utf-8",
        )),
        ("GET" | "HEAD", _) => Ok((
            200,
            fs::read_to_string(html_path).unwrap_or_default(),
            "text/html; charset=utf-8",
        )),
        _ => Ok((
            405,
            json!({ "error": format!("Method not allowed: {method}") }).to_string(),
            "application/json; charset=utf-8",
        )),
    })();
    match out {
        Ok(v) => v,
        Err(err) => (
            400,
            json!({ "error": format!("{err:#}") }).to_string(),
            "application/json; charset=utf-8",
        ),
    }
}

#[derive(Debug)]
struct BoardDeepLink {
    tab: Option<String>,
    file: Option<String>,
    item: Option<String>,
}

fn resolve_board_deep_link(
    root: &Path,
    file: Option<String>,
    item: Option<String>,
    tab: Option<String>,
) -> Result<BoardDeepLink> {
    let file = file.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let item = item.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let tab = tab
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    if let Some(tab) = &tab {
        if !matches!(tab.as_str(), "board" | "context" | "history") {
            anyhow::bail!("Unknown board tab: {tab} (expected board|context|history)");
        }
    }
    if let Some(path) = &file {
        let _ = read_context_file(root, path)?;
    }
    if let Some(id) = &item {
        let items = load_projected_items(root)?;
        if !items.iter().any(|i| i.id == *id) {
            anyhow::bail!("Unknown tracker item: {id}");
        }
    }
    let effective_tab = tab.or_else(|| {
        if file.is_some() {
            Some("context".to_string())
        } else if item.is_some() {
            Some("board".to_string())
        } else {
            None
        }
    });
    Ok(BoardDeepLink {
        tab: effective_tab,
        file,
        item,
    })
}

#[allow(clippy::too_many_arguments)]
fn cmd_board(
    root: &Path,
    serve: bool,
    open: bool,
    port: u16,
    file: Option<String>,
    item: Option<String>,
    tab: Option<String>,
) -> Result<()> {
    if port == 0 {
        anyhow::bail!("Port must be between 1 and 65535");
    }
    let cfg = ProjectConfig::load(root)?;
    let link = resolve_board_deep_link(root, file, item, tab)?;
    let target_url = board_deep_url(
        port,
        link.tab.as_deref(),
        link.file.as_deref(),
        link.item.as_deref(),
    );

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
        if target_url != board_url(port) {
            println!("  Deep link: {target_url}");
        }
        return Ok(());
    }

    if serve {
        let addr = format!("127.0.0.1:{port}");
        let server = tiny_http::Server::http(&addr)
            .map_err(|e| anyhow::anyhow!("Failed to bind {addr}: {e}"))?;
        println!(
            "{} ForgeFlow Notice Board live at {}",
            "✓".green().bold(),
            target_url
        );
        if open {
            match open_in_browser(&target_url) {
                Ok(_) => println!("  Opened in the default browser."),
                Err(e) => println!(
                    "  {} Could not open browser automatically: {e}",
                    "!".yellow()
                ),
            }
        }

        for mut request in server.incoming_requests() {
            let req_url = request.url().to_string();
            let (path, query) = req_url.split_once('?').unwrap_or((&req_url, ""));
            let method = request.method().as_str().to_ascii_uppercase();
            let content_type = request
                .headers()
                .iter()
                .find(|h| h.field.equiv("Content-Type"))
                .map(|h| h.value.as_str().to_string())
                .unwrap_or_default();
            let forbidden_origin = request
                .headers()
                .iter()
                .find(|h| h.field.equiv("Origin"))
                .map(|h| h.value.as_str().to_string())
                .filter(|origin| {
                    let origin = origin.to_ascii_lowercase();
                    !(origin.starts_with("http://127.0.0.1:")
                        || origin.starts_with("http://localhost:"))
                });

            let mut body = String::new();
            if method == "POST" {
                let _ = request
                    .as_reader()
                    .take(160 * 1024 + 1)
                    .read_to_string(&mut body);
            }

            let (status, payload, reply_type) = if forbidden_origin.is_some() {
                (
                    403,
                    json!({ "error": "Cross-origin comment writes are not allowed" }).to_string(),
                    "application/json; charset=utf-8",
                )
            } else {
                board_response(
                    root,
                    &cfg,
                    &html_path,
                    &method,
                    path,
                    query,
                    &body,
                    &content_type,
                )
            };
            let content_header =
                tiny_http::Header::from_bytes(&b"Content-Type"[..], reply_type.as_bytes()).unwrap();
            let cache_header =
                tiny_http::Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap();
            let response = tiny_http::Response::from_string(payload)
                .with_status_code(status)
                .with_header(content_header)
                .with_header(cache_header);
            let _ = request.respond(response);
        }
        return Ok(());
    }

    let live = ensure_live_board(root, port)?;
    match open_in_browser(&target_url) {
        Ok(launch) => {
            println!(
                "{} Opened ForgeFlow Notice Board in the default browser at {}",
                "✓".green().bold(),
                target_url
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
                target_url
            )));
        }
    }
    Ok(())
}

fn cmd_context(root: &Path, action: ContextAction) -> Result<()> {
    match action {
        ContextAction::List { json } => {
            let files = discover_context_files(root)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&files)?);
            } else if files.is_empty() {
                println!("No context files found yet.");
            } else {
                for file in files {
                    let trunc = if file.truncated { " · truncated" } else { "" };
                    println!(
                        "{:<42} {:<7} {:>4} lines · {:>7} B{}",
                        file.path, file.kind, file.lines, file.bytes, trunc
                    );
                }
            }
        }
        ContextAction::Show { path, json } => {
            let file = read_context_file(root, &path)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&file)?);
            } else {
                print!("{}", file.content);
                if !file.content.ends_with('\n') {
                    println!();
                }
            }
        }
        ContextAction::Section {
            path,
            heading,
            json,
        } => {
            let file = read_context_section(root, &path, &heading)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&file)?);
            } else {
                print!("{}", file.content);
                if !file.content.ends_with('\n') {
                    println!();
                }
            }
        }
    }
    Ok(())
}

fn cmd_comments(root: &Path, action: CommentsAction) -> Result<()> {
    match action {
        CommentsAction::List {
            status,
            file,
            limit,
            json,
        } => {
            let comments = list_comments(root, Some(&status), file.as_deref(), limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&comments)?);
            } else if comments.is_empty() {
                println!("No comments in the local backlog inbox.");
            } else {
                for c in comments {
                    println!(
                        "{} [{}] {} :: \"{}\"",
                        c.id.bold(),
                        c.status,
                        c.file,
                        c.quote.replace('\n', " ")
                    );
                    println!("  {} ({})", c.body, c.author);
                    for r in &c.replies {
                        println!("  ↳ {}: {}", r.author, r.body);
                    }
                }
                println!(
                    "\n{} open comment(s) in .workflow/comments.json",
                    open_comment_count(root)
                );
            }
        }
        CommentsAction::Add {
            file,
            quote,
            body,
            author,
        } => {
            let c = add_comment(root, &file, &quote, &body, author.as_deref())?;
            let cfg = ProjectConfig::load(root)?;
            let _ = write_static_board(root, &cfg);
            println!(
                "{} Added comment {} on {} (stored locally in .workflow/comments.json)",
                "✓".green(),
                c.id.bold(),
                c.file
            );
        }
        CommentsAction::Reply {
            id,
            body,
            author,
            resolve,
        } => {
            let c = reply_to_comment(
                root,
                &id,
                &body,
                author.as_deref(),
                if resolve { Some(true) } else { None },
            )?;
            let cfg = ProjectConfig::load(root)?;
            let _ = write_static_board(root, &cfg);
            println!(
                "{} Replied to {} ({} reply, status {})",
                "✓".green(),
                c.id.bold(),
                c.replies.len(),
                c.status
            );
        }
        CommentsAction::Resolve { id, status } => {
            let c = set_comment_status(root, &id, &status)?;
            let cfg = ProjectConfig::load(root)?;
            let _ = write_static_board(root, &cfg);
            println!(
                "{} Comment {} is now {}",
                "✓".green(),
                c.id.bold(),
                c.status
            );
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn cmd_feedback(
    root: &Path,
    kind: &str,
    title: &str,
    body: Option<String>,
    body_file: Option<PathBuf>,
    print_url: bool,
    open: bool,
    submit: bool,
    json: bool,
) -> Result<()> {
    let kind = FeedbackKind::parse(kind)?;
    let body = match (body, body_file) {
        (Some(body), None) => body,
        (None, Some(path)) if path == Path::new("-") => {
            let mut buffer = String::new();
            std::io::stdin().read_to_string(&mut buffer)?;
            buffer
        }
        (None, Some(path)) => fs::read_to_string(&path).map_err(|err| {
            anyhow::anyhow!("Unable to read --body-file {}: {err}", path.display())
        })?,
        (Some(_), Some(_)) => anyhow::bail!("Pass either --body or --body-file, not both."),
        (None, None) => anyhow::bail!(
            "Provide the feedback body with --body \"...\" or --body-file <path> (`-` for stdin)."
        ),
    };
    let _ = root;
    let draft = FeedbackDraft::build(kind, title, &body)?;

    if print_url {
        println!("{}", draft.form_url);
        return Ok(());
    }

    if submit {
        let url = submit_with_gh(&draft)?;
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "submitted": true,
                    "url": url,
                    "title": draft.title,
                    "repo": draft.repo,
                    "label": draft.label
                }))?
            );
        } else {
            println!(
                "{} Submitted {} ({})",
                "✓".green().bold(),
                draft.title.bold(),
                url
            );
        }
        return Ok(());
    }

    if open {
        let launch = open_in_browser(&draft.form_url)?;
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "opened": true,
                    "url": draft.form_url,
                    "browser": launch.program,
                    "browser_pid": launch.pid,
                    "draft": draft
                }))?
            );
        } else {
            println!(
                "{} Opened the prefilled GitHub form in {}",
                "✓".green().bold(),
                launch.program
            );
            println!("  {}", draft.form_url);
            if draft.form_url_truncated {
                println!("  Note: draft is long, so the form URL prefills the title only; use --submit with `gh` to send the full body.");
            }
            println!("  Review the prefilled issue in the browser and click Submit when ready.");
        }
        return Ok(());
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&draft)?);
        return Ok(());
    }

    println!(
        "{} Feedback draft for {} ({})",
        "●".cyan().bold(),
        draft.repo.bold(),
        draft.label
    );
    println!("  Title : {}", draft.title);
    println!("  Body  :\n");
    for line in draft.body.lines() {
        println!("    {line}");
    }
    println!("\n  Prefilled form: {}", draft.form_url);
    if draft.form_url_truncated {
        println!(
            "  Note  : draft is long, so the form URL prefills the title only; use --submit with `gh` to send the full body."
        );
    }
    println!(
        "  Security vulnerabilities: do NOT open a public issue; report privately at {}",
        draft.security_advisory_url
    );
    println!(
        "  Next  : sanitize and show this exact draft to the user, get explicit approval, then rerun with --submit (gh auth) or --open."
    );
    Ok(())
}

fn cmd_update(_root: &Path, check_only: bool, force: bool, json: bool) -> Result<()> {
    let current = env!("CARGO_PKG_VERSION");
    let info = check_for_update_force(current).ok_or_else(|| {
        anyhow::anyhow!(
            "Unable to determine the latest ForgeFlow release. Check your network connection \
             or retry later."
        )
    })?;

    if check_only {
        if json {
            let value = json!({
                "current_version": info.current_version,
                "latest_version": info.latest_version,
                "update_available": info.update_available,
                "release_url": info.release_url,
                "notice": info.update_available.then(|| update_notice(&info)),
            });
            println!("{}", serde_json::to_string_pretty(&value)?);
        } else if info.update_available {
            println!(
                "{} ForgeFlow v{} is available (you are on v{}).",
                "↑".cyan().bold(),
                info.latest_version,
                info.current_version
            );
            println!("  Release notes: {}", info.release_url);
            println!(
                "  Ask the user whether to update, then run `forgeflow update` if they agree."
            );
        } else {
            println!(
                "{} ForgeFlow v{} is up to date (latest: v{}).",
                "✓".green().bold(),
                info.current_version,
                info.latest_version
            );
        }
        return Ok(());
    }

    if !should_install_update(&info, force) {
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "updated": false,
                    "current_version": info.current_version,
                    "latest_version": info.latest_version,
                    "message": format!("ForgeFlow v{} is already the latest version.", info.current_version),
                }))?
            );
        } else {
            println!(
                "{} ForgeFlow v{} is already the latest version.",
                "✓".green().bold(),
                info.current_version
            );
        }
        return Ok(());
    }

    let onnx = cfg!(feature = "onnx");
    let asset = cli_asset_name(onnx).ok_or_else(|| {
        let detail = if onnx
            && env::consts::OS == "macos"
            && env::consts::ARCH == "x86_64"
        {
            "upstream ort-sys 2.0.0-rc.13 publishes no Intel macOS ONNX Runtime; use the default CLI or build from source with `cargo install --path crates/cli --features onnx`"
        } else {
            "download a release asset manually from the release page or reinstall from source"
        };
        anyhow::anyhow!(
            "No prebuilt {} update asset for {} {} ({}). Release: {}",
            if onnx { "ONNX-enabled" } else { "default CLI" },
            env::consts::OS,
            env::consts::ARCH,
            detail,
            info.release_url
        )
    })?;
    let version = info.latest_version.clone();
    let companion = if onnx { onnx_companion_runtime() } else { None };
    if !json {
        println!("Downloading ForgeFlow v{version} ({asset}) from GitHub Releases...");
    } else {
        eprintln!("Downloading ForgeFlow v{version} ({asset}) from GitHub Releases...");
    }
    let installed = download_and_replace_release(&version, &asset, companion.as_ref())?;
    if json {
        let mut payload = json!({
            "updated": true,
            "previous_version": info.current_version,
            "version": version,
            "asset": asset,
            "path": installed.binary.display().to_string(),
            "release_url": info.release_url,
        });
        if let Some(runtime_dll) = &installed.runtime_dll {
            payload["runtime_dll"] = json!(runtime_dll.display().to_string());
        }
        println!("{}", serde_json::to_string_pretty(&payload)?);
    } else {
        println!(
            "{} Updated forgeflow v{} → v{} at {}",
            "✓".green().bold(),
            info.current_version,
            version,
            installed.binary.display()
        );
        if let Some(runtime_dll) = &installed.runtime_dll {
            println!(
                "  Installed the DirectML runtime next to it at {}",
                runtime_dll.display()
            );
        }
        println!("  Run `forgeflow upgrade` in your project to refresh embedded skills, hooks, and board.html.");
    }
    Ok(())
}

/// Install a newer release, or reinstall the same version with `--force`.
/// Never downgrade to an older cached version when the feed is unreachable.
fn should_install_update(info: &UpdateInfo, force: bool) -> bool {
    info.update_available || (force && info.latest_version == info.current_version)
}

fn curl_download(url: &str, dest: &Path) -> Result<()> {
    let output = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--connect-timeout",
            "10",
            "--max-time",
            "300",
            "--output",
        ])
        .arg(dest)
        .arg(url)
        .output()
        .map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => anyhow::anyhow!(
                "`curl` was not found on PATH. Install curl or download the release asset manually from {url}."
            ),
            _ => anyhow::anyhow!("Failed to run curl: {err}"),
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let _ = fs::remove_file(dest);
        anyhow::bail!("Download failed for {url}: {}", stderr.trim());
    }
    Ok(())
}

fn curl_text(url: &str) -> Result<String> {
    let output = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--connect-timeout",
            "10",
            "--max-time",
            "60",
            url,
        ])
        .output()
        .map_err(|err| anyhow::anyhow!("Failed to run curl: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Download failed for {url}: {}", stderr.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn parse_checksum_entry(sums: &str, asset: &str) -> Option<String> {
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        let name = name.trim_start_matches('*');
        if name == asset && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file =
        fs::File::open(path).with_context(|| format!("Unable to open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn verify_release_asset(path: &Path, sums: &str, asset: &str, version: &str) -> Result<()> {
    let expected = parse_checksum_entry(sums, asset).ok_or_else(|| {
        anyhow::anyhow!("Release v{version} has no SHA256SUMS entry for {asset}; aborting update.")
    })?;
    let actual = sha256_file(path)?;
    if actual != expected {
        anyhow::bail!(
            "Checksum mismatch for {asset}: expected {expected}, got {actual}. The update was not installed."
        );
    }
    Ok(())
}

struct InstalledRelease {
    binary: PathBuf,
    runtime_dll: Option<PathBuf>,
}

/// Download and verify the release binary (plus the companion DirectML
/// runtime DLL on Windows ONNX builds), then install them beside the running
/// executable. `companion` is `(download asset name, installed file name)`.
fn download_and_replace_release(
    version: &str,
    asset: &str,
    companion: Option<&(String, &'static str)>,
) -> Result<InstalledRelease> {
    let exe = env::current_exe().context("Unable to resolve the running forgeflow binary path")?;
    let dir = exe
        .parent()
        .context("Running forgeflow binary has no parent directory")?;
    let file_name = exe
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("forgeflow");
    let tmp = dir.join(format!(".{file_name}.{}.download", std::process::id()));

    // Fail early with an actionable message if the install directory is read-only.
    // `create_new` refuses to reuse a pre-existing path or follow a planted symlink.
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|err| {
            anyhow::anyhow!(
                "Cannot create update file next to the installed binary ({}): {err}. \
                 Re-run with enough permissions or reinstall with scripts/install.sh / install.ps1.",
                exe.display()
            )
        })?;

    let mut dll_tmp: Option<PathBuf> = None;
    let mut dll_dest: Option<PathBuf> = None;
    let result = (|| -> Result<()> {
        let asset_url = release_asset_url(version, asset);
        curl_download(&asset_url, &tmp)?;

        let sums_url = release_checksums_url(version);
        let sums = curl_text(&sums_url).with_context(|| {
            format!("Unable to fetch {sums_url}; refusing to install an unverified binary")
        })?;
        verify_release_asset(&tmp, &sums, asset, version)?;

        if let Some((dll_asset, dll_file)) = companion {
            let dest = dir.join(dll_file);
            let tmp_path = dir.join(format!(".{dll_file}.{}.download", std::process::id()));
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)
                .map_err(|err| {
                    anyhow::anyhow!(
                        "Cannot create the DirectML runtime download next to {}: {err}",
                        exe.display()
                    )
                })?;
            dll_tmp = Some(tmp_path.clone());
            curl_download(&release_asset_url(version, dll_asset), &tmp_path)?;
            verify_release_asset(&tmp_path, &sums, dll_asset, version)?;
            dll_dest = Some(dest);
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))?;
        }

        #[cfg(not(windows))]
        fs::rename(&tmp, &exe).with_context(|| format!("Unable to replace {}", exe.display()))?;

        #[cfg(windows)]
        {
            let backup = dir.join(format!("{file_name}.old.exe"));
            let _ = fs::remove_file(&backup);
            fs::rename(&exe, &backup).with_context(|| {
                format!(
                    "Unable to move the running binary aside ({}); close other forgeflow processes and retry",
                    exe.display()
                )
            })?;

            // Install the DirectML DLL before the new binary. A loaded DLL can
            // be renamed aside (Windows shares mapped DLLs for delete/rename)
            // but not overwritten in place, so move any existing copy first.
            let mut dll_backup: Option<PathBuf> = None;
            let mut dll_placed = false;
            let companion_result = (|| -> Result<()> {
                if let (Some(src), Some(dest)) = (&dll_tmp, &dll_dest) {
                    if dest.exists() {
                        let bak = dir.join("DirectML.dll.old");
                        let _ = fs::remove_file(&bak);
                        fs::rename(dest, &bak).with_context(|| {
                            format!(
                                "Unable to move existing {} aside; close other programs using it and retry",
                                dest.display()
                            )
                        })?;
                        dll_backup = Some(bak);
                    }
                    fs::rename(src, dest)
                        .with_context(|| format!("Unable to install {}", dest.display()))?;
                    dll_placed = true;
                }
                Ok(())
            })();
            if let Err(err) = companion_result {
                let _ = fs::rename(&backup, &exe);
                if let (Some(bak), Some(dest)) = (&dll_backup, &dll_dest) {
                    let _ = fs::rename(bak, dest);
                }
                return Err(err);
            }

            if let Err(err) = fs::rename(&tmp, &exe) {
                let _ = fs::rename(&backup, &exe);
                if let Some(dest) = &dll_dest {
                    if dll_placed {
                        let _ = fs::remove_file(dest);
                    }
                    if let Some(bak) = &dll_backup {
                        let _ = fs::rename(bak, dest);
                    }
                }
                return Err(err).with_context(|| format!("Unable to replace {}", exe.display()));
            }
            let _ = fs::remove_file(&backup);
            if let Some(bak) = &dll_backup {
                // Still mapped by this process; Windows removes it after exit or the next update.
                let _ = fs::remove_file(bak);
            }
        }
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&tmp);
        if let Some(path) = &dll_tmp {
            let _ = fs::remove_file(path);
        }
    }
    result.map(|()| InstalledRelease {
        binary: exe,
        runtime_dll: dll_dest,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, ProjectConfig, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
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
        let html = write_static_board(root, &cfg).unwrap();
        (dir, cfg, html)
    }

    #[allow(clippy::too_many_arguments)]
    fn call(
        root: &Path,
        cfg: &ProjectConfig,
        html: &Path,
        method: &str,
        path: &str,
        query: &str,
        body: &str,
        content_type: &str,
    ) -> (u16, String, &'static str) {
        board_response(root, cfg, html, method, path, query, body, content_type)
    }

    fn json_body(body: &str) -> serde_json::Value {
        serde_json::from_str(body).unwrap()
    }

    #[test]
    fn decodes_percent_encoded_query_params() {
        assert_eq!(percent_decode("docs%2FARCH.md"), "docs/ARCH.md");
        assert_eq!(percent_decode("hello+world"), "hello world");
        assert_eq!(percent_decode("%E2%9C%93"), "✓");
        assert_eq!(percent_decode("%ZZ%2"), "%ZZ%2");
        assert_eq!(percent_decode("no-encoding"), "no-encoding");

        let q = "tab=context&file=docs%2FARCH.md&item=F-001&file=AGENTS.md";
        assert_eq!(query_param(q, "tab").as_deref(), Some("context"));
        assert_eq!(query_param(q, "file").as_deref(), Some("docs/ARCH.md"));
        assert_eq!(query_param(q, "item").as_deref(), Some("F-001"));
        assert_eq!(query_param("flag", "flag").as_deref(), Some(""));
        assert_eq!(query_param(q, "missing"), None);
        assert_eq!(query_param(q, "fil"), None);
    }

    #[test]
    fn validates_and_implies_board_deep_link_targets() {
        let (dir, _cfg, _html) = fixture();
        let root = dir.path();

        let link = resolve_board_deep_link(root, Some(" AGENTS.md ".into()), None, None).unwrap();
        assert_eq!(link.tab.as_deref(), Some("context"));
        assert_eq!(link.file.as_deref(), Some("AGENTS.md"));
        assert!(link.item.is_none());

        let link = resolve_board_deep_link(root, None, Some(" F-001 ".into()), None).unwrap();
        assert_eq!(link.tab.as_deref(), Some("board"));
        assert_eq!(link.item.as_deref(), Some("F-001"));
        assert!(link.file.is_none());

        let link = resolve_board_deep_link(
            root,
            Some("docs/ARCH.md".into()),
            None,
            Some("History".into()),
        )
        .unwrap();
        assert_eq!(link.tab.as_deref(), Some("history"));
        assert_eq!(link.file.as_deref(), Some("docs/ARCH.md"));

        let link =
            resolve_board_deep_link(root, Some("  ".into()), Some("".into()), Some("   ".into()))
                .unwrap();
        assert!(link.tab.is_none());
        assert!(link.file.is_none());
        assert!(link.item.is_none());

        let err = resolve_board_deep_link(root, None, None, Some("bogus".into()))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Unknown board tab: bogus"));
        let err = resolve_board_deep_link(root, Some("../x.md".into()), None, None)
            .unwrap_err()
            .to_string();
        assert!(err.contains("may not contain '..'"));
        let err = resolve_board_deep_link(root, None, Some("F-999".into()), None)
            .unwrap_err()
            .to_string();
        assert!(err.contains("Unknown tracker item: F-999"));

        assert_eq!(
            board_deep_url(4321, Some("context"), Some("docs/ARCH.md"), None),
            "http://127.0.0.1:4321/?tab=context&file=docs%2FARCH.md"
        );
        assert_eq!(
            board_deep_url(4321, None, None, Some("F-001")),
            "http://127.0.0.1:4321/?item=F-001"
        );
    }

    #[test]
    fn board_response_serves_state_context_and_static_assets() {
        let (dir, cfg, html) = fixture();
        let root = dir.path();

        let (status, body, ct) = call(root, &cfg, &html, "GET", "/api/state", "", "", "");
        assert_eq!(status, 200);
        assert_eq!(ct, "application/json; charset=utf-8");
        let state = json_body(&body);
        assert_eq!(state["project"], "demo");
        assert_eq!(state["open_comments"], 0);
        assert_eq!(state["comments"].as_array().unwrap().len(), 0);
        let arch = state["context_files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == "docs/ARCH.md")
            .unwrap();
        assert!(arch["content"].as_str().unwrap().contains("Event sourcing"));
        assert!(state["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["id"] == "F-001"));

        let (status, body, _) = call(root, &cfg, &html, "HEAD", "/api/state", "", "", "");
        assert_eq!(status, 200);
        assert_eq!(json_body(&body)["project"], "demo");

        let (status, body, ct) = call(
            root,
            &cfg,
            &html,
            "GET",
            "/api/context",
            "path=docs%2FARCH.md",
            "",
            "",
        );
        assert_eq!(status, 200);
        assert_eq!(ct, "application/json; charset=utf-8");
        let file = json_body(&body);
        assert_eq!(file["path"], "docs/ARCH.md");
        assert_eq!(file["kind"], "doc");
        assert!(file["content"].as_str().unwrap().contains("# Architecture"));

        let (status, body, _) = call(root, &cfg, &html, "GET", "/api/context", "", "", "");
        assert_eq!(status, 400);
        assert!(body.contains("Missing ?path= query parameter"));

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "GET",
            "/api/context",
            "path=..%2FCargo.toml",
            "",
            "",
        );
        assert_eq!(status, 400);
        assert!(json_body(&body)["error"]
            .as_str()
            .unwrap()
            .contains("may not contain '..'"));

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "GET",
            "/api/context",
            "path=docs%2FNOPE.md",
            "",
            "",
        );
        assert_eq!(status, 400);
        assert!(json_body(&body)["error"]
            .as_str()
            .unwrap()
            .contains("Unknown context file"));

        let (status, body, ct) = call(root, &cfg, &html, "GET", "/board-data.js", "", "", "");
        assert_eq!(status, 200);
        assert!(ct.starts_with("application/javascript"));
        assert!(body.starts_with("window.__FORGEFLOW_DATA__ = {"));
        assert!(body.contains("docs/ARCH.md"));

        let (status, body, ct) = call(root, &cfg, &html, "GET", "/", "", "", "");
        assert_eq!(status, 200);
        assert!(ct.starts_with("text/html"));
        assert!(!body.is_empty());

        let (status, body, ct) = call(root, &cfg, &html, "GET", "/api/nope", "", "", "");
        assert_eq!(status, 404);
        assert_eq!(ct, "application/json; charset=utf-8");
        assert_eq!(json_body(&body)["error"], "Unknown API route: /api/nope");

        let (status, body, _) = call(root, &cfg, &html, "DELETE", "/api/state", "", "", "");
        assert_eq!(status, 405);
        assert!(body.contains("Method not allowed: DELETE"));
    }

    #[test]
    fn board_response_handles_comment_mutations_and_filters() {
        let (dir, cfg, html) = fixture();
        let root = dir.path();

        let (status, body, _) = call(root, &cfg, &html, "GET", "/api/comments", "", "", "");
        assert_eq!(status, 200);
        assert_eq!(json_body(&body).as_array().unwrap().len(), 0);

        let (status, body, ct) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            r#"{"action":"add"}"#,
            "text/plain",
        );
        assert_eq!(status, 415);
        assert_eq!(ct, "application/json; charset=utf-8");
        assert!(json_body(&body)["error"]
            .as_str()
            .unwrap()
            .contains("Content-Type must be application/json"));

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            "{not json",
            "application/json",
        );
        assert_eq!(status, 400);
        assert!(json_body(&body)["error"]
            .as_str()
            .unwrap()
            .contains("Invalid JSON"));

        let huge = format!(
            r#"{{"action":"add","file":"docs/ARCH.md","quote":"x","body":"{}"}}"#,
            "a".repeat(170 * 1024)
        );
        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            &huge,
            "application/json",
        );
        assert_eq!(status, 400);
        assert!(json_body(&body)["error"]
            .as_str()
            .unwrap()
            .contains("too large"));

        let add_one = json!({
            "action": "add",
            "file": "docs/ARCH.md",
            "quote": "Event sourcing for billing mutations.",
            "body": "Does this cover refunds?",
            "author": "maya"
        })
        .to_string();
        let (status, body, ct) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            &add_one,
            "Application/JSON; charset=utf-8",
        );
        assert_eq!(status, 200);
        assert_eq!(ct, "application/json; charset=utf-8");
        let reply = json_body(&body);
        assert_eq!(reply["comment"]["id"], "c-001");
        assert_eq!(reply["comment"]["file"], "docs/ARCH.md");
        assert_eq!(reply["comment"]["author"], "maya");
        assert_eq!(reply["comment"]["status"], "open");
        assert_eq!(reply["state"]["open_comments"], 1);
        assert_eq!(reply["state"]["comments"].as_array().unwrap().len(), 1);
        assert!(root.join(".workflow/comments.json").exists());
        let board_data = fs::read_to_string(root.join(".workflow/board-data.js")).unwrap();
        assert!(board_data.contains("c-001"));
        assert!(board_data.contains("Does this cover refunds?"));

        let add_two = json!({
            "action": "add",
            "file": "AGENTS.md",
            "quote": "Be concise.",
            "body": "Second note without a name."
        })
        .to_string();
        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            &add_two,
            "application/json",
        );
        assert_eq!(status, 200);
        let reply = json_body(&body);
        assert_eq!(reply["comment"]["id"], "c-002");
        assert_eq!(reply["comment"]["author"], "user");
        assert_eq!(reply["state"]["open_comments"], 2);

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "GET",
            "/api/comments",
            "status=open&file=docs%2FARCH.md&limit=1",
            "",
            "",
        );
        assert_eq!(status, 200);
        let list = json_body(&body);
        let list = list.as_array().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["id"], "c-001");

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "GET",
            "/api/comments",
            "status=resolved",
            "",
            "",
        );
        assert_eq!(status, 200);
        assert_eq!(json_body(&body).as_array().unwrap().len(), 0);

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "GET",
            "/api/comments",
            "status=bogus",
            "",
            "",
        );
        assert_eq!(status, 400);
        assert!(json_body(&body)["error"]
            .as_str()
            .unwrap()
            .contains("Unknown comment status"));
        let (status, _, _) = call(
            root,
            &cfg,
            &html,
            "GET",
            "/api/comments",
            "file=..%2Fx",
            "",
            "",
        );
        assert_eq!(status, 400);

        let reply_body = json!({
            "action": "reply",
            "id": "c-001",
            "body": "Yes, refunds are included.",
            "resolve": true
        })
        .to_string();
        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            &reply_body,
            "application/json",
        );
        assert_eq!(status, 200);
        let reply = json_body(&body);
        assert_eq!(reply["comment"]["status"], "resolved");
        assert_eq!(reply["comment"]["replies"].as_array().unwrap().len(), 1);
        assert_eq!(reply["comment"]["replies"][0]["author"], "agent");
        assert_eq!(reply["state"]["open_comments"], 1);

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "GET",
            "/api/comments",
            "status=resolved",
            "",
            "",
        );
        assert_eq!(status, 200);
        let resolved = json_body(&body);
        assert_eq!(resolved.as_array().unwrap().len(), 1);
        assert_eq!(resolved[0]["id"], "c-001");

        let reopen = r#"{"action":"resolve","id":"c-001","status":"open"}"#;
        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            reopen,
            "application/json",
        );
        assert_eq!(status, 200);
        assert_eq!(json_body(&body)["comment"]["status"], "open");

        // `status` defaults to resolved when omitted.
        let resolve_default = r#"{"action":"resolve","id":"c-001"}"#;
        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            resolve_default,
            "application/json",
        );
        assert_eq!(status, 200);
        assert_eq!(json_body(&body)["comment"]["status"], "resolved");
        assert_eq!(json_body(&body)["state"]["open_comments"], 1);

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            r#"{"action":"resolve","id":"c-002","status":"resolved"}"#,
            "application/json",
        );
        assert_eq!(status, 200);
        let resolved_state = json_body(&body);
        assert_eq!(resolved_state["state"]["open_comments"], 0);
        let statuses: Vec<&str> = resolved_state["state"]["comments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["status"].as_str().unwrap())
            .collect();
        assert!(statuses.iter().all(|s| *s == "resolved"));

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            r#"{"action":"zap","id":"c-001"}"#,
            "application/json",
        );
        assert_eq!(status, 400);
        assert!(json_body(&body)["error"]
            .as_str()
            .unwrap()
            .contains("Unknown comment action: zap"));

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "POST",
            "/api/comments",
            "",
            r#"{"action":"resolve","id":"c-999"}"#,
            "application/json",
        );
        assert_eq!(status, 400);
        assert!(json_body(&body)["error"]
            .as_str()
            .unwrap()
            .contains("Unknown comment id: c-999"));
    }

    fn write_ready_onboarding_files(root: &Path) {
        fs::create_dir_all(root.join(".workflow/scope")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(
            root.join("AGENTS.md"),
            concat!(
                "# Demo Agent Context\n\n",
                "## What This Project Is\nDemo billing service for finance teams.\n\n",
                "## Commands\n- Dev: `pnpm dev`\n- Test: `pnpm test`\n\n",
                "## Who Owns What\n- Billing: `src/billing.rs`\n\n",
                "## Architecture\n- Rust API plus SQLite store; see `docs/ARCHITECTURE.md`.\n\n",
                "## Invariants\n- Ledger entries are append-only.\n\n",
                "## Known Gotchas\n- Run migrations before tests.\n\n",
                "## Reporting Format\nDone | Verified | Design | Spent | Test Yourself | Notes.\n\n",
                "<!-- forgeflow:start -->\n## ForgeFlow\nmanaged\n<!-- forgeflow:end -->\n"
            ),
        )
        .unwrap();
        fs::write(
            root.join(".workflow/design.md"),
            concat!(
                "# Design System\n\n",
                "## Visual Direction\nDark charcoal dashboard with amber accents (`web/theme.css`).\n\n",
                "## Tokens\n- Surface: `#191714`\n- Accent: `#ff9a3d`\n- Radius: `8px`\n\n",
                "## Components\n- Primary button: amber fill with dark ink.\n- Cards: 1px border and 12px radius.\n"
            ),
        )
        .unwrap();
        fs::write(
            root.join(".workflow/scope/scope.md"),
            concat!(
                "# Product Scope — Demo\n\n",
                "## Goal and Current State\nInternal billing dashboard for finance operators.\n\n",
                "## Shipped Capabilities\n- Invoice list with filters.\n- CSV export for reconciliation.\n\n",
                "## Constraints and Non-Goals\n- No consumer checkout flows.\n"
            ),
        )
        .unwrap();
        fs::write(
            root.join("docs/ARCHITECTURE.md"),
            concat!(
                "# Architecture\n\n",
                "## System Overview\nRust HTTP API with SQLite persistence.\n\n",
                "## Components\n- `src/api.rs`: HTTP routes.\n- `src/billing.rs`: ledger service.\n\n",
                "## Data Model\n- `invoices` keyed by `id`.\n- `ledger_entries` append-only.\n\n",
                "## Flows\nRequest -> auth -> billing service -> store -> response.\n\n",
                "## Testing\n- Unit and integration tests under `tests/`.\n"
            ),
        )
        .unwrap();
        fs::write(
            root.join("README.md"),
            concat!(
                "# Demo\n\n",
                "Internal billing dashboard for finance operators to review invoices and export reports.\n\n",
                "## Quickstart\nRun `pnpm install`, then `pnpm dev`; the API listens on port 3000.\n\n",
                "## Structure\n- `src/` application code\n- `docs/` architecture notes\n"
            ),
        )
        .unwrap();
    }

    #[test]
    fn onboard_reports_readiness_and_check_gates_completion() {
        std::env::set_var("FORGEFLOW_DISABLE_UPDATE_CHECK", "1");
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let cfg = ProjectConfig::new("demo", true);
        cfg.save(root).unwrap();
        init_workflow_dirs(root).unwrap();
        inject_agents_md(root, cfg.agents_md_budget, false).unwrap();

        let err = cmd_onboard(root, false, true).unwrap_err().to_string();
        assert!(err.contains("onboarding incomplete"), "{err}");
        assert!(err.contains("context files ready"), "{err}");

        cmd_onboard(root, true, false).unwrap();
        cmd_onboard(root, false, false).unwrap();
        cmd_status(root, true).unwrap();
        cmd_status(root, false).unwrap();
        cmd_doctor(root).unwrap();

        write_ready_onboarding_files(root);
        cmd_onboard(root, false, true).unwrap();
        cmd_status(root, true).unwrap();
        cmd_doctor(root).unwrap();
    }

    #[test]
    fn checksum_parser_matches_exact_asset_names() {
        let sums = concat!(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  forgeflow-x86_64-unknown-linux-gnu\n",
            "short  forgeflow-onnx-x86_64-unknown-linux-gnu\n",
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb *forgeflow-onnx-x86_64-unknown-linux-gnu\n",
            "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc  forgeflow-desktop-x86_64-unknown-linux-gnu\n",
            "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd  forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll\n",
        );
        assert_eq!(
            parse_checksum_entry(sums, "forgeflow-onnx-x86_64-unknown-linux-gnu").as_deref(),
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        );
        assert_eq!(
            parse_checksum_entry(sums, "forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll")
                .as_deref(),
            Some("dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd")
        );
        assert_eq!(
            parse_checksum_entry("short x\n", "forgeflow-x86_64-unknown-linux-gnu"),
            None
        );
        assert_eq!(parse_checksum_entry(sums, "forgeflow-x86_64"), None);
        assert_eq!(parse_checksum_entry(sums, "missing"), None);
        assert_eq!(parse_checksum_entry("not-a-hash  asset", "asset"), None);
    }

    #[test]
    fn update_decision_never_downgrades_to_a_stale_cached_version() {
        let base = UpdateInfo {
            current_version: "0.1.2".into(),
            latest_version: "0.1.3".into(),
            update_available: true,
            release_url: "https://example.test".into(),
        };
        assert!(should_install_update(&base, false));
        assert!(should_install_update(&base, true));

        let same = UpdateInfo {
            latest_version: "0.1.2".into(),
            update_available: false,
            ..base.clone()
        };
        assert!(!should_install_update(&same, false));
        assert!(should_install_update(&same, true));

        let older = UpdateInfo {
            latest_version: "0.1.1".into(),
            update_available: false,
            ..base
        };
        assert!(!should_install_update(&older, false));
        assert!(!should_install_update(&older, true));
    }

    #[test]
    fn sha256_file_hashes_downloaded_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("asset");
        fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha256_file(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn verify_release_asset_requires_matching_sha256_entry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("asset");
        fs::write(&path, b"abc").unwrap();
        let asset = "forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll";
        let good = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll\n";
        assert!(verify_release_asset(&path, good, asset, "0.1.2").is_ok());

        let wrong = "0000000000000000000000000000000000000000000000000000000000000000  forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll\n";
        let mismatch = verify_release_asset(&path, wrong, asset, "0.1.2")
            .unwrap_err()
            .to_string();
        assert!(mismatch.contains("Checksum mismatch"), "{mismatch}");

        let missing = verify_release_asset(&path, good, "missing-asset", "0.1.2")
            .unwrap_err()
            .to_string();
        assert!(missing.contains("no SHA256SUMS entry"), "{missing}");
    }

    #[test]
    fn board_response_serves_milestones_and_context_sections() {
        let (dir, mut cfg, html) = fixture();
        let root = dir.path();
        fs::create_dir_all(root.join("context")).unwrap();
        cfg.context_dir = Some("context".to_string());
        cfg.save(root).unwrap();
        fs::write(
            root.join("context/build-plan.md"),
            "# Build Plan\n\n## Current Objective\nHybrid engine.\n",
        )
        .unwrap();
        fs::write(
            root.join("context/progress-tracker.md"),
            "# Tracker\n\n## Phase 1\nShipped core.\n\n## Phase 2\nShipped UI.\n",
        )
        .unwrap();
        append_event(
            root,
            &TrackerEvent {
                id: "F-001".to_string(),
                title: "Core".to_string(),
                phase: "done".to_string(),
                status: "done".to_string(),
                agent: "antigravity".to_string(),
                spec_path: None,
                milestone: Some("Phase 1".to_string()),
                notes: None,
                updated_at: Utc::now(),
            },
        )
        .unwrap();

        let (status, body, _) = call(root, &cfg, &html, "GET", "/api/state", "", "", "");
        assert_eq!(status, 200);
        let state = json_body(&body);
        assert_eq!(state["build_plan_path"], "context/build-plan.md");
        assert_eq!(
            state["progress_tracker_path"],
            "context/progress-tracker.md"
        );
        assert_eq!(state["milestones"].as_array().unwrap().len(), 1);
        assert_eq!(state["milestones"][0]["name"], "Phase 1");
        assert_eq!(state["milestones"][0]["done"], 1);

        let (status, body, _) = call(
            root,
            &cfg,
            &html,
            "GET",
            "/api/context",
            "path=context%2Fprogress-tracker.md&heading=Phase%201",
            "",
            "",
        );
        assert_eq!(status, 200);
        let sec = json_body(&body);
        let content = sec["content"].as_str().unwrap();
        assert!(content.contains("Shipped core."));
        assert!(!content.contains("Shipped UI."));
    }
}
