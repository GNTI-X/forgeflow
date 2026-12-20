//! ForgeFlow Desktop — native Mission Control for the ForgeFlow workflow engine.
//!
//! One window, live readout of `~/.config/forgeflow/projects.json` and each project's
//! `.workflow/` tracker, AGENTS.md budget, context files, highlight-to-agent comment inbox
//! and ACTIVE.md context window. Rune renders the same visual language as the Notice Board
//! web UI: warm charcoal, indigo hero, pastel status cards and a cream paper context viewer.
//!
//! Deep links: `--tab board|history|context`, `--file <context path>`, `--item <tracker id>`.

mod panels;
mod state;
mod theme;
mod ui;
mod view;

use crate::state::{AppState, CommentFilter, PlanDialogTab, StatusFilter, Tab};
use rune::{AppSpec, Key, KeyEvent, TextEdit, Tx};

fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Escape => {
            if s.plan_dialog.take().is_some() {
                true
            } else if s.selected_task.take().is_some() {
                true
            } else if s.reply_target.is_some() {
                s.cancel_reply();
                true
            } else if !s.quote.is_empty() {
                s.clear_quote();
                true
            } else if s.notice.is_some() {
                s.dismiss_notice();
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
                        tx.focus("file-search-input", false);
                    } else {
                        tx.focus("search-input", false);
                    }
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
                    s.tab = Tab::Roadmap;
                    true
                }
                "3" => {
                    s.tab = Tab::History;
                    true
                }
                "p" => {
                    s.plan_dialog = match s.plan_dialog {
                        Some(_) => None,
                        None => Some(PlanDialogTab::BuildPlan),
                    };
                    true
                }
                "4" => {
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

fn select_default_context(s: &mut AppState) {
    let target = if s
        .context_files
        .iter()
        .any(|f| f.path == ".workflow/ACTIVE.md")
    {
        Some(".workflow/ACTIVE.md".to_string())
    } else {
        s.context_files.first().map(|f| f.path.clone())
    };
    if let Some(path) = target {
        s.open_context_file(&path, false);
    }
}

fn scene_context(s: &mut AppState) {
    s.tab = Tab::Context;
    s.selected_task = None;
    s.notice = None;
    s.comment_filter = CommentFilter::All;
    s.cancel_reply();
    s.clear_quote();
    select_default_context(s);
}

fn scene_inbox(s: &mut AppState) {
    s.tab = Tab::Context;
    s.selected_task = None;
    s.notice = None;
    s.comment_filter = CommentFilter::All;
    s.cancel_reply();
    s.clear_quote();
    let first_open = s
        .filtered_comments()
        .into_iter()
        .find(|comment| comment.status == "open")
        .cloned();
    if let Some(comment) = first_open {
        s.open_context_file(&comment.file, false);
        s.quote = comment.quote.clone();
        s.comment_body = TextEdit::new(
            "Keep the first open note highlighted on launch, and put the reply form right under it.",
        );
        s.reply_target = Some(comment.id.clone());
        s.reply_body = TextEdit::new(
            "Good call — the inbox now opens on the first open note, and the reply form sits right under it.",
        );
    } else {
        select_default_context(s);
    }
}

fn scene_empty(s: &mut AppState) {
    s.projects.clear();
    s.refresh_selected();
}

fn print_help() {
    println!(
        "forgeflow-desktop {} — native Mission Control for ForgeFlow projects.\n\
\n\
Usage: forgeflow-desktop [OPTIONS]\n\
\n\
Options:\n\
  --tab <board|roadmap|history|context>  Open a specific view\n\
  --file <path>                  Open a context file (implies the Context tab)\n\
  --item <tracker-id>            Open a tracker item drawer\n\
  --snap <png>                   Render a headless PNG snapshot and exit\n\
  --scene <name>                 Snapshot scene: default, drawer, filtered, history,\n\
                                 context, inbox, empty\n\
  --size <WxH>                   Window/snapshot size (default 1440x1000)\n\
  -h, --help                     Print this help\n\
  -V, --version                  Print version",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("forgeflow-desktop {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_help();
        return;
    }
    let mut state = AppState::new();
    state.apply_launch_args(&args);
    let spec = AppSpec::<AppState> {
        title: "ForgeFlow Mission Control",
        size: (1440.0, 1000.0),
        min_size: Some((1040.0, 680.0)),
        scenes: &[
            ("default", scene_board),
            ("drawer", scene_drawer),
            ("filtered", scene_filtered),
            ("history", scene_history),
            ("context", scene_context),
            ("inbox", scene_inbox),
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
    };
    spec.with_state(state).prewarm_effects(true).run();
}
