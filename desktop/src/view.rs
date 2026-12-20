//! Mission Control shell: project rail, top bar, kanban board and the overlay task drawer.

use crate::panels;
use crate::state::{format_day, AppState, PlanDialogTab, Tab};
use crate::theme::{self, Palette};
use crate::ui::{self, fs};
use forgeflow_core::tracker::TrackerEvent;
use rune::tok::radius;
use rune::{col, el, row, spacer, text, text_input, Color, Cx, El, ScrollSpec};

pub fn view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let p = theme::palette();
    row()
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(sidebar(s, &p))
        .child(workspace(s, &p))
}

fn workspace(s: &AppState, p: &Palette) -> El {
    let mut main = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .fill(p.bg)
        .child(topbar(s, p))
        .child(content(s, p));

    if let Some(task) = s.selected_task.as_deref().and_then(|id| s.task_by_id(id)) {
        let scrim = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Color::BLACK.alpha(0.30))
            .on_press(|s: &mut AppState| s.selected_task = None);
        main = main.child(scrim).child(panels::drawer(s, task, p));
    } else if let Some(dialog_tab) = s.plan_dialog {
        let scrim = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Color::BLACK.alpha(0.45))
            .on_press(|s: &mut AppState| s.plan_dialog = None);
        main = main
            .child(scrim)
            .child(panels::plan_dialog(s, dialog_tab, p));
    }
    main
}

fn sidebar(s: &AppState, p: &Palette) -> El {
    let mut rail = col()
        .w(224.0)
        .h_full()
        .fill(p.rail)
        .px(14.0)
        .pt(16.0)
        .pb(12.0)
        .gap(12.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.line)
        .border_layout()
        .child(brand(p))
        .child(ui::section_label(
            p,
            "PROJECTS",
            Some(format!("{:02}", s.projects.len())),
        ));

    let mut list = col().w_full().gap(5.0);
    if s.projects.is_empty() {
        list = list.child(empty_projects(p));
    } else {
        for (idx, project) in s.projects.iter().enumerate() {
            let active = idx == s.selected_idx;
            let name = project.name.clone();
            let sub = format!("{} · {} active", project.depth, project.active_items);
            let color = theme::agent_color(p, &project.name);
            let mut button = row()
                .key(format!("proj-{idx}"))
                .w_full()
                .h(50.0)
                .px(7.0)
                .gap(9.0)
                .center_y()
                .radius(13.0)
                .fill(if active {
                    p.surface2
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if active {
                        p.orange.alpha(0.45)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover(if active {
                    p.surface2
                } else {
                    p.surface.alpha(0.75)
                })
                .press_scale(0.985)
                .focusable(true)
                .role("button")
                .label(format!("Open project {name}"))
                .on_press(move |s: &mut AppState| s.select_project(idx))
                .child(ui::rounded_tile(
                    p,
                    color,
                    30.0,
                    9.0,
                    &theme::initial(&project.name),
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(name)
                                .font(fs(13.0, 700.0))
                                .color(if active { p.ink } else { p.ink_soft })
                                .truncate(),
                        )
                        .child(text(sub).font(fs(9.5, 600.0)).color(p.muted).truncate()),
                );
            if active {
                button = button.child(ui::dot(p.orange, 6.0));
            }
            list = list.child(button);
        }
    }

    rail = rail
        .child(list.scroll(ScrollSpec::default()).grow(1.0).min_h(0.0))
        .child(budget_card(s, p))
        .child(sidebar_footer(p));
    rail
}

fn brand(p: &Palette) -> El {
    row()
        .w_full()
        .items_center()
        .gap(10.0)
        .px(3.0)
        .pb(2.0)
        .child(
            el().size(36.0, 36.0)
                .radius(11.0)
                .linear_gradient(2.36, [(0.0, p.orange_light), (1.0, p.orange_deep)])
                .center()
                .child(text("F").font(fs(18.0, 800.0)).color(p.dark_ink)),
        )
        .child(
            col()
                .gap(0.0)
                .child(text("ForgeFlow").font(fs(16.0, 800.0)).color(p.ink))
                .child(
                    text("MISSION CONTROL")
                        .font(ui::label_style(8.5, 800.0))
                        .color(p.muted),
                ),
        )
}

fn empty_projects(p: &Palette) -> El {
    col()
        .w_full()
        .padding(11.0)
        .gap(5.0)
        .radius(13.0)
        .border(1.0, p.line)
        .border_dash(4.0, 4.0)
        .child(
            text("No projects yet")
                .font(fs(11.5, 700.0))
                .color(p.ink_soft),
        )
        .child(
            text("Run forgeflow init in a repo, then forgeflow track sync.")
                .font(fs(10.0, 500.0))
                .color(p.muted)
                .wrap(),
        )
        .child(
            text("forgeflow init")
                .font(fs(9.5, 600.0).mono())
                .color(p.orange_light),
        )
}

fn budget_card(s: &AppState, p: &Palette) -> El {
    let ratio = s.agents_md_lines as f32 / s.agents_md_budget.max(1) as f32;
    let over = ratio > 1.0;
    let color = if over { p.red } else { p.lilac };
    col()
        .key("sidebar-budget")
        .w_full()
        .padding(11.0)
        .gap(7.0)
        .radius(14.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .hover(p.surface2.alpha(0.7))
        .role("button")
        .label("Open context budget")
        .on_press(|s: &mut AppState| s.tab = Tab::Context)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(ui::eyebrow(p, "CONTEXT BUDGET", p.muted))
                .child(
                    text(format!("{}/{}L", s.agents_md_lines, s.agents_md_budget))
                        .font(fs(9.5, 700.0).mono())
                        .color(color),
                ),
        )
        .child(ui::meter(p, ratio, color, 5.0))
        .child(
            text(if over {
                "Over budget — trim AGENTS.md"
            } else {
                "AGENTS.md healthy"
            })
            .font(fs(9.5, 600.0))
            .color(if over { p.red } else { p.muted }),
        )
}

fn sidebar_footer(p: &Palette) -> El {
    row()
        .w_full()
        .items_center()
        .justify_between()
        .px(3.0)
        .child(
            row()
                .gap(5.0)
                .items_center()
                .child(ui::kbd(p, "R"))
                .child(text("Refresh").font(fs(9.5, 600.0)).color(p.faint)),
        )
        .child(
            text(concat!("v", env!("CARGO_PKG_VERSION")))
                .font(fs(9.5, 600.0).mono())
                .color(p.faint),
        )
}

fn topbar(s: &AppState, p: &Palette) -> El {
    let name = s
        .selected_project()
        .map(|project| project.name.clone())
        .unwrap_or_else(|| "No project".to_string());
    let depth = s
        .selected_project()
        .map(|project| project.depth.clone())
        .unwrap_or_else(|| "—".to_string());

    row()
        .w_full()
        .h(60.0)
        .px(22.0)
        .gap(10.0)
        .items_center()
        .fill(p.bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
        .border_layout()
        .child(
            row()
                .gap(7.0)
                .items_center()
                .child(text("Workspace").font(fs(12.0, 500.0)).color(p.faint))
                .child(text("/").font(fs(12.0, 500.0)).color(p.faint))
                .child(text(name).font(fs(14.5, 700.0)).color(p.ink))
                .child(depth_badge(p, &depth)),
        )
        .child(spacer())
        .child(search_field(s, p))
        .child(tabs(s, p))
        .child(plan_dialog_button(p))
        .child(live_pill(p))
        .child(refresh_button(p))
}

fn plan_dialog_button(p: &Palette) -> El {
    row()
        .key("open-plan-dialog")
        .h(32.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(999.0)
        .fill(p.surface)
        .border(1.0, p.orange.alpha(0.35))
        .hover(p.surface2)
        .press_scale(0.96)
        .focusable(true)
        .role("button")
        .label("Open Build Plan and Progress Tracker dialog")
        .on_press(|s: &mut AppState| s.plan_dialog = Some(PlanDialogTab::BuildPlan))
        .child(ui::kbd(p, "P"))
        .child(text("Plan").font(fs(11.0, 700.0)).color(p.orange_light))
}

fn depth_badge(p: &Palette, depth: &str) -> El {
    row()
        .h(20.0)
        .px(7.0)
        .center()
        .radius(999.0)
        .fill(p.surface2)
        .border(1.0, p.line)
        .child(
            text(depth.to_uppercase())
                .font(ui::label_style(8.5, 800.0))
                .color(p.orange_light),
        )
}

fn search_field(s: &AppState, p: &Palette) -> El {
    let disabled = s.tab == Tab::Context;
    if disabled {
        return row()
            .w(200.0)
            .h(32.0)
            .px(11.0)
            .gap(7.0)
            .center_y()
            .radius(999.0)
            .fill(p.surface)
            .border(1.0, p.line)
            .child(magnifier(p, true))
            .child(
                text("Search on Board or History")
                    .font(fs(11.0, 500.0))
                    .color(p.faint)
                    .truncate(),
            );
    }
    row()
        .w(200.0)
        .h(32.0)
        .px(11.0)
        .gap(7.0)
        .center_y()
        .radius(999.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .child(magnifier(p, false))
        .child(
            text_input(&s.search, fs(11.5, 500.0))
                .key("search-input")
                .label("Search tasks")
                .placeholder("Search tasks", p.faint)
                .color(p.ink)
                .fill(Color::TRANSPARENT)
                .h(28.0)
                .padding(0.0)
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.search),
        )
        .child(ui::kbd(p, "/"))
}

fn magnifier(p: &Palette, dim: bool) -> El {
    let color = if dim { p.faint.alpha(0.6) } else { p.faint };
    el().size(13.0, 13.0)
        .child(
            el().absolute(1.0, 1.0)
                .size(7.5, 7.5)
                .radius(3.75)
                .border(1.3, color),
        )
        .child(
            el().absolute(7.6, 7.6)
                .size(4.0, 1.3)
                .radius(0.65)
                .fill(color)
                .rotate(0.78),
        )
}

fn tabs(s: &AppState, p: &Palette) -> El {
    let mut bar = row()
        .h(34.0)
        .padding(3.0)
        .gap(2.0)
        .radius(999.0)
        .fill(p.surface)
        .border(1.0, p.line);
    let open_comments = s.open_comment_count();
    for tab in [Tab::Board, Tab::Roadmap, Tab::History, Tab::Context] {
        let active = s.tab == tab;
        let label = match tab {
            Tab::Board => "Board",
            Tab::Roadmap => "Roadmap",
            Tab::History => "History",
            Tab::Context => "Context",
        };
        let mut button = row()
            .key(format!("tab-{}", label.to_lowercase()))
            .h(28.0)
            .px(10.0)
            .gap(6.0)
            .center()
            .radius(999.0)
            .fill(if active {
                p.surface3
            } else {
                Color::TRANSPARENT
            })
            .hover(if active {
                p.surface3
            } else {
                p.surface2.alpha(0.7)
            })
            .focusable(true)
            .role("tab")
            .label(match tab {
                Tab::Context if open_comments > 0 => {
                    format!("Context tab, {open_comments} open comments")
                }
                _ => format!("{label} tab"),
            })
            .on_press(move |s: &mut AppState| s.tab = tab)
            .child(
                text(label)
                    .font(fs(11.5, if active { 700.0 } else { 500.0 }))
                    .color(if active { p.ink } else { p.muted }),
            );
        if tab == Tab::Context && open_comments > 0 {
            button = button.child(
                row()
                    .h(17.0)
                    .px(5.0)
                    .center()
                    .radius(999.0)
                    .fill(p.orange.alpha(0.22))
                    .child(
                        text(open_comments.to_string())
                            .font(fs(9.0, 800.0))
                            .color(p.orange_light),
                    ),
            );
        }
        bar = bar.child(button);
    }
    bar
}

fn live_pill(p: &Palette) -> El {
    row()
        .h(28.0)
        .px(9.0)
        .gap(6.0)
        .center_y()
        .radius(999.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .label("Live file tracking")
        .child(ui::soft_dot(p, p.mint, 6.0))
        .child(text("Live").font(fs(10.5, 700.0)).color(p.mint))
}

fn refresh_button(p: &Palette) -> El {
    row()
        .key("refresh")
        .h(32.0)
        .px(9.0)
        .gap(6.0)
        .center_y()
        .radius(999.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .hover(p.surface2)
        .press_scale(0.96)
        .focusable(true)
        .role("button")
        .label("Refresh workspace")
        .on_press(|s: &mut AppState| s.refresh_all())
        .child(ui::kbd(p, "R"))
        .child(text("Refresh").font(fs(11.0, 600.0)).color(p.ink_soft))
}

fn content(s: &AppState, p: &Palette) -> El {
    let mut page = col()
        .key("page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(22.0)
        .gap(16.0);
    if s.tab != Tab::Context {
        page = page.scroll(ScrollSpec::default());
    }

    if s.projects.is_empty() {
        return page.child(panels::empty_workspace(p));
    }

    if let Some(notice) = &s.notice {
        let accent = if notice.error { p.red } else { p.mint };
        page = page.child(
            row()
                .key("notice-banner")
                .w_full()
                .px(12.0)
                .py(9.0)
                .gap(9.0)
                .items_center()
                .radius(12.0)
                .fill(accent.alpha(0.12))
                .border(1.0, accent.alpha(0.35))
                .role("status")
                .label(notice.text.clone())
                .child(ui::dot(accent, 7.0))
                .child(
                    text(notice.text.clone())
                        .font(fs(11.5, 600.0))
                        .color(if notice.error { p.orange_light } else { p.mint })
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(ui::ghost_button(
                    p,
                    "notice-dismiss",
                    "Dismiss",
                    |s: &mut AppState| s.dismiss_notice(),
                )),
        );
    }

    page = match s.tab {
        Tab::Board => page
            .child(panels::hero(s, p))
            .child(panels::stats(s, p))
            .child(board_toolbar(s, p))
            .child(board(s, p)),
        Tab::Roadmap => page
            .child(ui::header_title(
                p,
                "Roadmap",
                "Living build plan and phased milestone progress synced with your tracker.",
            ))
            .child(panels::roadmap(s, p)),
        Tab::History => page
            .child(ui::header_title(
                p,
                "History",
                "Every tracker update, newest first — .workflow/tracker.jsonl",
            ))
            .child(panels::history(s, p)),
        Tab::Context => page
            .child(ui::header_title(
                p,
                "Context",
                "The files agents read on every turn. Local by default; commit only what you choose.",
            ))
            .child(panels::context(s, p)),
    };
    page
}

fn board_toolbar(s: &AppState, p: &Palette) -> El {
    let filtered = s.filtered_items().len();
    let mut pills = row().gap(5.0).items_center();
    let all_active = s.phase_filter.is_none();
    pills = pills.child(
        row()
            .key("filter-all")
            .h(31.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .radius(999.0)
            .fill(if all_active {
                p.orange.alpha(0.15)
            } else {
                p.surface
            })
            .border(
                1.0,
                if all_active {
                    p.orange.alpha(0.5)
                } else {
                    p.line
                },
            )
            .hover(p.orange.alpha(0.09))
            .focusable(true)
            .role("button")
            .label("Show every phase")
            .on_press(|s: &mut AppState| s.phase_filter = None)
            .child(ui::dot(p.orange, 7.0))
            .child(text("All").font(fs(11.5, 700.0)).color(if all_active {
                p.orange_light
            } else {
                p.ink_soft
            }))
            .child(
                text(s.total().to_string())
                    .font(fs(10.0, 800.0))
                    .color(if all_active { p.orange } else { p.muted }),
            ),
    );

    for phase in theme::phase_list(p) {
        let active = s.phase_filter == Some(phase.key);
        let key = phase.key;
        let count = s.phase_count(phase.key);
        pills = pills.child(
            row()
                .key(format!("filter-{}", phase.key))
                .h(31.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(999.0)
                .fill(if active {
                    phase.color.alpha(0.15)
                } else {
                    p.surface
                })
                .border(
                    1.0,
                    if active {
                        phase.color.alpha(0.55)
                    } else {
                        p.line
                    },
                )
                .hover(phase.color.alpha(0.09))
                .focusable(true)
                .role("button")
                .label(format!("Filter by {} phase", phase.label))
                .on_press(move |s: &mut AppState| {
                    s.phase_filter = if s.phase_filter == Some(key) {
                        None
                    } else {
                        Some(key)
                    };
                })
                .child(ui::dot(phase.color, 7.0))
                .child(text(phase.label).font(fs(11.5, 700.0)).color(if active {
                    phase.color
                } else {
                    p.ink_soft
                }))
                .child(
                    text(count.to_string())
                        .font(fs(10.0, 800.0))
                        .color(if active {
                            phase.color.alpha(0.8)
                        } else {
                            p.muted
                        }),
                ),
        );
    }

    let status = s.status_filter;
    let status_color = status
        .value()
        .map(|value| theme::status_dot(p, value))
        .unwrap_or(p.muted);
    let status_active = status != crate::state::StatusFilter::Any;

    let mut toolbar = row()
        .key("board-toolbar")
        .w_full()
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(pills)
        .child(spacer())
        .child(
            text(format!("{filtered} of {}", s.total()))
                .font(fs(10.0, 600.0).mono())
                .color(p.faint),
        )
        .child(
            row()
                .key("status-filter")
                .h(31.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(999.0)
                .fill(if status_active {
                    status_color.alpha(0.14)
                } else {
                    p.surface
                })
                .border(
                    1.0,
                    if status_active {
                        status_color.alpha(0.5)
                    } else {
                        p.line
                    },
                )
                .hover(p.surface2.alpha(0.8))
                .focusable(true)
                .role("button")
                .label(format!(
                    "Status filter: {}. Activate to cycle.",
                    status.label()
                ))
                .on_press(|s: &mut AppState| s.status_filter = s.status_filter.next())
                .child(ui::dot(status_color, 6.0))
                .child(
                    text(format!("Status: {}", status.label()))
                        .font(fs(11.0, 700.0))
                        .color(if status_active {
                            status_color
                        } else {
                            p.ink_soft
                        }),
                ),
        );

    if s.has_active_filters() {
        toolbar = toolbar.child(
            row()
                .key("clear-filters")
                .h(31.0)
                .px(9.0)
                .center()
                .radius(999.0)
                .hover(p.surface2)
                .focusable(true)
                .role("button")
                .label("Clear phase and status filters")
                .on_press(|s: &mut AppState| s.clear_filters())
                .child(
                    text("Clear filters")
                        .font(fs(11.0, 700.0))
                        .color(p.orange_light),
                ),
        );
    }
    toolbar
}

fn board(s: &AppState, p: &Palette) -> El {
    let filtered = s.filtered_items();
    if s.items.is_empty() {
        return empty_board(p, true);
    }
    if filtered.is_empty() {
        return empty_board(p, false);
    }

    let mut row = row()
        .key("board")
        .w_full()
        .gap(12.0)
        .items_start()
        .scroll_x();
    for phase in theme::phase_list(p) {
        row = row.child(column(s, p, &phase, &filtered));
    }
    row
}

fn column(s: &AppState, p: &Palette, phase: &theme::Phase, filtered: &[&TrackerEvent]) -> El {
    let items: Vec<&TrackerEvent> = filtered
        .iter()
        .copied()
        .filter(|item| item.phase.eq_ignore_ascii_case(phase.key))
        .collect();
    let mut column = col()
        .key(format!("col-{}", phase.key))
        .w(224.0)
        .min_w(224.0)
        .padding(10.0)
        .gap(8.0)
        .radius(18.0)
        .gradient(phase.color.alpha(0.10), p.surface)
        .border(1.0, p.line);

    column = column.child(
        row()
            .w_full()
            .items_center()
            .gap(7.0)
            .px(3.0)
            .pt(2.0)
            .pb(1.0)
            .child(ui::dot(phase.color, 8.0))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(phase.label)
                            .font(fs(13.5, 700.0))
                            .color(p.ink)
                            .truncate(),
                    )
                    .child(
                        text(phase.sub)
                            .font(fs(9.0, 500.0))
                            .color(p.muted)
                            .truncate(),
                    ),
            )
            .child(
                row()
                    .h(19.0)
                    .px(6.0)
                    .center()
                    .radius(999.0)
                    .fill(phase.color.alpha(0.13))
                    .child(
                        text(items.len().to_string())
                            .font(fs(9.5, 800.0))
                            .color(phase.color),
                    ),
            ),
    );

    if items.is_empty() {
        column = column.child(ui::empty_note(p, "No tasks", "in this phase"));
    } else {
        for item in items.into_iter().take(100) {
            column = column.child(task_card(p, item));
        }
    }
    let _ = s;
    column
}

fn task_card(p: &Palette, item: &TrackerEvent) -> El {
    let st = theme::status_style(p, &item.status);
    let agent = if item.agent.trim().is_empty() {
        "unassigned".to_string()
    } else {
        item.agent.clone()
    };
    let id = item.id.clone();
    let mut card = col()
        .key(format!("card-{}", item.id))
        .w_full()
        .padding(11.0)
        .gap(6.0)
        .radius(15.0)
        .linear_gradient(2.8, [(0.0, st.top), (1.0, st.bottom)])
        .border(1.0, st.line)
        .box_shadow(theme::shadow(
            p,
            8.0,
            22.0,
            if st.pastel { 0.20 } else { 0.30 },
        ))
        .hover(Color::WHITE.alpha(0.035))
        .press_scale(0.985)
        .focusable(true)
        .role("button")
        .label(format!(
            "Task {}: {}, {}",
            item.id,
            item.title,
            st.label.to_lowercase()
        ))
        .on_press(move |s: &mut AppState| s.selected_task = Some(id.clone()))
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(ui::status_chip(p, &item.status, st.pastel))
                .child(spacer())
                .child(
                    text(item.id.clone())
                        .font(fs(9.5, 600.0).mono())
                        .color(st.muted),
                ),
        )
        .child(
            text(item.title.clone())
                .font(fs(12.5, 700.0).lh(17.5))
                .color(st.ink)
                .wrap()
                .max_lines(3),
        );

    if let Some(notes) = item
        .notes
        .as_deref()
        .filter(|notes| !notes.trim().is_empty())
    {
        card = card.child(
            text(notes.to_string())
                .font(fs(10.5, 500.0).lh(15.0))
                .color(st.muted)
                .wrap()
                .max_lines(2),
        );
    }

    let mut foot = row()
        .w_full()
        .items_center()
        .gap(5.0)
        .pt(6.0)
        .border_sides([0.6, 0.0, 0.0, 0.0], st.line)
        .border_layout()
        .child(ui::avatar(p, &agent, 18.0))
        .child(
            text(agent)
                .font(fs(9.5, 700.0))
                .color(st.ink)
                .max_w(78.0)
                .truncate(),
        )
        .child(spacer());

    if item
        .spec_path
        .as_deref()
        .is_some_and(|spec| !spec.trim().is_empty())
    {
        foot = foot.child(
            row()
                .h(18.0)
                .px(6.0)
                .center()
                .radius(999.0)
                .fill(if st.pastel {
                    Color::BLACK.alpha(0.07)
                } else {
                    Color::WHITE.alpha(0.07)
                })
                .label(format!(
                    "Spec: {}",
                    item.spec_path.as_deref().unwrap_or_default()
                ))
                .child(text("spec").font(fs(8.5, 700.0)).color(st.muted)),
        );
    }
    card.child(foot)
}

fn empty_board(p: &Palette, no_items: bool) -> El {
    let mut card = col()
        .w_full()
        .min_h(220.0)
        .center()
        .gap(7.0)
        .radius(20.0)
        .border(1.0, p.line)
        .border_dash(5.0, 5.0)
        .px(24.0)
        .py(30.0);

    if no_items {
        card = card
            .child(
                text("Nothing on the board yet")
                    .font(fs(18.0, 800.0))
                    .color(p.ink),
            )
            .child(
                text("Ask an agent to add work, or create the first task from the CLI:")
                    .font(fs(11.5, 500.0))
                    .color(p.muted)
                    .wrap(),
            )
            .child(ui::command_pill(
                p,
                "forgeflow track add 'Ship the first slice' --phase scope --agent opencode",
                p.orange_light,
            ));
    } else {
        card = card
            .child(
                text("No tasks match these filters")
                    .font(fs(18.0, 800.0))
                    .color(p.ink),
            )
            .child(
                text("Try another phase, status or search term.")
                    .font(fs(11.5, 500.0))
                    .color(p.muted),
            )
            .child(
                row()
                    .h(30.0)
                    .px(12.0)
                    .center()
                    .radius(999.0)
                    .fill(p.orange.alpha(0.16))
                    .border(1.0, p.orange.alpha(0.4))
                    .hover(p.orange.alpha(0.24))
                    .focusable(true)
                    .role("button")
                    .label("Clear filters")
                    .on_press(|s: &mut AppState| s.clear_filters())
                    .child(
                        text("Clear filters")
                            .font(fs(11.0, 700.0))
                            .color(p.orange_light),
                    ),
            );
    }
    card
}

/// History view rows are grouped by UTC day with a thin timeline rule.
pub fn history_list(s: &AppState, p: &Palette) -> El {
    let rows = s.history_items();
    if rows.is_empty() {
        return col()
            .w_full()
            .min_h(180.0)
            .center()
            .gap(6.0)
            .radius(18.0)
            .border(1.0, p.line)
            .border_dash(5.0, 5.0)
            .child(text("No history yet").font(fs(17.0, 800.0)).color(p.ink))
            .child(
                text("Tracker updates appear here as agents move work.")
                    .font(fs(11.0, 500.0))
                    .color(p.muted),
            );
    }

    let mut list = col().w_full().gap(6.0);
    let mut day = String::new();
    for item in rows {
        let this_day = format_day(&item.updated_at);
        if this_day != day {
            day = this_day.clone();
            list = list.child(
                row()
                    .w_full()
                    .items_center()
                    .gap(10.0)
                    .pt(8.0)
                    .pb(2.0)
                    .child(
                        text(day.clone())
                            .font(ui::label_style(9.5, 800.0))
                            .color(p.muted),
                    )
                    .child(el().grow(1.0).h(1.0).fill(p.line)),
            );
        }
        list = list.child(history_row(p, item));
    }
    list
}

fn history_row(p: &Palette, item: &TrackerEvent) -> El {
    let phase = theme::phase_meta(p, &item.phase);
    let agent = if item.agent.trim().is_empty() {
        "unassigned".to_string()
    } else {
        item.agent.clone()
    };
    let id = item.id.clone();
    row()
        .key(format!("hist-{}", item.id))
        .w_full()
        .padding(11.0)
        .gap(10.0)
        .items_center()
        .radius(14.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .hover(p.surface2.alpha(0.8))
        .press_scale(0.995)
        .focusable(true)
        .role("button")
        .label(format!("Open task {} from history", item.id))
        .on_press(move |s: &mut AppState| s.selected_task = Some(id.clone()))
        .child(
            text(crate::state::format_minute(&item.updated_at))
                .font(fs(10.0, 600.0).mono())
                .color(p.faint),
        )
        .child(ui::dot(phase.color, 7.0))
        .child(
            text(phase.label)
                .font(fs(10.0, 700.0))
                .color(phase.color)
                .w(58.0)
                .truncate(),
        )
        .child(ui::status_chip(p, &item.status, false))
        .child(
            text(item.title.clone())
                .font(fs(12.0, 600.0))
                .color(p.ink)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            row()
                .gap(5.0)
                .items_center()
                .child(ui::avatar(p, &agent, 18.0))
                .child(
                    text(agent)
                        .font(fs(9.5, 600.0))
                        .color(p.muted)
                        .max_w(88.0)
                        .truncate(),
                ),
        )
}

/// Small helper for the drawer close affordance and the search-clearing button.
pub fn close_button(p: &Palette, on_press: impl Fn(&mut AppState) + 'static) -> El {
    row()
        .key("close-detail")
        .size(27.0, 27.0)
        .center()
        .radius(radius::MD)
        .fill(p.surface2)
        .hover(p.surface3)
        .press_scale(0.94)
        .focusable(true)
        .role("button")
        .label("Close task detail")
        .on_press(on_press)
        .child(text("×").font(fs(16.0, 500.0)).color(p.muted))
}
