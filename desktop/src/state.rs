//! State model for ForgeFlow Desktop: projects, tracker items, filters, context files,
//! highlight-to-agent comment backlog, deep links and file polling.

use chrono::{DateTime, Utc};
use forgeflow_core::agents_md::count_agents_md_lines;
use forgeflow_core::board::{build_milestones, MilestoneSummary};
use forgeflow_core::comments::{
    add_comment, comments_path, load_comments, reply_to_comment, set_comment_status, AgentComment,
};
use forgeflow_core::config::ProjectConfig;
use forgeflow_core::context::{
    discover_context_files, normalize_rel_path, read_context_file, ContextFile, ContextFileInfo,
};
use forgeflow_core::registry::{ProjectRegistry, RegisteredProject};
use forgeflow_core::tracker::{
    active_md_path, build_plan_path, load_projected_items, progress_tracker_path, tracker_log_path,
    TrackerEvent,
};
use rune::{TextEdit, Tx};
use std::fs;
use std::path::Path;
use std::time::SystemTime;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlanDialogTab {
    BuildPlan,
    ProgressTracker,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Board,
    Roadmap,
    History,
    Context,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommentFilter {
    All,
    Open,
    Resolved,
}

impl CommentFilter {
    pub fn label(self) -> &'static str {
        match self {
            CommentFilter::All => "All",
            CommentFilter::Open => "Open",
            CommentFilter::Resolved => "Resolved",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            CommentFilter::All => "all",
            CommentFilter::Open => "open",
            CommentFilter::Resolved => "resolved",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub error: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LaunchArgs {
    pub tab: Option<String>,
    pub file: Option<String>,
    pub item: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StatusFilter {
    Any,
    Open,
    InProgress,
    Blocked,
    Accepted,
    Done,
}

impl StatusFilter {
    pub fn label(self) -> &'static str {
        match self {
            StatusFilter::Any => "Any status",
            StatusFilter::Open => "Open",
            StatusFilter::InProgress => "In progress",
            StatusFilter::Blocked => "Blocked",
            StatusFilter::Accepted => "Accepted",
            StatusFilter::Done => "Done",
        }
    }

    pub fn value(self) -> Option<&'static str> {
        match self {
            StatusFilter::Any => None,
            StatusFilter::Open => Some("open"),
            StatusFilter::InProgress => Some("in_progress"),
            StatusFilter::Blocked => Some("blocked"),
            StatusFilter::Accepted => Some("accepted"),
            StatusFilter::Done => Some("done"),
        }
    }

    pub fn next(self) -> Self {
        match self {
            StatusFilter::Any => StatusFilter::Open,
            StatusFilter::Open => StatusFilter::InProgress,
            StatusFilter::InProgress => StatusFilter::Blocked,
            StatusFilter::Blocked => StatusFilter::Accepted,
            StatusFilter::Accepted => StatusFilter::Done,
            StatusFilter::Done => StatusFilter::Any,
        }
    }
}

pub struct AppState {
    pub projects: Vec<RegisteredProject>,
    pub selected_idx: usize,
    pub tab: Tab,
    pub items: Vec<TrackerEvent>,
    pub active_md: String,
    pub active_md_lines: usize,
    pub active_md_bytes: usize,
    pub build_plan_path: Option<String>,
    pub build_plan_md: Option<String>,
    pub progress_tracker_path: Option<String>,
    pub milestones: Vec<MilestoneSummary>,
    pub agents_md_lines: usize,
    pub agents_md_budget: usize,
    pub agents_md_exists: bool,
    pub tracker_exists: bool,
    pub indexer_mode: String,
    pub search: TextEdit,
    pub phase_filter: Option<&'static str>,
    pub status_filter: StatusFilter,
    pub selected_task: Option<String>,
    pub plan_dialog: Option<PlanDialogTab>,
    pub refreshed_at: DateTime<Utc>,
    pub tracker_mtime: Option<SystemTime>,
    pub poll_last: f64,
    // Context browser
    pub context_files: Vec<ContextFileInfo>,
    pub context_file: Option<String>,
    pub context_content: Option<ContextFile>,
    pub file_search: TextEdit,
    pub context_mtime: Option<SystemTime>,
    // Highlight-to-agent comment composer
    pub quote: String,
    pub comment_body: TextEdit,
    pub comment_author: TextEdit,
    // Agent inbox
    pub comments: Vec<AgentComment>,
    pub comments_mtime: Option<SystemTime>,
    pub comment_filter: CommentFilter,
    pub reply_target: Option<String>,
    pub reply_body: TextEdit,
    pub reply_author: TextEdit,
    pub notice: Option<Notice>,
}

impl AppState {
    fn empty() -> Self {
        Self {
            projects: Vec::new(),
            selected_idx: 0,
            tab: Tab::Board,
            items: Vec::new(),
            active_md: String::new(),
            active_md_lines: 0,
            active_md_bytes: 0,
            build_plan_path: None,
            build_plan_md: None,
            progress_tracker_path: None,
            milestones: Vec::new(),
            agents_md_lines: 0,
            agents_md_budget: 170,
            agents_md_exists: false,
            tracker_exists: false,
            indexer_mode: "disabled".to_string(),
            search: TextEdit::new(""),
            phase_filter: None,
            status_filter: StatusFilter::Any,
            selected_task: None,
            plan_dialog: None,
            refreshed_at: Utc::now(),
            tracker_mtime: None,
            poll_last: 0.0,
            context_files: Vec::new(),
            context_file: None,
            context_content: None,
            file_search: TextEdit::new(""),
            context_mtime: None,
            quote: String::new(),
            comment_body: TextEdit::new(""),
            comment_author: TextEdit::new(""),
            comments: Vec::new(),
            comments_mtime: None,
            comment_filter: CommentFilter::All,
            reply_target: None,
            reply_body: TextEdit::new(""),
            reply_author: TextEdit::new(""),
            notice: None,
        }
    }

    pub fn new() -> Self {
        let mut s = Self::empty();
        s.refresh_all();
        s
    }

    #[cfg(test)]
    fn with_projects(projects: Vec<RegisteredProject>) -> Self {
        let mut s = Self::empty();
        s.projects = projects;
        s.refresh_selected();
        s
    }

    pub fn selected_project(&self) -> Option<&RegisteredProject> {
        self.projects.get(self.selected_idx)
    }

    fn selected_root(&self) -> Option<std::path::PathBuf> {
        self.selected_project().map(|p| p.path.clone())
    }

    pub fn select_project(&mut self, idx: usize) {
        if idx >= self.projects.len() || idx == self.selected_idx {
            return;
        }
        self.selected_idx = idx;
        self.selected_task = None;
        self.reset_context_state();
        self.refresh_selected();
    }

    /// Clear drafts, selection and inbox state when switching projects.
    pub fn reset_context_state(&mut self) {
        self.context_files.clear();
        self.context_file = None;
        self.context_content = None;
        self.context_mtime = None;
        self.file_search = TextEdit::new("");
        self.quote.clear();
        self.comment_body = TextEdit::new("");
        self.comment_author = TextEdit::new("");
        self.comments.clear();
        self.comments_mtime = None;
        self.comment_filter = CommentFilter::All;
        self.reply_target = None;
        self.reply_body = TextEdit::new("");
        self.reply_author = TextEdit::new("");
        self.notice = None;
    }

    /// Re-read `~/.config/forgeflow/projects.json` and every project's `.workflow` files.
    pub fn refresh_all(&mut self) {
        let previous_path = self.projects.get(self.selected_idx).map(|p| p.path.clone());
        self.projects = ProjectRegistry::load()
            .map(|r| r.projects)
            .unwrap_or_default();
        if let Some(ref path) = previous_path {
            if let Some(idx) = self.projects.iter().position(|p| &p.path == path) {
                self.selected_idx = idx;
            }
        }
        if self.selected_idx >= self.projects.len() {
            self.selected_idx = 0;
        }
        let new_path = self.projects.get(self.selected_idx).map(|p| p.path.clone());
        if previous_path != new_path {
            self.selected_task = None;
            self.reset_context_state();
        }
        if new_path.is_none() {
            self.items.clear();
        }
        self.refreshed_at = Utc::now();
        self.refresh_selected();
    }

    /// Re-read the selected project's tracker, ACTIVE.md, config, AGENTS.md budget,
    /// context files and comment inbox.
    pub fn refresh_selected(&mut self) {
        let Some(proj) = self.projects.get(self.selected_idx).cloned() else {
            self.items.clear();
            self.active_md.clear();
            self.active_md_lines = 0;
            self.active_md_bytes = 0;
            self.build_plan_path = None;
            self.build_plan_md = None;
            self.progress_tracker_path = None;
            self.milestones.clear();
            self.agents_md_lines = 0;
            self.agents_md_exists = false;
            self.tracker_exists = false;
            self.tracker_mtime = None;
            self.selected_task = None;
            self.reset_context_state();
            return;
        };

        self.items = load_projected_items(&proj.path).unwrap_or_default();
        self.milestones = build_milestones(&self.items);
        self.active_md = fs::read_to_string(active_md_path(&proj.path)).unwrap_or_default();
        self.active_md_lines = self.active_md.lines().count();
        self.active_md_bytes = self.active_md.len();
        self.agents_md_lines = count_agents_md_lines(&proj.path);
        self.agents_md_exists = proj.path.join("AGENTS.md").exists();
        let log_path = tracker_log_path(&proj.path);
        self.tracker_exists = log_path.exists();
        self.tracker_mtime = mtime_of(&log_path);

        let loaded_cfg = ProjectConfig::load(&proj.path).ok();
        let cfg_for_paths = loaded_cfg
            .clone()
            .unwrap_or_else(|| ProjectConfig::new(proj.name.clone(), true));
        let bp_file = build_plan_path(&proj.path, &cfg_for_paths);
        if bp_file.is_file() {
            let rel = bp_file
                .strip_prefix(&proj.path)
                .unwrap_or(&bp_file)
                .to_string_lossy()
                .replace('\\', "/");
            self.build_plan_path = Some(rel);
            self.build_plan_md = fs::read_to_string(&bp_file).ok();
        } else {
            self.build_plan_path = None;
            self.build_plan_md = None;
        }
        let pt_file = progress_tracker_path(&proj.path, &cfg_for_paths);
        self.progress_tracker_path = if pt_file.is_file() {
            Some(
                pt_file
                    .strip_prefix(&proj.path)
                    .unwrap_or(&pt_file)
                    .to_string_lossy()
                    .replace('\\', "/"),
            )
        } else {
            None
        };

        if let Some(cfg) = loaded_cfg {
            self.agents_md_budget = cfg.agents_md_budget.max(1);
            self.indexer_mode = cfg.indexer_mode.as_str().to_string();
        } else {
            self.agents_md_budget = proj.agents_md_budget.max(1);
            self.indexer_mode = proj.indexer_mode.clone();
        }

        if let Some(id) = &self.selected_task {
            if !self.items.iter().any(|item| &item.id == id) {
                self.selected_task = None;
            }
        }
        self.reload_context();
        self.reload_comments();
        self.refreshed_at = Utc::now();
    }

    /// Discover context files and keep the current selection when it still exists.
    pub fn reload_context(&mut self) {
        let Some(root) = self.selected_root() else {
            self.context_files.clear();
            self.context_file = None;
            self.context_content = None;
            self.context_mtime = None;
            return;
        };
        self.context_files = discover_context_files(&root).unwrap_or_default();
        let still_present = self
            .context_file
            .as_deref()
            .map(|path| self.context_files.iter().any(|f| f.path == path))
            .unwrap_or(false);
        if !still_present {
            let next = if self
                .context_files
                .iter()
                .any(|f| f.path == ".workflow/ACTIVE.md")
            {
                Some(".workflow/ACTIVE.md".to_string())
            } else {
                self.context_files.first().map(|f| f.path.clone())
            };
            if next != self.context_file {
                self.context_file = next;
                self.quote.clear();
                self.comment_body = TextEdit::new("");
            }
        }
        self.reload_selected_file();
    }

    /// Re-read the selected context file from disk.
    pub fn reload_selected_file(&mut self) {
        let Some(root) = self.selected_root() else {
            self.context_content = None;
            self.context_mtime = None;
            return;
        };
        let Some(rel) = self.context_file.clone() else {
            self.context_content = None;
            self.context_mtime = None;
            return;
        };
        match read_context_file(&root, &rel) {
            Ok(file) => {
                self.context_mtime = mtime_of(&root.join(&rel));
                self.context_content = Some(file);
            }
            Err(_) => {
                self.context_mtime = None;
                self.context_content = None;
            }
        }
    }

    /// Re-read `.workflow/comments.json` for the selected project.
    pub fn reload_comments(&mut self) {
        let Some(root) = self.selected_root() else {
            self.comments.clear();
            self.comments_mtime = None;
            return;
        };
        self.comments = load_comments(&root).unwrap_or_default();
        self.comments_mtime = mtime_of(&comments_path(&root));
        if let Some(id) = &self.reply_target {
            if !self.comments.iter().any(|c| &c.id == id) {
                self.reply_target = None;
                self.reply_body = TextEdit::new("");
                self.reply_author = TextEdit::new("");
            }
        }
    }

    /// Refresh when the tracker, comment inbox or selected context file changes on disk.
    pub fn poll(&mut self, seconds: f64) -> bool {
        if seconds - self.poll_last < 2.0 {
            return false;
        }
        self.poll_last = seconds;
        let Some(root) = self.selected_root() else {
            return false;
        };
        let tracker = mtime_of(&tracker_log_path(&root));
        if tracker != self.tracker_mtime {
            self.refresh_selected();
            return true;
        }
        let mut changed = false;
        let comments = mtime_of(&comments_path(&root));
        if comments != self.comments_mtime {
            self.reload_comments();
            changed = true;
        }
        let context = self
            .context_file
            .as_ref()
            .and_then(|rel| mtime_of(&root.join(rel)));
        if context != self.context_mtime {
            self.reload_selected_file();
            changed = true;
        }
        changed
    }

    /* ------------------------------------------------------ Context browser */

    pub fn file_search_tokens(&self) -> Vec<String> {
        self.file_search
            .text
            .split_whitespace()
            .map(|t| t.to_lowercase())
            .collect()
    }

    pub fn has_file_filter(&self) -> bool {
        !self.file_search.text.trim().is_empty()
    }

    /// Context files matching the rail's multi-token search (path, kind, title).
    pub fn filtered_context_files(&self) -> Vec<&ContextFileInfo> {
        let tokens = self.file_search_tokens();
        if tokens.is_empty() {
            return self.context_files.iter().collect();
        }
        self.context_files
            .iter()
            .filter(|file| {
                let hay = format!("{} {} {}", file.path, file.kind, file.title).to_lowercase();
                tokens.iter().all(|token| hay.contains(token))
            })
            .collect()
    }

    /// Open a discoverable context file by repository-relative path.
    pub fn open_context_file(&mut self, path: &str, switch_tab: bool) -> bool {
        let rel = match normalize_rel_path(path) {
            Ok(rel) => rel,
            Err(err) => {
                self.set_error(err.to_string());
                return false;
            }
        };
        if !self.context_files.iter().any(|f| f.path == rel) {
            self.set_error(format!("Context file not found: {rel}"));
            return false;
        }
        if switch_tab {
            self.tab = Tab::Context;
        }
        self.notice = None;
        if self.context_file.as_deref() != Some(rel.as_str()) {
            self.context_file = Some(rel);
            self.quote.clear();
            self.comment_body = TextEdit::new("");
            self.reload_selected_file();
        }
        true
    }

    pub fn open_comment_count(&self) -> usize {
        self.comments
            .iter()
            .filter(|comment| comment.status == "open")
            .count()
    }

    pub fn comment_counts_for_file(&self, path: &str) -> (usize, usize) {
        let mut open = 0;
        let mut total = 0;
        for comment in &self.comments {
            if comment.file == path {
                total += 1;
                if comment.status == "open" {
                    open += 1;
                }
            }
        }
        (open, total)
    }

    pub fn tracked_items_for_file(&self, path: &str) -> usize {
        self.items
            .iter()
            .filter(|item| item.spec_path.as_deref() == Some(path))
            .count()
    }

    /* ------------------------------------------------- Highlight comments */

    /// Store the latest non-empty highlight from the paper selection group.
    pub fn set_quote(&mut self, quote: &str) {
        let trimmed = quote.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.quote != trimmed {
            self.quote = trimmed.to_string();
        }
    }

    pub fn clear_quote(&mut self) {
        self.quote.clear();
        self.comment_body = TextEdit::new("");
    }

    pub fn submit_comment(&mut self) {
        let Some(root) = self.selected_root() else {
            self.set_error("Select a project first");
            return;
        };
        let Some(file) = self.context_file.clone() else {
            self.set_error("Select a context file first");
            return;
        };
        if self.quote.trim().is_empty() {
            self.set_error("Select a passage in a context file first");
            return;
        }
        let body = self.comment_body.text.trim().to_string();
        if body.is_empty() {
            self.set_error("Write a comment first");
            return;
        }
        let author = self.comment_author.text.trim().to_string();
        let author = if author.is_empty() {
            None
        } else {
            Some(author.as_str())
        };
        match add_comment(&root, &file, &self.quote, &body, author) {
            Ok(comment) => {
                self.quote.clear();
                self.comment_body = TextEdit::new("");
                self.reload_comments();
                self.set_success(format!("Comment {} added to the agent inbox", comment.id));
            }
            Err(err) => self.set_error(format!("{err:#}")),
        }
    }

    /* ---------------------------------------------------------- Agent inbox */

    pub fn filtered_comments(&self) -> Vec<&AgentComment> {
        let mut rows: Vec<&AgentComment> = self
            .comments
            .iter()
            .filter(|comment| match self.comment_filter {
                CommentFilter::All => true,
                CommentFilter::Open => comment.status == "open",
                CommentFilter::Resolved => comment.status == "resolved",
            })
            .collect();
        rows.sort_by(|a, b| {
            let rank = |c: &AgentComment| if c.status == "open" { 0 } else { 1 };
            rank(a)
                .cmp(&rank(b))
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });
        rows
    }

    pub fn begin_reply(&mut self, id: &str) {
        if self.reply_target.as_deref() == Some(id) {
            self.cancel_reply();
            return;
        }
        self.reply_target = Some(id.to_string());
        self.reply_body = TextEdit::new("");
        self.reply_author = TextEdit::new("");
    }

    pub fn cancel_reply(&mut self) {
        self.reply_target = None;
        self.reply_body = TextEdit::new("");
        self.reply_author = TextEdit::new("");
    }

    pub fn submit_reply(&mut self) {
        let Some(root) = self.selected_root() else {
            self.set_error("Select a project first");
            return;
        };
        let Some(id) = self.reply_target.clone() else {
            self.set_error("Open a comment before replying");
            return;
        };
        let body = self.reply_body.text.trim().to_string();
        if body.is_empty() {
            self.set_error("Write a reply first");
            return;
        }
        let author = self.reply_author.text.trim().to_string();
        let author = if author.is_empty() {
            None
        } else {
            Some(author.as_str())
        };
        match reply_to_comment(&root, &id, &body, author, None) {
            Ok(comment) => {
                self.cancel_reply();
                self.reload_comments();
                self.set_success(format!("Reply added to {}", comment.id));
            }
            Err(err) => self.set_error(format!("{err:#}")),
        }
    }

    pub fn toggle_comment_status(&mut self, id: &str) {
        let Some(root) = self.selected_root() else {
            self.set_error("Select a project first");
            return;
        };
        let next = match self.comments.iter().find(|c| c.id == id) {
            Some(comment) if comment.status == "open" => "resolved",
            Some(_) => "open",
            None => {
                self.set_error(format!("Unknown comment id: {id}"));
                return;
            }
        };
        match set_comment_status(&root, id, next) {
            Ok(comment) => {
                self.reload_comments();
                let message = if comment.status == "resolved" {
                    format!("Comment {} marked resolved", comment.id)
                } else {
                    format!("Comment {} reopened", comment.id)
                };
                self.set_success(message);
            }
            Err(err) => self.set_error(format!("{err:#}")),
        }
    }

    /// Copy-ready prompt for handing an inbox comment to an agent harness.
    pub fn copy_prompt(&self, id: &str) -> Option<String> {
        self.comments
            .iter()
            .find(|comment| comment.id == id)
            .map(comment_prompt)
    }

    /* ------------------------------------------------------------ Notices */

    pub fn set_error(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice {
            text: message.into(),
            error: true,
        });
    }

    pub fn set_success(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice {
            text: message.into(),
            error: false,
        });
    }

    pub fn dismiss_notice(&mut self) {
        self.notice = None;
    }

    /* ---------------------------------------------------------- Deep links */

    /// Apply `--tab`, `--file` and `--item` startup arguments.
    pub fn apply_launch_args(&mut self, args: &[String]) {
        let parsed = parse_launch_args(args);
        self.apply_deep_link(
            parsed.tab.as_deref(),
            parsed.file.as_deref(),
            parsed.item.as_deref(),
        );
    }

    /// Deep-link into a tab, a context file and/or a tracker item drawer.
    pub fn apply_deep_link(&mut self, tab: Option<&str>, file: Option<&str>, item: Option<&str>) {
        self.notice = None;
        let mut errors: Vec<String> = Vec::new();
        let mut tab_choice: Option<Tab> = None;
        if let Some(raw) = tab.map(str::trim).filter(|s| !s.is_empty()) {
            match raw.to_ascii_lowercase().as_str() {
                "board" => tab_choice = Some(Tab::Board),
                "roadmap" => tab_choice = Some(Tab::Roadmap),
                "history" => tab_choice = Some(Tab::History),
                "context" => tab_choice = Some(Tab::Context),
                other => errors.push(format!(
                    "Unknown tab: {other} (expected board|roadmap|context|history)"
                )),
            }
        }
        let file_param = file.map(str::trim).filter(|s| !s.is_empty());
        let mut deep_file: Option<String> = None;
        if let Some(raw) = file_param {
            match normalize_rel_path(raw) {
                Ok(rel) if self.context_files.iter().any(|f| f.path == rel) => {
                    deep_file = Some(rel);
                }
                _ => errors.push(format!("Context file not found: {raw}")),
            }
        }
        let item_param = item.map(str::trim).filter(|s| !s.is_empty());
        let mut deep_item: Option<String> = None;
        if let Some(raw) = item_param {
            if self.items.iter().any(|i| i.id == raw) {
                deep_item = Some(raw.to_string());
            } else {
                errors.push(format!("Tracker item not found: {raw}"));
            }
        }
        if let Some(tab) = tab_choice {
            self.tab = tab;
        } else if file_param.is_some() {
            self.tab = Tab::Context;
        } else if item_param.is_some() {
            self.tab = Tab::Board;
        }
        if let Some(rel) = deep_file {
            if self.context_file.as_deref() != Some(rel.as_str()) {
                self.quote.clear();
                self.comment_body = TextEdit::new("");
                self.context_file = Some(rel);
                self.reload_selected_file();
            }
        }
        if let Some(id) = deep_item {
            self.selected_task = Some(id);
        }
        if !errors.is_empty() {
            self.set_error(errors.join(" · "));
        }
    }

    /* ----------------------------------------------------- Board filters */

    pub fn search_tokens(&self) -> Vec<String> {
        self.search
            .text
            .split_whitespace()
            .map(|t| t.to_lowercase())
            .collect()
    }

    pub fn has_active_filters(&self) -> bool {
        self.phase_filter.is_some() || self.status_filter != StatusFilter::Any
    }

    pub fn clear_filters(&mut self) {
        self.phase_filter = None;
        self.status_filter = StatusFilter::Any;
    }

    /// Items that pass the board's phase, status and multi-token search filters.
    pub fn filtered_items(&self) -> Vec<&TrackerEvent> {
        let tokens = self.search_tokens();
        self.items
            .iter()
            .filter(|item| self.matches_filters(item, &tokens))
            .collect()
    }

    /// Items matching the search box only, newest update first (History tab).
    pub fn history_items(&self) -> Vec<&TrackerEvent> {
        let tokens = self.search_tokens();
        let mut rows: Vec<&TrackerEvent> = self
            .items
            .iter()
            .filter(|item| matches_tokens(item, &tokens))
            .collect();
        rows.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
        rows
    }

    fn matches_filters(&self, item: &TrackerEvent, tokens: &[String]) -> bool {
        if let Some(phase) = self.phase_filter {
            if !item.phase.eq_ignore_ascii_case(phase) {
                return false;
            }
        }
        if let Some(status) = self.status_filter.value() {
            if !item.status.eq_ignore_ascii_case(status) {
                return false;
            }
        }
        matches_tokens(item, tokens)
    }

    pub fn task_by_id(&self, id: &str) -> Option<&TrackerEvent> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn total(&self) -> usize {
        self.items.len()
    }

    pub fn shipped_count(&self) -> usize {
        self.items.iter().filter(|i| is_shipped(i)).count()
    }

    pub fn active_count(&self) -> usize {
        self.total().saturating_sub(self.shipped_count())
    }

    pub fn status_count(&self, status: &str) -> usize {
        self.items
            .iter()
            .filter(|i| i.status.eq_ignore_ascii_case(status))
            .count()
    }

    pub fn phase_count(&self, phase: &str) -> usize {
        self.items
            .iter()
            .filter(|i| i.phase.eq_ignore_ascii_case(phase))
            .count()
    }

    /// Distinct agents on this project, sorted by task count (desc) then name.
    pub fn agents(&self) -> Vec<(String, usize)> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for item in &self.items {
            let agent = if item.agent.trim().is_empty() {
                "unassigned".to_string()
            } else {
                item.agent.clone()
            };
            if let Some(entry) = counts.iter_mut().find(|(a, _)| a == &agent) {
                entry.1 += 1;
            } else {
                counts.push((agent, 1));
            }
        }
        counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        counts
    }

    pub fn latest_update(&self) -> Option<&DateTime<Utc>> {
        self.items.iter().map(|i| &i.updated_at).max()
    }
}

fn mtime_of(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

/// Build the same copy-for-agent prompt the Notice Board copies.
pub fn comment_prompt(comment: &AgentComment) -> String {
    let mut lines = vec![
        format!(
            "ForgeFlow agent comment {} ({}) on {}",
            comment.id, comment.status, comment.file
        ),
        String::new(),
        "Highlighted passage:".to_string(),
        comment
            .quote
            .lines()
            .map(|line| format!("> {line}"))
            .collect::<Vec<_>>()
            .join("\n"),
        String::new(),
        format!("Comment from {}:", comment.author),
        comment.body.clone(),
    ];
    if !comment.replies.is_empty() {
        lines.push(String::new());
        lines.push("Replies:".to_string());
        for reply in &comment.replies {
            lines.push(format!("- {}: {}", reply.author, reply.body));
        }
    }
    lines.push(String::new());
    lines.push(format!(
        "Reply with forgeflow MCP comments_reply (id: {}).",
        comment.id
    ));
    lines.join("\n")
}

fn clean_arg_value(value: String) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn launch_arg_value(args: &[String], index: &mut usize, inline: Option<String>) -> Option<String> {
    if let Some(value) = inline {
        return clean_arg_value(value);
    }
    let next = args.get(*index + 1)?;
    if next.starts_with("--") {
        return None;
    }
    *index += 1;
    clean_arg_value(next.clone())
}

/// Parse `--tab`, `--file` and `--item` (space or `=` form); unknown flags are ignored so
/// Rune's own `--snap`, `--scene` and `--size` arguments still work.
pub fn parse_launch_args(args: &[String]) -> LaunchArgs {
    let mut out = LaunchArgs::default();
    let mut i = 0usize;
    while i < args.len() {
        let (flag, inline) = match args[i].split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_string())),
            None => (args[i].as_str(), None),
        };
        match flag {
            "--tab" => {
                if let Some(value) = launch_arg_value(args, &mut i, inline) {
                    out.tab = Some(value.to_ascii_lowercase());
                }
            }
            "--file" => {
                if let Some(value) = launch_arg_value(args, &mut i, inline) {
                    out.file = Some(value);
                }
            }
            "--item" => {
                if let Some(value) = launch_arg_value(args, &mut i, inline) {
                    out.item = Some(value);
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

pub fn is_shipped(item: &TrackerEvent) -> bool {
    item.phase.eq_ignore_ascii_case("done") || item.status.eq_ignore_ascii_case("done")
}

fn matches_tokens(item: &TrackerEvent, tokens: &[String]) -> bool {
    if tokens.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {} {} {} {} {}",
        item.id,
        item.title,
        item.phase,
        item.status,
        item.agent,
        item.notes.as_deref().unwrap_or(""),
        item.spec_path.as_deref().unwrap_or(""),
    )
    .to_lowercase();
    tokens.iter().all(|token| haystack.contains(token))
}

pub fn format_minute(dt: &DateTime<Utc>) -> String {
    dt.format("%H:%M").to_string()
}

pub fn format_day(dt: &DateTime<Utc>) -> String {
    dt.format("%Y-%m-%d").to_string()
}

pub fn format_stamp(dt: &DateTime<Utc>) -> String {
    dt.format("%Y-%m-%d %H:%M UTC").to_string()
}

pub fn format_short(dt: &DateTime<Utc>) -> String {
    dt.format("%m-%d %H:%M").to_string()
}

/// Poll callback for `AppSpec::poll`.
pub fn poll(s: &mut AppState, seconds: f64, _tx: &mut Tx) -> bool {
    s.poll(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_deep_link_args_in_both_forms_and_ignores_rune_flags() {
        let args: Vec<String> = [
            "--snap",
            "/tmp/out.png",
            "--scene",
            "context",
            "--tab",
            "Context",
            "--file=docs/ARCHITECTURE.md",
            "--item",
            "F-002",
            "--size",
            "1440x1000",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let parsed = parse_launch_args(&args);
        assert_eq!(parsed.tab.as_deref(), Some("context"));
        assert_eq!(parsed.file.as_deref(), Some("docs/ARCHITECTURE.md"));
        assert_eq!(parsed.item.as_deref(), Some("F-002"));
    }

    #[test]
    fn missing_or_flag_like_values_are_ignored() {
        let args: Vec<String> = ["--file", "--item", "--tab"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let parsed = parse_launch_args(&args);
        assert_eq!(parsed, LaunchArgs::default());

        let args: Vec<String> = ["--item=  ", "--tab=board"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let parsed = parse_launch_args(&args);
        assert_eq!(
            parsed,
            LaunchArgs {
                tab: Some("board".to_string()),
                file: None,
                item: None,
            }
        );
    }

    #[test]
    fn formats_comment_prompt_like_the_notice_board() {
        let now = Utc::now();
        let comment = AgentComment {
            id: "c-007".to_string(),
            file: "docs/ARCHITECTURE.md".to_string(),
            quote: "Line one\nLine two".to_string(),
            body: "Is this still true?".to_string(),
            author: "maya".to_string(),
            status: "open".to_string(),
            created_at: now,
            updated_at: now,
            replies: vec![forgeflow_core::comments::CommentReply {
                id: "c-007-r-001".to_string(),
                author: "agent".to_string(),
                body: "Yes, see section 4.".to_string(),
                created_at: now,
            }],
        };
        let prompt = comment_prompt(&comment);
        assert!(prompt.contains("ForgeFlow agent comment c-007 (open) on docs/ARCHITECTURE.md"));
        assert!(prompt.contains("> Line one\n> Line two"));
        assert!(prompt.contains("Comment from maya:\nIs this still true?"));
        assert!(prompt.contains("- agent: Yes, see section 4."));
        assert!(prompt.ends_with("Reply with forgeflow MCP comments_reply (id: c-007)."));
    }
    fn project_fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join(".workflow/plans")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(
            root.join(".workflow/ACTIVE.md"),
            "# Active Context\n\nCurrent focus: context inbox.\n",
        )
        .unwrap();
        fs::write(
            root.join(".workflow/design.md"),
            "# Design\n\nWarm charcoal and cream paper.\n",
        )
        .unwrap();
        fs::write(
            root.join(".workflow/plans/f-001-test-plan.md"),
            "# Plan\n\nShip the context inbox.\n",
        )
        .unwrap();
        fs::write(
            root.join("AGENTS.md"),
            "# Agents\n\nNever assume APIs from memory.\n",
        )
        .unwrap();
        fs::write(
            root.join("docs/ARCHITECTURE.md"),
            "# Architecture\n\n- Event sourcing for billing mutations.\n",
        )
        .unwrap();
        let tracker = [
            r#"{"id":"F-001","title":"Ship context inbox","phase":"develop","status":"in_progress","agent":"opencode","spec_path":".workflow/plans/f-001-test-plan.md","notes":"UI and state","updated_at":"2026-12-18T12:00:00Z"}"#,
            r#"{"id":"F-002","title":"Old finished item","phase":"done","status":"done","agent":"codex","spec_path":null,"notes":null,"updated_at":"2026-12-18T10:00:00Z"}"#,
        ];
        fs::write(
            root.join(".workflow/tracker.jsonl"),
            format!("{}\n", tracker.join("\n")),
        )
        .unwrap();
        dir
    }

    fn registered(name: &str, root: &Path) -> RegisteredProject {
        RegisteredProject {
            name: name.to_string(),
            path: root.to_path_buf(),
            depth: "Beta".to_string(),
            indexer_mode: "disabled".to_string(),
            agents_md_lines: count_agents_md_lines(root),
            agents_md_budget: 170,
            active_items: 1,
            shipped_items: 1,
            last_synced_at: Utc::now(),
        }
    }

    #[test]
    fn loads_context_defaults_filters_and_rejects_bad_paths() {
        let dir = project_fixture();
        let mut s = AppState::with_projects(vec![registered("demo", dir.path())]);
        assert_eq!(s.tab, Tab::Board);
        assert_eq!(s.context_file.as_deref(), Some(".workflow/ACTIVE.md"));
        assert_eq!(
            s.context_content.as_ref().map(|f| f.info.path.as_str()),
            Some(".workflow/ACTIVE.md")
        );
        assert!(s
            .context_content
            .as_ref()
            .unwrap()
            .content
            .contains("Current focus"));
        assert_eq!(s.items.len(), 2);
        assert_eq!(s.active_count(), 1);
        assert_eq!(s.shipped_count(), 1);
        let paths: Vec<&str> = s.context_files.iter().map(|f| f.path.as_str()).collect();
        for expected in [
            ".workflow/ACTIVE.md",
            ".workflow/design.md",
            ".workflow/plans/f-001-test-plan.md",
            "AGENTS.md",
            "docs/ARCHITECTURE.md",
        ] {
            assert!(paths.contains(&expected), "missing context file {expected}");
        }

        s.comment_body = TextEdit::new("draft");
        assert!(s.open_context_file("docs/ARCHITECTURE.md", false));
        assert_eq!(s.context_file.as_deref(), Some("docs/ARCHITECTURE.md"));
        assert!(s
            .context_content
            .as_ref()
            .unwrap()
            .content
            .contains("Event sourcing"));
        assert_eq!(s.comment_body.text, "");
        assert!(s.notice.is_none());

        assert!(!s.open_context_file("../outside.md", false));
        let notice = s.notice.as_ref().unwrap();
        assert!(notice.error);
        assert!(notice.text.contains("may not contain '..'"));
        assert_eq!(s.context_file.as_deref(), Some("docs/ARCHITECTURE.md"));

        assert!(!s.open_context_file("docs/NOPE.md", true));
        assert_eq!(
            s.notice.as_ref().unwrap().text,
            "Context file not found: docs/NOPE.md"
        );
        assert_eq!(s.tab, Tab::Board);
        assert!(s.open_context_file("./AGENTS.md", false));
        assert_eq!(s.context_file.as_deref(), Some("AGENTS.md"));

        s.file_search = TextEdit::new("docs arch");
        let filtered = s.filtered_context_files();
        let ids: Vec<&str> = filtered.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(ids, vec!["docs/ARCHITECTURE.md"]);

        s.file_search = TextEdit::new("plans f-001");
        let filtered = s.filtered_context_files();
        let ids: Vec<&str> = filtered.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(ids, vec![".workflow/plans/f-001-test-plan.md"]);

        s.file_search = TextEdit::new("zzz");
        assert!(s.filtered_context_files().is_empty());
        s.file_search = TextEdit::new("");
        assert_eq!(s.filtered_context_files().len(), s.context_files.len());
    }

    #[test]
    fn deep_links_validate_files_items_tabs_and_errors() {
        let dir = project_fixture();
        let mut s = AppState::with_projects(vec![registered("demo", dir.path())]);

        s.apply_deep_link(Some("context"), Some("docs/ARCHITECTURE.md"), Some("F-001"));
        assert_eq!(s.tab, Tab::Context);
        assert_eq!(s.context_file.as_deref(), Some("docs/ARCHITECTURE.md"));
        assert_eq!(s.selected_task.as_deref(), Some("F-001"));
        assert!(s.notice.is_none());

        s.apply_deep_link(None, Some("./AGENTS.md"), None);
        assert_eq!(s.tab, Tab::Context);
        assert_eq!(s.context_file.as_deref(), Some("AGENTS.md"));
        assert_eq!(s.selected_task.as_deref(), Some("F-001"));

        s.apply_deep_link(None, None, Some("F-002"));
        assert_eq!(s.tab, Tab::Board);
        assert_eq!(s.selected_task.as_deref(), Some("F-002"));

        s.apply_deep_link(Some("history"), Some("docs/ARCHITECTURE.md"), None);
        assert_eq!(s.tab, Tab::History);
        assert_eq!(s.context_file.as_deref(), Some("docs/ARCHITECTURE.md"));

        // A `--file` argument implies Context even when the file is invalid; the previous
        // selection stays put and the invalid arguments are reported together.
        s.apply_deep_link(Some("bogus"), Some("docs/NOPE.md"), Some("F-999"));
        assert_eq!(s.tab, Tab::Context);
        assert_eq!(s.context_file.as_deref(), Some("docs/ARCHITECTURE.md"));
        let notice = s.notice.as_ref().unwrap();
        assert!(notice.error);
        assert!(notice.text.contains("Unknown tab: bogus"));
        assert!(notice.text.contains("Context file not found: docs/NOPE.md"));
        assert!(notice.text.contains("Tracker item not found: F-999"));

        s.apply_deep_link(Some("bogus"), None, None);
        assert_eq!(s.tab, Tab::Context);
        assert!(s
            .notice
            .as_ref()
            .unwrap()
            .text
            .starts_with("Unknown tab: bogus"));

        s.apply_deep_link(None, Some("../x.md"), None);
        assert!(s
            .notice
            .as_ref()
            .unwrap()
            .text
            .contains("Context file not found: ../x.md"));

        let args: Vec<String> = ["--file", "AGENTS.md", "--item=F-001", "--tab", "Context"]
            .iter()
            .map(|v| v.to_string())
            .collect();
        s.apply_launch_args(&args);
        assert_eq!(s.tab, Tab::Context);
        assert_eq!(s.context_file.as_deref(), Some("AGENTS.md"));
        assert_eq!(s.selected_task.as_deref(), Some("F-001"));
        assert!(s.notice.is_none());
    }

    #[test]
    fn comment_flow_quotes_validates_and_adds_to_inbox() {
        let dir = project_fixture();
        let mut s = AppState::with_projects(vec![registered("demo", dir.path())]);
        assert!(s.open_context_file("AGENTS.md", false));

        s.submit_comment();
        assert_eq!(
            s.notice.as_ref().unwrap().text,
            "Select a passage in a context file first"
        );
        assert!(s.notice.as_ref().unwrap().error);

        s.set_quote("   \n ");
        assert!(s.quote.is_empty());
        s.set_quote("  Never assume APIs from memory.  ");
        assert_eq!(s.quote, "Never assume APIs from memory.");
        s.set_quote("");
        assert_eq!(s.quote, "Never assume APIs from memory.");

        s.submit_comment();
        assert_eq!(s.notice.as_ref().unwrap().text, "Write a comment first");
        assert!(s.comments.is_empty());

        s.comment_body = TextEdit::new("draft");
        s.clear_quote();
        assert!(s.quote.is_empty());
        assert!(s.comment_body.text.is_empty());

        s.set_quote("Never assume APIs from memory.");
        s.comment_body = TextEdit::new("  Please link the docs.  ");
        s.comment_author = TextEdit::new("  ada  ");
        s.submit_comment();
        let notice = s.notice.as_ref().unwrap();
        assert!(!notice.error);
        assert_eq!(notice.text, "Comment c-001 added to the agent inbox");
        assert!(s.quote.is_empty());
        assert_eq!(s.comment_body.text, "");
        assert_eq!(s.comments.len(), 1);
        assert_eq!(s.open_comment_count(), 1);
        let c = &s.comments[0];
        assert_eq!(c.id, "c-001");
        assert_eq!(c.file, "AGENTS.md");
        assert_eq!(c.quote, "Never assume APIs from memory.");
        assert_eq!(c.body, "Please link the docs.");
        assert_eq!(c.author, "ada");
        assert_eq!(c.status, "open");
        assert_eq!(s.comment_counts_for_file("AGENTS.md"), (1, 1));
        assert_eq!(s.comment_counts_for_file(".workflow/ACTIVE.md"), (0, 0));

        s.set_quote("Holds every architectural decision");
        s.comment_body = TextEdit::new("Another note");
        s.comment_author = TextEdit::new("   ");
        s.submit_comment();
        let second = s.comments.iter().find(|c| c.id == "c-002").unwrap();
        assert_eq!(second.author, "user");
        assert!(!s.notice.as_ref().unwrap().error);

        s.context_file = None;
        s.set_quote("x");
        s.comment_body = TextEdit::new("x");
        s.submit_comment();
        assert_eq!(
            s.notice.as_ref().unwrap().text,
            "Select a context file first"
        );
    }

    #[test]
    fn inbox_filters_replies_resolves_and_reopens() {
        let dir = project_fixture();
        let root = dir.path();
        let first = add_comment(
            root,
            "AGENTS.md",
            "Never assume APIs",
            "First open note",
            Some("maya"),
        )
        .unwrap();
        assert_eq!(first.id, "c-001");
        std::thread::sleep(std::time::Duration::from_millis(25));
        let second = add_comment(
            root,
            "docs/ARCHITECTURE.md",
            "Event sourcing",
            "Resolved note",
            Some("jules"),
        )
        .unwrap();
        set_comment_status(root, &second.id, "resolved").unwrap();

        let mut s = AppState::with_projects(vec![registered("demo", root)]);
        assert_eq!(s.comments.len(), 2);
        assert_eq!(s.open_comment_count(), 1);
        let all: Vec<&str> = s
            .filtered_comments()
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(all, vec!["c-001", "c-002"]);

        s.comment_filter = CommentFilter::Open;
        let open: Vec<&str> = s
            .filtered_comments()
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(open, vec!["c-001"]);
        s.comment_filter = CommentFilter::Resolved;
        let resolved: Vec<&str> = s
            .filtered_comments()
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(resolved, vec!["c-002"]);
        s.comment_filter = CommentFilter::All;

        assert_eq!(
            s.tracked_items_for_file(".workflow/plans/f-001-test-plan.md"),
            1
        );
        assert_eq!(s.comment_counts_for_file("AGENTS.md"), (1, 1));

        s.begin_reply("c-001");
        assert_eq!(s.reply_target.as_deref(), Some("c-001"));
        s.begin_reply("c-001");
        assert!(s.reply_target.is_none());

        s.begin_reply("c-001");
        s.submit_reply();
        assert_eq!(s.notice.as_ref().unwrap().text, "Write a reply first");
        assert_eq!(s.reply_target.as_deref(), Some("c-001"));

        s.reply_body = TextEdit::new("  We updated the doc.  ");
        s.submit_reply();
        assert_eq!(s.notice.as_ref().unwrap().text, "Reply added to c-001");
        assert!(s.reply_target.is_none());
        assert_eq!(s.reply_body.text, "");
        let c1 = s.comments.iter().find(|c| c.id == "c-001").unwrap();
        assert_eq!(c1.replies.len(), 1);
        assert_eq!(c1.replies[0].id, "c-001-r-001");
        assert_eq!(c1.replies[0].author, "agent");
        assert_eq!(c1.replies[0].body, "We updated the doc.");

        s.begin_reply("c-001");
        s.reply_body = TextEdit::new("Confirmed");
        s.reply_author = TextEdit::new("codex");
        s.submit_reply();
        let c1 = s.comments.iter().find(|c| c.id == "c-001").unwrap();
        assert_eq!(c1.replies.len(), 2);
        assert_eq!(c1.replies[1].id, "c-001-r-002");
        assert_eq!(c1.replies[1].author, "codex");

        s.begin_reply("c-001");
        s.reply_body = TextEdit::new("draft");
        s.reply_author = TextEdit::new("ada");
        s.cancel_reply();
        assert!(s.reply_target.is_none());
        assert_eq!(s.reply_body.text, "");
        assert_eq!(s.reply_author.text, "");

        s.toggle_comment_status("c-001");
        let notice = s.notice.as_ref().unwrap();
        assert!(!notice.error);
        assert_eq!(notice.text, "Comment c-001 marked resolved");
        assert_eq!(s.open_comment_count(), 0);
        let all: Vec<&str> = s
            .filtered_comments()
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(all, vec!["c-001", "c-002"]);

        s.toggle_comment_status("c-001");
        assert_eq!(s.notice.as_ref().unwrap().text, "Comment c-001 reopened");
        assert_eq!(s.open_comment_count(), 1);

        s.toggle_comment_status("c-999");
        assert!(s.notice.as_ref().unwrap().error);
        assert_eq!(s.notice.as_ref().unwrap().text, "Unknown comment id: c-999");

        let prompt = s.copy_prompt("c-001").unwrap();
        assert!(prompt.contains("First open note"));
        assert!(prompt.contains("- codex: Confirmed"));
        assert!(s.copy_prompt("c-999").is_none());

        s.reply_target = Some("missing".to_string());
        s.reload_comments();
        assert!(s.reply_target.is_none());
    }

    #[test]
    fn switching_projects_resets_context_drafts_and_selection() {
        let dir_a = project_fixture();
        let dir_b = project_fixture();
        fs::write(dir_b.path().join("AGENTS.md"), "# Agents B\n").unwrap();
        fs::write(
            dir_b.path().join(".workflow/ACTIVE.md"),
            "# Active B\n\nSecond project focus.\n",
        )
        .unwrap();
        add_comment(
            dir_b.path(),
            "AGENTS.md",
            "quote B",
            "B comment",
            Some("ada"),
        )
        .unwrap();

        let projects = vec![
            registered("alpha", dir_a.path()),
            registered("beta", dir_b.path()),
        ];
        let mut s = AppState::with_projects(projects);
        assert!(s.open_context_file("AGENTS.md", false));
        s.selected_task = Some("F-001".to_string());
        s.set_quote("quote!");
        s.comment_body = TextEdit::new("draft");
        s.comment_author = TextEdit::new("ada");
        s.file_search = TextEdit::new("agents");
        s.comment_filter = CommentFilter::Resolved;
        s.begin_reply("c-001");
        s.reply_body = TextEdit::new("reply draft");
        s.reply_author = TextEdit::new("codex");
        s.set_success("saved");

        s.select_project(1);
        assert_eq!(s.selected_idx, 1);
        assert_eq!(s.selected_project().unwrap().name, "beta");
        assert!(s.selected_task.is_none());
        assert_eq!(s.context_file.as_deref(), Some(".workflow/ACTIVE.md"));
        assert!(s
            .context_content
            .as_ref()
            .unwrap()
            .content
            .contains("Second project focus."));
        assert_eq!(s.items.len(), 2);
        assert_eq!(s.comments.len(), 1);
        assert_eq!(s.comments[0].body, "B comment");
        assert_eq!(s.comment_filter, CommentFilter::All);
        assert!(s.quote.is_empty());
        assert!(s.comment_body.text.is_empty());
        assert!(s.comment_author.text.is_empty());
        assert!(s.file_search.text.is_empty());
        assert!(s.reply_target.is_none());
        assert!(s.reply_body.text.is_empty());
        assert!(s.reply_author.text.is_empty());
        assert!(s.notice.is_none());

        s.set_quote("keep");
        s.select_project(1);
        assert_eq!(s.quote, "keep");
        s.select_project(99);
        assert_eq!(s.selected_idx, 1);
        assert_eq!(s.quote, "keep");
    }

    #[test]
    fn poll_reloads_comments_selected_file_and_tracker() {
        let dir = project_fixture();
        let root = dir.path();
        let mut s = AppState::with_projects(vec![registered("demo", root)]);
        assert!(s.open_context_file("AGENTS.md", false));

        assert!(!s.poll(1.0));
        assert!(!s.poll(2.0));

        std::thread::sleep(std::time::Duration::from_millis(25));
        add_comment(
            root,
            "AGENTS.md",
            "Never assume APIs",
            "From an agent",
            Some("codex"),
        )
        .unwrap();
        assert!(s.poll(4.0));
        assert_eq!(s.comments.len(), 1);
        assert_eq!(s.comments[0].body, "From an agent");
        assert!(!s.poll(6.0));

        std::thread::sleep(std::time::Duration::from_millis(25));
        fs::write(
            root.join("AGENTS.md"),
            "# Agents\n\nFresh instructions from disk.\n",
        )
        .unwrap();
        assert!(s.poll(8.0));
        assert!(s
            .context_content
            .as_ref()
            .unwrap()
            .content
            .contains("Fresh instructions from disk."));
        assert!(!s.poll(10.0));

        std::thread::sleep(std::time::Duration::from_millis(25));
        let line = r#"{"id":"F-003","title":"New tracker item","phase":"scope","status":"open","agent":"opencode","spec_path":null,"notes":null,"updated_at":"2026-12-18T13:00:00Z"}"#;
        let mut log = fs::read_to_string(root.join(".workflow/tracker.jsonl")).unwrap();
        log.push_str(line);
        log.push('\n');
        fs::write(root.join(".workflow/tracker.jsonl"), log).unwrap();
        assert!(s.poll(12.0));
        assert_eq!(s.items.len(), 3);
        assert!(s.task_by_id("F-003").is_some());

        let mut empty = AppState::empty();
        assert!(!empty.poll(2.0));
    }
}
