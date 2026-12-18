//! ForgeFlow Mission Control — Native Multi-Project Dashboard built with `anomalyco/rune`.
//!
//! Reads `~/.config/forgeflow/projects.json` and each repository's `.workflow/` files
//! via `forgeflow-core` so you can monitor every project's Notice Board, AGENTS.md budget,
//! and ACTIVE.md context window in one native GPU-rendered Rust app.
//!
//! Because Rune runs headlessly, coding agents can verify UI changes by rendering PNGs
//! and inspecting the element tree without opening a window.

use forgeflow_core::agents_md::count_agents_md_lines;
use forgeflow_core::registry::{ProjectRegistry, RegisteredProject};
use forgeflow_core::tracker::{active_md_path, load_projected_items, TrackerEvent};
use rune::prelude::*;
use std::fs;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewTab {
    NoticeBoard,
    ContextFiles,
}

struct DashboardState {
    projects: Vec<RegisteredProject>,
    selected_idx: usize,
    tab: ViewTab,
    items: Vec<TrackerEvent>,
    active_md: String,
    agents_md_lines: usize,
}

impl DashboardState {
    fn load() -> Self {
        let projects = ProjectRegistry::load().map(|r| r.projects).unwrap_or_default();
        let mut s = Self {
            projects,
            selected_idx: 0,
            tab: ViewTab::NoticeBoard,
            items: Vec::new(),
            active_md: String::new(),
            agents_md_lines: 0,
        };
        s.refresh_selected();
        s
    }

    fn refresh_selected(&mut self) {
        if let Some(proj) = self.projects.get(self.selected_idx) {
            self.items = load_projected_items(&proj.path).unwrap_or_default();
            self.active_md = fs::read_to_string(active_md_path(&proj.path))
                .unwrap_or_else(|_| "Run `forgeflow track sync` in this repo.".to_string());
            self.agents_md_lines = count_agents_md_lines(&proj.path);
        }
    }
}

fn view(s: &DashboardState, _: &mut Cx<DashboardState>) -> El {
    let t = tok::theme(true);

    // Left rail: all registered ForgeFlow projects on this machine
    let mut sidebar = col()
        .w(260.0)
        .h_full()
        .gap(8.0)
        .p(16.0)
        .fill(t.surface)
        .child(text("ForgeFlow Projects").font(type_::TITLE).color(t.text));

    if s.projects.is_empty() {
        sidebar = sidebar.child(
            text("No projects registered yet.\nRun `forgeflow init` in any repo.")
                .color(t.text_muted),
        );
    } else {
        for (idx, proj) in s.projects.iter().enumerate() {
            let active = idx == s.selected_idx;
            let row_btn = el()
                .key(format!("proj-{idx}"))
                .focusable(true)
                .p(10.0)
                .radius(8.0)
                .fill(if active { tok::accent(0, true) } else { t.bg })
                .on_press(move |st: &mut DashboardState| {
                    st.selected_idx = idx;
                    st.refresh_selected();
                })
                .child(
                    col()
                        .gap(2.0)
                        .child(text(proj.name.clone()).color(t.text))
                        .child(
                            text(format!(
                                "{} · {} active · {} shipped",
                                proj.depth, proj.active_items, proj.shipped_items
                            ))
                            .color(t.text_muted),
                        ),
                );
            sidebar = sidebar.child(row_btn);
        }
    }

    // Top bar: tabs + AGENTS.md line-budget badge
    let header_title = s
        .projects
        .get(s.selected_idx)
        .map(|p| format!("{} — AGENTS.md {}/{}L", p.name, s.agents_md_lines, p.agents_md_budget))
        .unwrap_or_else(|| "ForgeFlow Mission Control".to_string());

    let topbar = row()
        .w_full()
        .gap(12.0)
        .p(16.0)
        .child(text(header_title).font(type_::TITLE).color(t.text))
        .child(
            el()
                .key("tab-board")
                .focusable(true)
                .p(8.0)
                .radius(6.0)
                .fill(if s.tab == ViewTab::NoticeBoard { tok::accent(0, true) } else { t.surface })
                .on_press(|st: &mut DashboardState| st.tab = ViewTab::NoticeBoard)
                .child(text("Notice Board").color(t.text)),
        )
        .child(
            el()
                .key("tab-context")
                .focusable(true)
                .p(8.0)
                .radius(6.0)
                .fill(if s.tab == ViewTab::ContextFiles { tok::accent(0, true) } else { t.surface })
                .on_press(|st: &mut DashboardState| st.tab = ViewTab::ContextFiles)
                .child(text("ACTIVE.md").color(t.text)),
        );

    // Main workspace body
    let body = match s.tab {
        ViewTab::NoticeBoard => {
            let phases = ["scope", "architect", "develop", "verify", "done"];
            let mut board = row().w_full().h_full().gap(12.0).p(16.0);
            for phase in phases {
                let mut column = col()
                    .w(210.0)
                    .gap(8.0)
                    .p(12.0)
                    .radius(10.0)
                    .fill(t.surface)
                    .child(text(phase.to_uppercase()).color(t.text_muted));

                for item in s.items.iter().filter(|i| i.phase.eq_ignore_ascii_case(phase)).take(20) {
                    column = column.child(
                        col()
                            .p(10.0)
                            .radius(8.0)
                            .fill(t.bg)
                            .gap(4.0)
                            .child(text(format!("{} · {}", item.id, item.status)).color(t.text_muted))
                            .child(text(item.title.clone()).color(t.text)),
                    );
                }
                board = board.child(column);
            }
            board
        }
        ViewTab::ContextFiles => col()
            .w_full()
            .h_full()
            .p(16.0)
            .child(text(s.active_md.clone()).color(t.text)),
    };

    row()
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(sidebar)
        .child(col().w_full().h_full().child(topbar).child(body))
}

fn main() {
    rune::run(DashboardState::load(), view);
}
