//! State model for ForgeFlow Desktop: projects, tracker items, filters and file polling.

use chrono::{DateTime, Utc};
use forgeflow_core::agents_md::count_agents_md_lines;
use forgeflow_core::config::ProjectConfig;
use forgeflow_core::registry::{ProjectRegistry, RegisteredProject};
use forgeflow_core::tracker::{
    active_md_path, load_projected_items, tracker_log_path, TrackerEvent,
};
use rune::{TextEdit, Tx};
use std::fs;
use std::time::SystemTime;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Board,
    History,
    Context,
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
    pub agents_md_lines: usize,
    pub agents_md_budget: usize,
    pub agents_md_exists: bool,
    pub tracker_exists: bool,
    pub indexer_mode: String,
    pub search: TextEdit,
    pub phase_filter: Option<&'static str>,
    pub status_filter: StatusFilter,
    pub selected_task: Option<String>,
    pub refreshed_at: DateTime<Utc>,
    pub tracker_mtime: Option<SystemTime>,
    pub poll_last: f64,
}

impl AppState {
    pub fn new() -> Self {
        let mut s = Self {
            projects: Vec::new(),
            selected_idx: 0,
            tab: Tab::Board,
            items: Vec::new(),
            active_md: String::new(),
            active_md_lines: 0,
            active_md_bytes: 0,
            agents_md_lines: 0,
            agents_md_budget: 170,
            agents_md_exists: false,
            tracker_exists: false,
            indexer_mode: "disabled".to_string(),
            search: TextEdit::new(""),
            phase_filter: None,
            status_filter: StatusFilter::Any,
            selected_task: None,
            refreshed_at: Utc::now(),
            tracker_mtime: None,
            poll_last: 0.0,
        };
        s.refresh_all();
        s
    }

    pub fn selected_project(&self) -> Option<&RegisteredProject> {
        self.projects.get(self.selected_idx)
    }

    pub fn select_project(&mut self, idx: usize) {
        if idx >= self.projects.len() || idx == self.selected_idx {
            return;
        }
        self.selected_idx = idx;
        self.selected_task = None;
        self.refresh_selected();
    }

    /// Re-read `~/.config/forgeflow/projects.json` and every project's `.workflow` files.
    pub fn refresh_all(&mut self) {
        let previous_path = self.projects.get(self.selected_idx).map(|p| p.path.clone());
        self.projects = ProjectRegistry::load()
            .map(|r| r.projects)
            .unwrap_or_default();
        if let Some(path) = previous_path {
            if let Some(idx) = self.projects.iter().position(|p| p.path == path) {
                self.selected_idx = idx;
            }
        }
        if self.selected_idx >= self.projects.len() {
            self.selected_idx = 0;
        }
        self.refreshed_at = Utc::now();
        self.refresh_selected();
    }

    /// Re-read the selected project's tracker, ACTIVE.md, config and AGENTS.md budget.
    pub fn refresh_selected(&mut self) {
        let Some(proj) = self.projects.get(self.selected_idx).cloned() else {
            self.items.clear();
            self.active_md.clear();
            self.active_md_lines = 0;
            self.active_md_bytes = 0;
            self.agents_md_lines = 0;
            self.agents_md_exists = false;
            self.tracker_exists = false;
            self.tracker_mtime = None;
            self.selected_task = None;
            return;
        };

        self.items = load_projected_items(&proj.path).unwrap_or_default();
        self.active_md = fs::read_to_string(active_md_path(&proj.path)).unwrap_or_default();
        self.active_md_lines = self.active_md.lines().count();
        self.active_md_bytes = self.active_md.len();
        self.agents_md_lines = count_agents_md_lines(&proj.path);
        self.agents_md_exists = proj.path.join("AGENTS.md").exists();
        let log_path = tracker_log_path(&proj.path);
        self.tracker_exists = log_path.exists();
        self.tracker_mtime = fs::metadata(&log_path).ok().and_then(|m| m.modified().ok());

        if let Ok(cfg) = ProjectConfig::load(&proj.path) {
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
        self.refreshed_at = Utc::now();
    }

    /// Refresh when the tracker file changes on disk (polled every couple of seconds).
    pub fn poll(&mut self, seconds: f64) -> bool {
        if seconds - self.poll_last < 2.0 {
            return false;
        }
        self.poll_last = seconds;
        let mtime = self
            .selected_project()
            .and_then(|p| fs::metadata(tracker_log_path(&p.path)).ok())
            .and_then(|m| m.modified().ok());
        if mtime != self.tracker_mtime {
            self.refresh_selected();
            return true;
        }
        false
    }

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
        rows.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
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

/// Poll callback for `AppSpec::poll`.
pub fn poll(s: &mut AppState, seconds: f64, _tx: &mut Tx) -> bool {
    s.poll(seconds)
}
