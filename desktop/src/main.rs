//! ForgeFlow Desktop — native Mission Control for the ForgeFlow workflow engine.
//!
//! One window, live readout of `~/.config/forgeflow/projects.json` and each project's
//! `.workflow/` tracker, AGENTS.md budget and ACTIVE.md context window. Rune renders the
//! same visual language as the Notice Board web UI: warm charcoal, indigo hero, pastel
//! status cards and a cream paper context viewer.

mod panels;
mod state;
mod theme;
mod ui;
mod view;

use crate::state::{AppState, StatusFilter, Tab};
use rune::{App, AppSpec, Key, KeyEvent, Tx};

fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Escape => {
            if s.selected_task.take().is_some() {
                true
            } else {
                false
            }
        }
        Key::Text(t) => {
            let lower = t.to_lowercase();
            match lower.as_str() {
                "r" => {
                    s.refresh_all();
                    true
                }
                "/" => {
                    if s.tab == Tab::Context {
                        s.tab = Tab::Board;
                    }
                    tx.focus("search-input", false);
                    true
                }
                "n" => {
                    s.tab = Tab::Board;
                    s.phase_filter = None;
                    s.status_filter = StatusFilter::Any;
                    true
                }
                "1" => {
                    s.tab = Tab::Board;
                    true
                }
                "2" => {
                    s.tab = Tab::History;
                    true
                }
                "3" => {
                    s.tab = Tab::Context;
                    true
                }
                _ => false,
            }
        }
        _ => false,
    }
}

fn scene_board(s: &mut AppState) {
    s.tab = Tab::Board;
    s.selected_task = None;
}

fn scene_drawer(s: &mut AppState) {
    s.tab = Tab::Board;
    s.selected_task = s
        .items
        .iter()
        .find(|item| item.status.eq_ignore_ascii_case("blocked"))
        .or_else(|| {
            s.items
                .iter()
                .find(|item| item.status.eq_ignore_ascii_case("in_progress"))
        })
        .or_else(|| s.items.first())
        .map(|item| item.id.clone());
}

fn scene_filtered(s: &mut AppState) {
    s.tab = Tab::Board;
    s.selected_task = None;
    s.phase_filter = Some("develop");
    s.status_filter = StatusFilter::InProgress;
}

fn scene_history(s: &mut AppState) {
    s.tab = Tab::History;
    s.selected_task = None;
}

fn scene_context(s: &mut AppState) {
    s.tab = Tab::Context;
    s.selected_task = None;
}

fn scene_empty(s: &mut AppState) {
    s.projects.clear();
    s.items.clear();
    s.active_md.clear();
    s.selected_task = None;
}

fn main() {
    App::new(AppSpec::<AppState> {
        title: "ForgeFlow Mission Control",
        size: (1440.0, 1000.0),
        min_size: Some((1040.0, 680.0)),
        scenes: &[
            ("default", scene_board),
            ("drawer", scene_drawer),
            ("filtered", scene_filtered),
            ("history", scene_history),
            ("context", scene_context),
            ("empty", scene_empty),
        ],
        poll: Some(state::poll),
        on_key: Some(on_key),
        ..AppSpec::new(
            "ForgeFlow Mission Control",
            (1440.0, 1000.0),
            AppState::new,
            view::view,
        )
    })
    .prewarm_effects(true)
    .run();
}
