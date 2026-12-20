//! Mission Control panels: hero, stat cards, context paper viewer, history and task drawer.

use crate::state::{
    comment_prompt, format_minute, format_short, format_stamp, AppState, CommentFilter,
    PlanDialogTab,
};
use crate::theme::{self, Palette};
use crate::ui::{self, fs};
use crate::view;
use forgeflow_core::comments::AgentComment;
use forgeflow_core::context::ContextFileInfo;
use forgeflow_core::tracker::TrackerEvent;
use rune::{col, el, row, spacer, text, text_input, Align, Color, El, ScrollSpec, TextStyle};

fn c(hex: u32) -> Color {
    Color::srgb(hex)
}

fn ca(hex: u32, a: f32) -> Color {
    Color::srgb(hex).alpha(a)
}

/* ------------------------------------------------------------------ Hero */

pub fn hero(s: &AppState, p: &Palette) -> El {
    let project = s.selected_project();
    let name = project
        .map(|pr| pr.name.clone())
        .unwrap_or_else(|| "forgeflow".to_string());
    let depth = project
        .map(|pr| pr.depth.clone())
        .unwrap_or_else(|| "beta".to_string());
    let path = project
        .map(|pr| pr.path.display().to_string())
        .unwrap_or_default();
    let active = s.active_count();
    let total = s.total();
    let phase_total = theme::PHASE_KEYS
        .iter()
        .filter(|key| s.phase_count(key) > 0)
        .count();
    let in_flight = s.status_count("in_progress");
    let blocked = s.status_count("blocked");
    let agents = s.agents();
    let latest = s
        .latest_update()
        .map(format_minute)
        .unwrap_or_else(|| "—".to_string());

    let glow_a = el()
        .absolute(-60.0, -124.0)
        .size(350.0, 350.0)
        .radius(175.0)
        .radial_gradient(
            [0.5, 0.5],
            175.0,
            [(0.0, p.orange.alpha(0.40)), (1.0, p.orange.alpha(0.0))],
        );
    let glow_b = el()
        .absolute(430.0, -170.0)
        .size(480.0, 480.0)
        .radius(240.0)
        .radial_gradient(
            [0.5, 0.5],
            240.0,
            [
                (0.0, c(0x7c6bff).alpha(0.46)),
                (1.0, c(0x7c6bff).alpha(0.0)),
            ],
        );
    let glow_c = el()
        .absolute(790.0, 36.0)
        .size(300.0, 300.0)
        .radius(150.0)
        .radial_gradient(
            [0.5, 0.5],
            150.0,
            [(0.0, p.pink.alpha(0.16)), (1.0, p.pink.alpha(0.0))],
        );

    let mut agent_stack = row().gap(5.0).items_center();
    for (agent, _) in agents.iter().take(4) {
        agent_stack = agent_stack.child(ui::avatar(p, agent, 23.0));
    }
    if agents.len() > 4 {
        agent_stack = agent_stack.child(
            row()
                .h(23.0)
                .px(7.0)
                .center()
                .radius(999.0)
                .fill(Color::WHITE.alpha(0.10))
                .child(
                    text(format!("+{}", agents.len() - 4))
                        .font(fs(9.5, 700.0))
                        .color(Color::WHITE.alpha(0.85)),
                ),
        );
    }

    let mut eyebrow_row = row().gap(7.0).items_center().flex_wrap();
    eyebrow_row = eyebrow_row
        .child(
            row()
                .h(22.0)
                .px(8.0)
                .center()
                .radius(999.0)
                .fill(p.orange.alpha(0.20))
                .border(1.0, p.orange.alpha(0.42))
                .child(
                    text("MISSION CONTROL")
                        .font(ui::label_style(8.5, 800.0))
                        .color(p.orange_light),
                ),
        )
        .child(
            row()
                .h(22.0)
                .px(8.0)
                .center()
                .radius(999.0)
                .fill(Color::WHITE.alpha(0.08))
                .border(1.0, Color::WHITE.alpha(0.12))
                .child(
                    text(depth.to_uppercase())
                        .font(ui::label_style(8.5, 800.0))
                        .color(c(0xd9d2ff)),
                ),
        );
    if !path.is_empty() {
        eyebrow_row = eyebrow_row.child(
            text(path)
                .font(fs(9.5, 500.0).mono())
                .color(Color::WHITE.alpha(0.78))
                .max_w(380.0)
                .truncate(),
        );
    }

    let mut left = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(9.0)
        .child(eyebrow_row)
        .child(
            text(name)
                .font(TextStyle::new(32.0, 800.0).tracking(-0.4))
                .color(c(0xfbf7ef)),
        )
        .child(
            text(format!(
                "Agentic delivery cockpit — {active} active items across {phase_total} phases · {total} tracked."
            ))
            .font(fs(12.0, 500.0))
            .color(c(0xcfc7e8))
            .wrap(),
        );

    if !agents.is_empty() {
        left = left.child(
            row().gap(8.0).items_center().child(agent_stack).child(
                text(format!("{} agents in the loop", agents.len()))
                    .font(fs(10.5, 600.0))
                    .color(c(0xbdb5dc)),
            ),
        );
    }

    let frac = if active > 0 {
        in_flight as f32 / active as f32
    } else {
        0.0
    };
    let in_flight_card = col()
        .key("in-flight-card")
        .w(250.0)
        .padding(14.0)
        .gap(8.0)
        .radius(17.0)
        .fill(Color::WHITE.alpha(0.065))
        .border(1.0, Color::WHITE.alpha(0.14))
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(ui::eyebrow(p, "IN FLIGHT", c(0xd9d2ff)))
                .child(ui::soft_dot(p, p.orange, 6.0)),
        )
        .child(
            row()
                .items_center()
                .gap(7.0)
                .child(
                    text(in_flight.to_string())
                        .font(fs(30.0, 800.0))
                        .color(p.ink),
                )
                .child(text("moving").font(fs(11.0, 600.0)).color(c(0xcbc4e8))),
        )
        .child(
            text(format!("{in_flight} in progress · {blocked} blocked"))
                .font(fs(10.0, 500.0))
                .color(c(0xc6bfe0)),
        )
        .child(
            el().w_full()
                .h(6.0)
                .radius(3.0)
                .fill(Color::WHITE.alpha(0.12))
                .child(
                    el().w_frac(frac.clamp(0.0, 1.0))
                        .h(6.0)
                        .radius(3.0)
                        .linear_gradient(1.57, [(0.0, p.orange), (1.0, p.pink)]),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text(format!("updated {latest} UTC"))
                        .font(fs(9.5, 500.0))
                        .color(c(0xa9a2c6)),
                )
                .child(
                    text(format!("{total} total"))
                        .font(fs(9.5, 600.0))
                        .color(c(0xa9a2c6)),
                ),
        );

    col()
        .key("hero")
        .w_full()
        .radius(24.0)
        .padding(22.0)
        .clip_rounded(24.0)
        .linear_gradient(
            2.35,
            [(0.0, c(0x2b2568)), (0.52, c(0x191633)), (1.0, c(0x251b34))],
        )
        .border(1.0, p.lilac.alpha(0.18))
        .box_shadow(theme::shadow(p, 18.0, 44.0, 0.35))
        .child(glow_a)
        .child(glow_b)
        .child(glow_c)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(18.0)
                .child(left)
                .child(in_flight_card),
        )
}

/* ------------------------------------------------------------------ Stats */

pub fn stats(s: &AppState, p: &Palette) -> El {
    let total = s.total();
    let shipped = s.shipped_count();
    let active = s.active_count();
    let shipped_pct = (shipped * 100).checked_div(total).unwrap_or(0);
    let phase_total = theme::PHASE_KEYS
        .iter()
        .filter(|key| s.phase_count(key) > 0)
        .count();
    let budget = s.agents_md_budget.max(1);
    let lines = s.agents_md_lines;
    let ratio = lines as f32 / budget as f32;
    let over = ratio > 1.0;
    let budget_color = if over { p.red } else { p.lilac };

    let open_card = col()
        .key("stat-open")
        .grow(1.0)
        .min_w(0.0)
        .h(114.0)
        .padding(14.0)
        .gap(5.0)
        .radius(17.0)
        .linear_gradient(2.4, [(0.0, c(0xffbf68)), (1.0, c(0xff8726))])
        .box_shadow(theme::shadow(p, 12.0, 30.0, 0.28))
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(ui::eyebrow(p, "OPEN WORK", ca(0x3a1e05, 0.88)))
                .child(ui::dot(ca(0x3a1e05, 0.82), 6.0)),
        )
        .child(
            text(active.to_string())
                .font(fs(29.0, 800.0))
                .color(c(0x2a1503)),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text(format!("across {phase_total} phases"))
                        .font(fs(10.0, 600.0))
                        .color(ca(0x4a2a08, 0.88)),
                )
                .child(
                    text(format!("{total} tracked"))
                        .font(fs(9.5, 700.0))
                        .color(ca(0x3a1e05, 0.88)),
                ),
        );

    let shipped_card = col()
        .key("stat-shipped")
        .grow(1.0)
        .min_w(0.0)
        .h(114.0)
        .padding(14.0)
        .gap(5.0)
        .radius(17.0)
        .fill(c(0x121c1b))
        .border(1.0, p.mint.alpha(0.20))
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(ui::eyebrow(p, "SHIPPED", p.mint.alpha(0.82)))
                .child(ui::dot(p.mint.alpha(0.85), 6.0)),
        )
        .child(
            row()
                .items_center()
                .gap(6.0)
                .child(
                    text(shipped.to_string())
                        .font(fs(29.0, 800.0))
                        .color(p.mint),
                )
                .child(text("done").font(fs(10.0, 600.0)).color(p.muted)),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text(format!("{shipped_pct}% of tracker"))
                        .font(fs(10.0, 500.0))
                        .color(p.muted),
                )
                .child(text("shipped").font(fs(9.5, 600.0)).color(p.faint)),
        );

    let budget_card = col()
        .key("stat-budget")
        .grow(1.0)
        .min_w(0.0)
        .h(114.0)
        .padding(13.0)
        .gap(5.0)
        .radius(17.0)
        .fill(c(0x191628))
        .border(1.0, p.lilac.alpha(0.22))
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(ui::eyebrow(p, "AGENTS.MD BUDGET", p.lilac.alpha(0.86)))
                .child(ui::dot(budget_color, 6.0)),
        )
        .child(
            row()
                .items_end()
                .gap(4.0)
                .child(
                    text(lines.to_string())
                        .font(fs(27.0, 800.0))
                        .color(budget_color),
                )
                .child(
                    text(format!("/ {budget} lines"))
                        .font(fs(9.5, 600.0))
                        .color(p.muted)
                        .pb(5.0),
                ),
        )
        .child(ui::meter(p, ratio, budget_color, 5.0))
        .child(
            text(if over {
                format!("{}% — over budget", (ratio * 100.0).round() as i64)
            } else {
                format!("{}% of context budget", (ratio * 100.0).round() as i64)
            })
            .font(fs(9.5, 500.0))
            .color(if over { p.red } else { p.muted }),
        );

    let indexer_card = col()
        .key("stat-indexer")
        .grow(1.0)
        .min_w(0.0)
        .h(114.0)
        .padding(14.0)
        .gap(5.0)
        .radius(17.0)
        .fill(c(0x121b29))
        .border(1.0, p.sky.alpha(0.22))
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(ui::eyebrow(p, "CONTEXT INDEXER", p.sky.alpha(0.86)))
                .child(ui::dot(p.sky.alpha(0.85), 6.0)),
        )
        .child(
            row()
                .items_center()
                .gap(6.0)
                .child(text(total.to_string()).font(fs(29.0, 800.0)).color(p.sky))
                .child(text("items tracked").font(fs(10.0, 600.0)).color(p.muted)),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(5.0)
                .child(ui::dot(p.sky.alpha(0.8), 5.0))
                .child(
                    text(format!("indexer · {}", s.indexer_mode))
                        .font(fs(9.5, 500.0))
                        .color(p.muted)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    text(format!("{}L", s.active_md_lines))
                        .font(fs(9.5, 600.0).mono())
                        .color(p.faint),
                ),
        );

    row()
        .key("stats")
        .w_full()
        .gap(12.0)
        .items_start()
        .child(open_card)
        .child(shipped_card)
        .child(budget_card)
        .child(indexer_card)
}

/* ---------------------------------------------------------------- History */

pub fn history(s: &AppState, p: &Palette) -> El {
    view::history_list(s, p)
}

/* ---------------------------------------------------------------- Roadmap */

pub fn roadmap(s: &AppState, p: &Palette) -> El {
    let bp_label = s
        .build_plan_path
        .clone()
        .unwrap_or_else(|| "build-plan.md (not created yet)".to_string());
    let mut bp_card = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(10.0)
        .padding(16.0)
        .radius(18.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(ui::section_label(p, "BUILD PLAN", None))
                .child(
                    text(bp_label)
                        .font(fs(10.5, 600.0))
                        .color(p.muted)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );

    if let Some(md) = s.build_plan_md.as_deref().filter(|m| !m.trim().is_empty()) {
        let preview: String = md.lines().take(60).collect::<Vec<_>>().join("\n");
        bp_card = bp_card.child(
            col()
                .w_full()
                .gap(6.0)
                .padding(14.0)
                .radius(14.0)
                .fill(p.cream)
                .child(
                    text(preview)
                        .font(fs(11.5, 500.0))
                        .color(p.ink_on_cream)
                        .wrap(),
                ),
        );
        if let Some(path) = s.build_plan_path.clone() {
            bp_card = bp_card.child(ui::ghost_button(
                p,
                "roadmap-open-bp",
                "Open in Context",
                move |s: &mut AppState| {
                    s.open_context_file(&path, true);
                },
            ));
        }
    } else {
        bp_card = bp_card.child(
            text("No build-plan.md yet. Run `forgeflow init` or `/architect` to create your living build plan.")
                .font(fs(11.5, 500.0))
                .color(p.muted)
                .wrap(),
        );
    }

    let mut ms_card = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(10.0)
        .padding(16.0)
        .radius(18.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .child(ui::section_label(
            p,
            "MILESTONES",
            Some(format!("{:02}", s.milestones.len())),
        ));

    if s.milestones.is_empty() {
        ms_card = ms_card.child(
            text("No milestones yet. Add one with `forgeflow track add \"Title\" --milestone \"Phase 1\"`.")
                .font(fs(11.5, 500.0))
                .color(p.muted)
                .wrap(),
        );
    } else {
        for (mi, m) in s.milestones.iter().enumerate() {
            let status_color = if m.total > 0 && m.done == m.total {
                p.mint
            } else if m.total > 0 && m.deferred == m.total {
                c(0xffd27a)
            } else {
                p.orange_light
            };
            let mut group = col()
                .key(format!("ms-{mi}"))
                .w_full()
                .gap(6.0)
                .padding(12.0)
                .radius(14.0)
                .fill(p.surface2)
                .border(1.0, p.line)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(8.0)
                        .child(
                            text(m.name.clone())
                                .font(fs(12.5, 700.0))
                                .color(p.ink)
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate(),
                        )
                        .child(
                            text(format!("{}/{}", m.done, m.total))
                                .font(fs(10.5, 700.0))
                                .color(status_color),
                        ),
                );
            for (ii, it) in m.items.iter().enumerate() {
                let done = it.phase.eq_ignore_ascii_case("done")
                    || it.status.eq_ignore_ascii_case("done");
                let id_clone = it.id.clone();
                let marker = if done { "✓" } else { "○" };
                group = group.child(
                    row()
                        .key(format!("ms-{mi}-{ii}"))
                        .w_full()
                        .px(8.0)
                        .py(6.0)
                        .gap(8.0)
                        .items_center()
                        .radius(9.0)
                        .hover(p.surface3)
                        .focusable(true)
                        .role("button")
                        .on_press(move |s: &mut AppState| {
                            s.selected_task = Some(id_clone.clone());
                        })
                        .child(
                            text(marker)
                                .font(fs(11.0, 800.0))
                                .color(if done { p.mint } else { p.muted }),
                        )
                        .child(
                            text(it.id.clone())
                                .font(fs(10.0, 700.0))
                                .color(p.faint),
                        )
                        .child(
                            text(it.title.clone())
                                .font(fs(11.2, 500.0))
                                .color(if done { p.muted } else { p.ink_soft })
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate(),
                        ),
                );
            }
            ms_card = ms_card.child(group);
        }
    }

    if let Some(pt) = s.progress_tracker_path.clone() {
        ms_card = ms_card.child(ui::ghost_button(
            p,
            "roadmap-open-pt",
            "Open progress-tracker.md",
            move |s: &mut AppState| {
                s.open_context_file(&pt, true);
            },
        ));
    }

    row()
        .w_full()
        .gap(14.0)
        .items_start()
        .child(bp_card)
        .child(ms_card)
}

/* ---------------------------------------------------------------- Context */

pub fn context(s: &AppState, p: &Palette) -> El {
    row()
        .key("context-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(14.0)
        .items_stretch()
        .child(file_rail(s, p))
        .child(paper(s, p))
        .child(context_side(s, p))
}

fn kind_meta(kind: &str) -> (&'static str, Color) {
    match kind.trim().to_ascii_lowercase().as_str() {
        "active" => ("Active", c(0xff9a3d)),
        "agents" => ("Agents", c(0x8fe3d1)),
        "build-plan" => ("Build Plan", c(0x8fe3d1)),
        "roadmap" => ("Roadmap", c(0x9fe08f)),
        "rules" => ("Rules", c(0xffd27a)),
        "design" => ("Design", c(0xb9a8ff)),
        "scope" => ("Scope", c(0xffb38a)),
        "readme" => ("Readme", c(0x8bc4ff)),
        "handoff" => ("Handoff", c(0xffd27a)),
        "plan" => ("Plan", c(0xffb2d2)),
        "spec" => ("Spec", c(0xffb2d2)),
        "doc" => ("Doc", c(0xb9a8ff)),
        _ => ("Context", c(0xcfc8bc)),
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        let kb = bytes as f64 / 1024.0;
        if kb < 10.0 {
            format!("{kb:.1} KB")
        } else {
            format!("{kb:.0} KB")
        }
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn mini_button(
    p: &Palette,
    key: String,
    label: &str,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .h(23.0)
        .px(7.0)
        .center()
        .radius(7.0)
        .fill(p.surface2)
        .border(1.0, p.line)
        .hover(p.surface3)
        .press_scale(0.97)
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(fs(9.2, 700.0))
                .color(p.ink_soft),
        )
}

fn mini_button_tx(
    p: &Palette,
    key: String,
    label: &str,
    on_press: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .h(23.0)
        .px(7.0)
        .center()
        .radius(7.0)
        .fill(p.surface2)
        .border(1.0, p.line)
        .hover(p.surface3)
        .press_scale(0.97)
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(fs(9.2, 700.0))
                .color(p.ink_soft),
        )
}

fn primary_button(
    p: &Palette,
    key: String,
    label: &str,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .h(26.0)
        .px(9.0)
        .center()
        .radius(8.0)
        .fill(p.orange_deep)
        .hover(p.orange)
        .press_scale(0.97)
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(fs(9.4, 800.0))
                .color(p.dark_ink),
        )
}

fn paper_chip_button(
    p: &Palette,
    key: String,
    label: &str,
    on_press: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .h(23.0)
        .px(7.0)
        .center()
        .radius(7.0)
        .fill(p.cream2)
        .border(1.0, p.cream_line)
        .hover(c(0xe6dac4))
        .press_scale(0.97)
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(fs(9.0, 700.0))
                .color(p.ink_on_cream),
        )
}

/* ------------------------------------------------------------ File rail */

fn file_rail(s: &AppState, p: &Palette) -> El {
    let files = s.filtered_context_files();
    let count_label = if s.has_file_filter() {
        format!("{} / {}", files.len(), s.context_files.len())
    } else {
        format!("{:02}", s.context_files.len())
    };
    let mut list = col().key("context-files").w_full().gap(2.0);
    if s.context_files.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(18.0)
                .px(8.0)
                .gap(5.0)
                .center()
                .child(
                    text("No context files yet")
                        .font(fs(10.5, 700.0))
                        .color(p.ink_soft),
                )
                .child(
                    text("Run forgeflow track sync or add AGENTS.md")
                        .font(fs(9.0, 500.0))
                        .color(p.faint)
                        .wrap()
                        .max_w(150.0)
                        .align(Align::Center),
                ),
        );
    } else if files.is_empty() {
        let query: String = s.file_search.text.trim().chars().take(28).collect();
        list = list.child(
            col().w_full().py(18.0).px(8.0).center().child(
                text(format!("No files match “{query}”"))
                    .font(fs(9.8, 600.0))
                    .color(p.faint)
                    .wrap()
                    .max_w(150.0)
                    .align(Align::Center),
            ),
        );
    } else {
        const GROUPS: &[(&str, &[&str])] = &[
            ("CORE", &["active", "agents", "scope", "readme", "handoff"]),
            ("BUILD & ROADMAP", &["build-plan", "roadmap"]),
            ("DESIGN & UI", &["design"]),
            ("RULES", &["rules"]),
            ("PLANS", &["plan", "spec"]),
            ("DOCS", &["doc"]),
        ];
        for (label, kinds) in GROUPS {
            let group_files: Vec<_> = files
                .iter()
                .filter(|f| kinds.contains(&f.kind.as_str()))
                .collect();
            if group_files.is_empty() {
                continue;
            }
            list = list.child(
                col()
                    .w_full()
                    .pt(6.0)
                    .pb(2.0)
                    .px(6.0)
                    .child(text(*label).font(fs(8.8, 800.0)).color(p.faint)),
            );
            for file in group_files {
                list = list.child(file_item(s, p, file));
            }
        }
    }

    col()
        .key("context-rail")
        .w(188.0)
        .h_full()
        .min_h(0.0)
        .gap(9.0)
        .padding(10.0)
        .radius(16.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .child(ui::section_label(p, "CONTEXT FILES", Some(count_label)))
        .child(
            row()
                .w_full()
                .h(30.0)
                .px(8.0)
                .center_y()
                .radius(8.0)
                .fill(p.surface2)
                .border(1.0, p.line)
                .child(
                    text_input(&s.file_search, fs(10.5, 500.0))
                        .key("file-search-input")
                        .single_line()
                        .label("Filter context files")
                        .placeholder("Filter files…", p.faint)
                        .color(p.ink)
                        .fill(Color::TRANSPARENT)
                        .h(26.0)
                        .padding(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .max_len(80)
                        .on_edit(|s: &mut AppState| &mut s.file_search),
                ),
        )
        .child(list.grow(1.0).min_h(0.0).scroll(ScrollSpec::default()))
}

fn file_item(s: &AppState, p: &Palette, file: &ContextFileInfo) -> El {
    let active = s.context_file.as_deref() == Some(file.path.as_str());
    let (_, kind_color) = kind_meta(&file.kind);
    let (open_notes, _) = s.comment_counts_for_file(&file.path);
    let parts: Vec<&str> = file.path.split('/').collect();
    let name = parts.last().copied().unwrap_or(file.path.as_str());
    let dir = if parts.len() > 1 {
        format!("{}/", parts[..parts.len() - 1].join("/"))
    } else {
        "./".to_string()
    };
    let path_click = file.path.clone();
    let mut item = row()
        .key(format!("file-{}", file.path))
        .w_full()
        .min_h(38.0)
        .px(6.0)
        .py(4.0)
        .gap(7.0)
        .items_center()
        .radius(10.0)
        .fill(if active {
            p.surface2
        } else {
            Color::TRANSPARENT
        })
        .border(
            1.0,
            if active {
                p.orange.alpha(0.40)
            } else {
                Color::TRANSPARENT
            },
        )
        .hover(if active {
            p.surface2
        } else {
            p.surface2.alpha(0.55)
        })
        .press_scale(0.985)
        .focusable(true)
        .role("button")
        .label(format!("Open context file {}", file.path))
        .on_press(move |s: &mut AppState| {
            s.open_context_file(&path_click, true);
        })
        .child(col().pt(4.0).child(ui::dot(kind_color, 7.0)))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(name.to_string())
                        .font(fs(10.2, 700.0))
                        .color(if active { p.ink } else { p.ink_soft })
                        .truncate(),
                )
                .child(
                    text(format!("{} · {} L", dir, file.lines))
                        .font(fs(8.2, 500.0).mono())
                        .color(p.faint)
                        .truncate(),
                ),
        );
    if open_notes > 0 {
        item = item.child(
            row()
                .h(17.0)
                .px(5.0)
                .center()
                .radius(999.0)
                .fill(p.orange.alpha(0.20))
                .child(
                    text(open_notes.to_string())
                        .font(fs(8.5, 800.0))
                        .color(p.orange_light),
                ),
        );
    }
    item
}

/* ------------------------------------------------------------------ Paper */

fn paper(s: &AppState, p: &Palette) -> El {
    let strong = p.ink_on_cream;
    let mut sheet = col()
        .key("context-paper")
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .radius(20.0)
        .padding(20.0)
        .fill(p.cream)
        .border(1.0, p.cream_line)
        .box_shadow(theme::shadow(p, 16.0, 40.0, 0.45));

    let selected = s
        .context_file
        .as_deref()
        .and_then(|path| s.context_files.iter().find(|f| f.path == path));
    let Some(info) = selected else {
        sheet = sheet.child(empty_paper(p));
        return sheet;
    };

    let (kind_label, kind_color) = kind_meta(&info.kind);
    let meta = format!(
        "{} lines · {}{}",
        info.lines,
        format_bytes(info.bytes),
        if info.truncated {
            " · truncated for display"
        } else {
            ""
        }
    );
    let copy_path = info.path.clone();
    let copy_file = s
        .context_content
        .as_ref()
        .map(|file| file.content.clone())
        .unwrap_or_default();
    let (open_notes, total_notes) = s.comment_counts_for_file(&info.path);

    let mut top = row()
        .w_full()
        .gap(7.0)
        .items_center()
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .gap(7.0)
                .items_center()
                .child(
                    row()
                        .h(20.0)
                        .px(7.0)
                        .center()
                        .radius(999.0)
                        .fill(kind_color.alpha(0.24))
                        .child(
                            text(kind_label)
                                .font(ui::label_style(8.2, 800.0))
                                .color(c(0x5b3b18)),
                        ),
                )
                .child(
                    text(info.path.clone())
                        .font(fs(10.2, 700.0).mono())
                        .color(strong)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        )
        .child(paper_chip_button(
            p,
            "ctx-copy-path".to_string(),
            "Copy path",
            move |_, tx| tx.copy(copy_path.clone()),
        ));
    if !copy_file.trim().is_empty() {
        top = top.child(paper_chip_button(
            p,
            "ctx-copy-file".to_string(),
            "Copy file",
            move |_, tx| tx.copy(copy_file.clone()),
        ));
    }

    let inbox_note = if total_notes == 0 {
        "No inbox notes on this file yet".to_string()
    } else {
        format!(
            "{open_notes} open · {total_notes} inbox note{}",
            if total_notes == 1 { "" } else { "s" }
        )
    };
    let header = col()
        .w_full()
        .gap(7.0)
        .pb(10.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.cream_line)
        .border_layout()
        .child(top)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .gap(8.0)
                .child(text(meta).font(fs(9.2, 500.0)).color(p.cream_muted))
                .child(text(inbox_note).font(fs(9.2, 600.0)).color(p.cream_muted)),
        );
    sheet = sheet.child(header);

    // Always reserve this hint row so highlighting text never reflows the paper under the
    // pointer. The composer floats in at the bottom of the viewport (sticky) only while a quote
    // is held, so the document underneath stays still during a drag-selection.
    sheet = sheet.child(
        row()
            .w_full()
            .h(26.0)
            .gap(6.0)
            .items_center()
            .pt(8.0)
            .child(ui::dot(p.orange_deep.alpha(0.85), 5.0))
            .child(
                text(if s.quote.is_empty() {
                    "Highlight any passage below to comment on it for the agent inbox."
                } else {
                    "Highlight another passage to replace the quote below."
                })
                .font(fs(9.6, 500.0))
                .color(p.cream_muted),
            ),
    );

    let body = s
        .context_content
        .as_ref()
        .map(|file| file.markdown().to_string());
    match body {
        Some(content) if !content.trim().is_empty() => {
            let doc = col()
                .key("context-doc")
                .w_full()
                .selection_group(true)
                .on_selection_change(
                    |s: &mut AppState, change: &rune::SelectionChange, _tx: &mut rune::Tx| {
                        if let Some(selection) = change.selection() {
                            let text = selection.text().trim();
                            if !text.is_empty() {
                                s.set_quote(text);
                            }
                        }
                    },
                )
                .child(markdown_lines(p, &content));
            sheet = sheet.child(doc);
        }
        Some(_) => {
            sheet = sheet.child(
                col().w_full().py(42.0).center().child(
                    text("This context file is currently empty.")
                        .font(fs(12.0, 600.0))
                        .color(p.cream_muted),
                ),
            );
        }
        None => {
            sheet = sheet.child(
                col()
                    .w_full()
                    .py(40.0)
                    .gap(6.0)
                    .center()
                    .child(
                        text("Could not read this context file")
                            .font(fs(14.0, 800.0))
                            .color(strong),
                    )
                    .child(
                        text("It may have been moved or removed. Refresh the workspace or pick another file.")
                            .font(fs(11.0, 500.0))
                            .color(p.cream_muted)
                            .wrap()
                            .max_w(360.0)
                            .align(Align::Center),
                    ),
            );
        }
    }
    if !s.quote.is_empty() {
        sheet = sheet.child(composer(s, p));
    }
    sheet
}

fn empty_paper(p: &Palette) -> El {
    col()
        .w_full()
        .py(70.0)
        .gap(8.0)
        .center()
        .child(
            text("No context files found yet")
                .font(fs(18.0, 800.0))
                .color(p.ink_on_cream),
        )
        .child(
            text("Run forgeflow track sync in this repo to generate ACTIVE.md and the rolling context window, or add AGENTS.md.")
                .font(fs(11.5, 500.0))
                .color(p.cream_muted)
                .wrap()
                .max_w(380.0)
                .align(Align::Center),
        )
        .child(ui::command_pill(p, "forgeflow track sync", p.orange_light))
}

fn composer(s: &AppState, p: &Palette) -> El {
    let strong = p.ink_on_cream;
    let quote_chars = s.quote.chars().count();
    let preview: String = s.quote.chars().take(420).collect();
    let preview = if quote_chars > 420 {
        format!("“{preview}…”")
    } else {
        format!("“{preview}”")
    };
    let mut box_el = col()
        .key("comment-composer")
        .w_full()
        .mt(14.0)
        .gap(8.0)
        .padding(12.0)
        .radius(14.0)
        .fill(c(0xfbf7ef))
        .border(1.0, p.orange.alpha(0.65))
        .box_shadow(theme::shadow(p, 10.0, 26.0, 0.55))
        .sticky_bottom(14.0)
        .on_escape(|s: &mut AppState, _| s.clear_quote())
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(ui::eyebrow(p, "COMMENT ON SELECTION", p.orange_deep))
                .child(
                    row()
                        .key("quote-clear")
                        .role("button")
                        .label("Clear highlighted passage")
                        .focusable(true)
                        .h(22.0)
                        .px(7.0)
                        .center()
                        .radius(6.0)
                        .fill(Color::TRANSPARENT)
                        .hover(p.cream2)
                        .press_scale(0.97)
                        .on_press(|s: &mut AppState| s.clear_quote())
                        .child(text("Clear").font(fs(9.0, 700.0)).color(p.cream_muted)),
                ),
        )
        .child(
            col()
                .w_full()
                .padding(8.0)
                .radius(9.0)
                .fill(p.cream2)
                .child(
                    text(preview)
                        .font(fs(10.0, 500.0))
                        .color(p.cream_muted)
                        .wrap()
                        .max_lines(4),
                ),
        );
    if quote_chars > forgeflow_core::context::CONTEXT_QUOTE_MAX_CHARS {
        let max = forgeflow_core::context::CONTEXT_QUOTE_MAX_CHARS;
        box_el = box_el.child(
            text(format!(
                "Highlight is {quote_chars} characters — select at most {max} characters."
            ))
            .font(fs(9.2, 600.0))
            .color(p.red)
            .wrap(),
        );
    }
    let field = text_input(&s.comment_body, fs(11.0, 500.0))
        .key("comment-body-input")
        .label("Comment for agents")
        .placeholder(
            "Ask an agent about this passage, or leave a note for the backlog…",
            p.cream_muted,
        )
        .color(strong)
        .fill(Color::srgb(0xffffff))
        .border(1.0, p.cream_line)
        .radius(9.0)
        .padding(8.0)
        .max_len(8000)
        .return_inserts_newline(true)
        .on_edit(|s: &mut AppState| &mut s.comment_body)
        .on_submit(|s: &mut AppState, _tx| s.submit_comment());
    let author = text_input(&s.comment_author, fs(10.0, 500.0))
        .key("comment-author-input")
        .single_line()
        .label("Your name")
        .placeholder("Your name (optional)", p.cream_muted)
        .color(strong)
        .fill(Color::srgb(0xffffff))
        .border(1.0, p.cream_line)
        .radius(8.0)
        .px(8.0)
        .h(28.0)
        .w(146.0)
        .max_len(60)
        .on_edit(|s: &mut AppState| &mut s.comment_author);
    box_el.child(rune::auto_grow(field, 2, 5)).child(
        row()
            .w_full()
            .gap(7.0)
            .items_center()
            .child(author)
            .child(
                text("⌘/Ctrl+Enter sends")
                    .font(fs(8.6, 500.0))
                    .color(p.cream_muted),
            )
            .child(el().grow(1.0).h(1.0).fill(Color::TRANSPARENT))
            .child(primary_button(
                p,
                "comment-submit".to_string(),
                "Send to agent inbox",
                |s: &mut AppState| s.submit_comment(),
            )),
    )
}

fn markdown_lines(p: &Palette, source: &str) -> El {
    let strong = p.ink_on_cream;
    let code_bg = Color::srgb(0x211a12).alpha(0.09);
    let mut body = col().w_full().gap(5.0).pt(7.0);
    let mut in_code = false;

    for raw in source.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            body = body.child(
                col()
                    .w_full()
                    .padding(8.0)
                    .radius(8.0)
                    .fill(p.cream2)
                    .child(
                        text(line.to_string())
                            .font(fs(10.0, 500.0).mono())
                            .color(strong)
                            .wrap()
                            .selectable(true),
                    ),
            );
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            body = body.child(
                text(rest.to_string())
                    .font(TextStyle::new(21.0, 800.0).tracking(-0.2))
                    .color(strong)
                    .wrap()
                    .pb(2.0)
                    .selectable(true),
            );
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            body = body.child(
                row()
                    .w_full()
                    .items_center()
                    .gap(7.0)
                    .pt(8.0)
                    .pb(1.0)
                    .child(el().size(3.0, 13.0).radius(1.5).fill(p.orange_deep))
                    .child(
                        text(rest.to_string())
                            .font(ui::label_style(9.5, 800.0))
                            .color(c(0x8a5a2a))
                            .selectable(true),
                    ),
            );
        } else if let Some(rest) = trimmed.strip_prefix("### ") {
            body = body.child(
                text(rest.to_string())
                    .font(fs(12.5, 800.0))
                    .color(strong)
                    .wrap()
                    .pt(4.0)
                    .selectable(true),
            );
        } else if let Some(rest) = trimmed.strip_prefix("> ") {
            body = body.child(
                row()
                    .w_full()
                    .gap(7.0)
                    .items_start()
                    .child(
                        el().w(2.0)
                            .h(14.0)
                            .radius(1.0)
                            .fill(p.orange.alpha(0.65))
                            .mt(2.0),
                    )
                    .child(
                        ui::inline_md(p, rest, 10.5, p.cream_muted, p.cream_muted, code_bg)
                            .grow(1.0)
                            .min_w(0.0)
                            .selectable(true),
                    ),
            );
        } else if let Some(rest) = trimmed.strip_prefix("- [ ] ") {
            body = body.child(check_line(p, rest, false, code_bg));
        } else if let Some(rest) = trimmed
            .strip_prefix("- [x] ")
            .or_else(|| trimmed.strip_prefix("- [X] "))
        {
            body = body.child(check_line(p, rest, true, code_bg));
        } else if let Some(rest) = trimmed.strip_prefix("- ") {
            body = body.child(
                row()
                    .w_full()
                    .gap(7.0)
                    .items_start()
                    .child(col().pt(6.0).child(ui::dot(p.orange_deep.alpha(0.75), 5.0)))
                    .child(
                        ui::inline_md(p, rest, 12.0, strong, strong, code_bg)
                            .grow(1.0)
                            .min_w(0.0)
                            .selectable(true),
                    ),
            );
        } else if trimmed.starts_with('|') {
            let is_separator = trimmed
                .chars()
                .all(|ch| matches!(ch, '|' | '-' | ':' | ' '));
            if !is_separator {
                body = body.child(
                    text(line.to_string())
                        .font(fs(9.5, 500.0).mono())
                        .color(p.cream_muted)
                        .wrap()
                        .selectable(true),
                );
            }
        } else {
            body = body.child(
                ui::inline_md(p, trimmed, 12.0, strong, strong, code_bg)
                    .w_full()
                    .selectable(true),
            );
        }
    }
    body
}

fn check_line(p: &Palette, rest: &str, checked: bool, code_bg: Color) -> El {
    let strong = p.ink_on_cream;
    row()
        .w_full()
        .gap(8.0)
        .items_start()
        .child(
            el().size(14.0, 14.0)
                .radius(4.0)
                .mt(2.0)
                .border(
                    1.2,
                    if checked {
                        p.orange_deep
                    } else {
                        Color::srgb(0x211a12).alpha(0.28)
                    },
                )
                .fill(if checked {
                    p.orange_deep
                } else {
                    Color::TRANSPARENT
                })
                .center()
                .child(if checked {
                    text("✓").font(fs(9.0, 800.0)).color(p.cream)
                } else {
                    el()
                }),
        )
        .child(
            ui::inline_md(p, rest, 12.0, strong, strong, code_bg)
                .grow(1.0)
                .min_w(0.0)
                .selectable(true),
        )
}

/* -------------------------------------------------------------------- Side */

fn context_side(s: &AppState, p: &Palette) -> El {
    col()
        .key("context-side")
        .w(268.0)
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(12.0)
        .items_start()
        .child(budget_card(s, p))
        .child(selected_file_card(s, p))
        .child(inbox_card(s, p))
}

fn budget_card(s: &AppState, p: &Palette) -> El {
    let budget = s.agents_md_budget.max(1);
    let lines = s.agents_md_lines;
    let ratio = lines as f32 / budget as f32;
    let over = ratio > 1.0;
    let budget_color = if over { p.red } else { p.lilac };

    col()
        .w_full()
        .padding(13.0)
        .gap(7.0)
        .radius(16.0)
        .fill(c(0x191628))
        .border(1.0, p.lilac.alpha(0.20))
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(ui::eyebrow(p, "CONTEXT BUDGET", p.lilac.alpha(0.88)))
                .child(
                    text(format!("{}%", (ratio * 100.0).round() as i64))
                        .font(fs(9.5, 700.0).mono())
                        .color(budget_color),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .items_end()
                .child(text("AGENTS.md").font(fs(13.0, 700.0)).color(p.ink))
                .child(
                    row()
                        .items_end()
                        .gap(3.0)
                        .child(
                            text(lines.to_string())
                                .font(fs(20.0, 800.0))
                                .color(budget_color),
                        )
                        .child(
                            text(format!("/ {budget} L"))
                                .font(fs(9.5, 600.0))
                                .color(p.muted)
                                .pb(3.0),
                        ),
                ),
        )
        .child(ui::meter(p, ratio, budget_color, 5.0))
        .child(
            text(if over {
                "Over budget — trim repeated instructions into linked docs."
            } else {
                "Healthy headroom for the next agent turn."
            })
            .font(fs(9.5, 500.0))
            .color(if over { p.red } else { p.muted })
            .wrap()
            .max_lines(2),
        )
}

fn meta_row(p: &Palette, label: &str, value: String) -> El {
    row()
        .w_full()
        .justify_between()
        .items_center()
        .gap(8.0)
        .child(text(label.to_string()).font(fs(9.6, 500.0)).color(p.muted))
        .child(
            text(value)
                .font(fs(9.6, 600.0))
                .color(p.ink_soft)
                .truncate(),
        )
}

fn selected_file_card(s: &AppState, p: &Palette) -> El {
    let info = s
        .context_file
        .as_deref()
        .and_then(|path| s.context_files.iter().find(|f| f.path == path));
    let mut card = col()
        .key("selected-file-card")
        .w_full()
        .padding(13.0)
        .gap(7.0)
        .radius(16.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .child(ui::section_label(p, "SELECTED FILE", None));
    if let Some(info) = info {
        let (kind_label, kind_color) = kind_meta(&info.kind);
        let (open_notes, total_notes) = s.comment_counts_for_file(&info.path);
        let tracked = s.tracked_items_for_file(&info.path);
        let contents = format!(
            "{} lines · {}{}",
            info.lines,
            format_bytes(info.bytes),
            if info.truncated { " (truncated)" } else { "" }
        );
        card = card
            .child(
                row()
                    .w_full()
                    .gap(7.0)
                    .items_center()
                    .child(
                        row()
                            .h(20.0)
                            .px(7.0)
                            .center()
                            .radius(999.0)
                            .fill(kind_color.alpha(0.16))
                            .child(
                                text(kind_label)
                                    .font(ui::label_style(8.2, 800.0))
                                    .color(kind_color),
                            ),
                    )
                    .child(
                        text(info.title.clone())
                            .font(fs(11.2, 700.0))
                            .color(p.ink)
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    ),
            )
            .child(
                text(info.path.clone())
                    .font(fs(8.8, 600.0).mono())
                    .color(p.muted)
                    .truncate(),
            )
            .child(ui::divider(p))
            .child(meta_row(p, "Contents", contents))
            .child(meta_row(
                p,
                "Inbox notes",
                format!("{open_notes} open · {total_notes} total"),
            ))
            .child(meta_row(p, "Tracked tasks", tracked.to_string()))
            .child(meta_row(p, "Updated", format_stamp(&s.refreshed_at)));
    } else {
        card = card.child(
            text("No context file selected.")
                .font(fs(10.0, 500.0))
                .color(p.faint),
        );
    }
    card
}

fn inbox_card(s: &AppState, p: &Palette) -> El {
    let open = s.open_comment_count();
    let total = s.comments.len();
    let mut card = col()
        .key("inbox-card")
        .w_full()
        .padding(13.0)
        .gap(8.0)
        .radius(16.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(ui::eyebrow(p, "AGENT INBOX", p.orange_light))
                .child(
                    text(format!("{open} open · {total} total"))
                        .font(fs(8.8, 700.0).mono())
                        .color(p.faint),
                ),
        );

    let mut filters = row()
        .w_full()
        .h(28.0)
        .padding(2.0)
        .gap(2.0)
        .radius(9.0)
        .fill(p.surface2)
        .border(1.0, p.line);
    for filter in [
        CommentFilter::All,
        CommentFilter::Open,
        CommentFilter::Resolved,
    ] {
        let active = s.comment_filter == filter;
        filters = filters.child(
            row()
                .key(format!("inbox-filter-{}", filter.key()))
                .grow(1.0)
                .h(24.0)
                .center()
                .radius(7.0)
                .fill(if active {
                    p.surface3
                } else {
                    Color::TRANSPARENT
                })
                .hover(if active {
                    p.surface3
                } else {
                    p.surface.alpha(0.65)
                })
                .focusable(true)
                .role("button")
                .label(format!("Show {} comments", filter.label().to_lowercase()))
                .on_press(move |s: &mut AppState| s.comment_filter = filter)
                .child(
                    text(filter.label())
                        .font(fs(9.4, if active { 800.0 } else { 600.0 }))
                        .color(if active { p.ink } else { p.muted }),
                ),
        );
    }
    card = card.child(filters);

    let comments: Vec<AgentComment> = s.filtered_comments().into_iter().cloned().collect();
    let mut list = col().key("inbox-list").w_full().gap(8.0);
    if comments.is_empty() {
        let message = if s.comments.is_empty() {
            "No comments yet. Highlight any passage in a context file to leave a note for agents."
        } else {
            "No comments match this filter."
        };
        list = list.child(
            col()
                .w_full()
                .py(16.0)
                .px(10.0)
                .center()
                .radius(12.0)
                .border(1.0, p.line)
                .border_dash(4.0, 4.0)
                .child(
                    text(message)
                        .font(fs(9.8, 500.0))
                        .color(p.faint)
                        .wrap()
                        .max_w(206.0)
                        .align(Align::Center),
                ),
        );
    } else {
        for comment in &comments {
            list = list.child(comment_card(s, p, comment));
        }
    }
    card.child(list.max_h(404.0).scroll(ScrollSpec::default()))
}

fn comment_card(s: &AppState, p: &Palette, comment: &AgentComment) -> El {
    let open = comment.status == "open";
    let status_color = if open { p.orange_light } else { p.mint };
    let next_label = if open { "Mark resolved" } else { "Reopen" };
    let prompt = s
        .copy_prompt(&comment.id)
        .unwrap_or_else(|| comment_prompt(comment));
    let id_copy = comment.id.clone();
    let id_reply = comment.id.clone();
    let id_status = comment.id.clone();
    let file_click = comment.file.clone();

    let mut card = col()
        .key(format!("comment-{}", comment.id))
        .w_full()
        .padding(10.0)
        .gap(7.0)
        .radius(12.0)
        .fill(if open { p.surface2 } else { p.surface })
        .border(1.0, if open { p.orange.alpha(0.28) } else { p.line })
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    text(comment.id.clone())
                        .font(fs(9.0, 800.0).mono())
                        .color(p.ink),
                )
                .child(
                    row()
                        .h(17.0)
                        .px(5.0)
                        .center()
                        .radius(999.0)
                        .fill(if open {
                            p.orange.alpha(0.18)
                        } else {
                            p.mint.alpha(0.14)
                        })
                        .child(
                            text(if open { "Open" } else { "Resolved" })
                                .font(fs(8.2, 800.0))
                                .color(status_color),
                        ),
                )
                .child(el().grow(1.0).h(1.0).fill(Color::TRANSPARENT))
                .child(
                    text(format_short(&comment.updated_at))
                        .font(fs(8.2, 600.0).mono())
                        .color(p.faint),
                ),
        )
        .child(
            row()
                .key(format!("comment-file-{}", comment.id))
                .w_full()
                .h(22.0)
                .px(5.0)
                .gap(5.0)
                .center_y()
                .radius(6.0)
                .fill(p.surface)
                .hover(p.surface3)
                .press_scale(0.985)
                .focusable(true)
                .role("button")
                .label(format!("Open context file {}", comment.file))
                .on_press(move |s: &mut AppState| {
                    s.open_context_file(&file_click, true);
                })
                .child(
                    text("FILE")
                        .font(ui::label_style(7.6, 800.0))
                        .color(p.faint),
                )
                .child(
                    text(comment.file.clone())
                        .font(fs(8.8, 600.0).mono())
                        .color(p.sky)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(7.0)
                .items_start()
                .child(
                    el().w(2.0)
                        .h(15.0)
                        .radius(1.0)
                        .fill(p.orange.alpha(0.65))
                        .mt(2.0),
                )
                .child(
                    text(comment.quote.clone())
                        .font(fs(9.4, 500.0))
                        .color(p.muted)
                        .wrap()
                        .max_lines(4)
                        .grow(1.0)
                        .min_w(0.0),
                ),
        )
        .child(
            text(comment.body.clone())
                .font(fs(10.6, 500.0))
                .color(p.ink_soft)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(5.0)
                .child(ui::avatar(p, &comment.author, 16.0))
                .child(
                    text(comment.author.clone())
                        .font(fs(9.4, 700.0))
                        .color(p.ink_soft),
                ),
        );

    if !comment.replies.is_empty() {
        let mut replies = col().w_full().gap(6.0).pl(8.0);
        for reply in &comment.replies {
            replies = replies.child(
                col()
                    .w_full()
                    .gap(2.0)
                    .child(
                        row()
                            .items_center()
                            .gap(5.0)
                            .child(ui::avatar(p, &reply.author, 14.0))
                            .child(
                                text(reply.author.clone())
                                    .font(fs(9.0, 700.0))
                                    .color(p.mint),
                            )
                            .child(
                                text(format_short(&reply.created_at))
                                    .font(fs(8.0, 600.0).mono())
                                    .color(p.faint),
                            ),
                    )
                    .child(
                        text(reply.body.clone())
                            .font(fs(9.8, 500.0))
                            .color(p.ink_soft)
                            .wrap(),
                    ),
            );
        }
        card = card.child(replies);
    }

    let mut actions = row()
        .w_full()
        .gap(5.0)
        .items_center()
        .child(mini_button_tx(
            p,
            format!("comment-copy-{id_copy}"),
            "Copy for agent",
            move |_, tx| tx.copy(prompt.clone()),
        ))
        .child(mini_button(
            p,
            format!("comment-reply-{id_reply}"),
            "Reply",
            move |s: &mut AppState| s.begin_reply(&id_reply),
        ))
        .child(mini_button(
            p,
            format!("comment-status-{id_status}"),
            next_label,
            move |s: &mut AppState| s.toggle_comment_status(&id_status),
        ));
    if s.reply_target.as_deref() == Some(comment.id.as_str()) {
        actions = actions.child(el());
    }
    card = card.child(actions);

    if s.reply_target.as_deref() == Some(comment.id.as_str()) {
        let field = text_input(&s.reply_body, fs(10.0, 500.0))
            .key("reply-body-input")
            .label("Reply to this comment")
            .placeholder("Reply to this comment for the backlog…", p.faint)
            .color(p.ink)
            .fill(p.surface)
            .border(1.0, p.line_strong)
            .radius(8.0)
            .padding(7.0)
            .max_len(8000)
            .return_inserts_newline(true)
            .on_edit(|s: &mut AppState| &mut s.reply_body)
            .on_submit(|s: &mut AppState, _tx| s.submit_reply());
        let author = text_input(&s.reply_author, fs(9.2, 500.0))
            .key("reply-author-input")
            .single_line()
            .label("Your name")
            .placeholder("Your name (optional)", p.faint)
            .color(p.ink)
            .fill(p.surface)
            .border(1.0, p.line_strong)
            .radius(8.0)
            .px(7.0)
            .h(26.0)
            .w(112.0)
            .max_len(60)
            .on_edit(|s: &mut AppState| &mut s.reply_author);
        card = card.child(
            col()
                .w_full()
                .gap(6.0)
                .pt(2.0)
                .on_escape(|s: &mut AppState, _| s.cancel_reply())
                .child(rune::auto_grow(field, 2, 4))
                .child(
                    row()
                        .w_full()
                        .gap(5.0)
                        .items_center()
                        .child(author)
                        .child(el().grow(1.0).h(1.0).fill(Color::TRANSPARENT))
                        .child(mini_button(
                            p,
                            "reply-cancel".to_string(),
                            "Cancel",
                            |s: &mut AppState| s.cancel_reply(),
                        ))
                        .child(primary_button(
                            p,
                            "reply-send".to_string(),
                            "Send reply",
                            |s: &mut AppState| s.submit_reply(),
                        )),
                ),
        );
    }
    card
}

/* ------------------------------------------------------ Plan & Tracker Modal */

pub fn plan_dialog(s: &AppState, active_tab: PlanDialogTab, p: &Palette) -> El {
    let mut tab_bar = row()
        .gap(4.0)
        .padding(3.0)
        .radius(999.0)
        .fill(p.surface2)
        .border(1.0, p.line);
    for (tab, label) in [
        (PlanDialogTab::BuildPlan, "Build Plan"),
        (PlanDialogTab::ProgressTracker, "Progress Tracker"),
    ] {
        let active = active_tab == tab;
        tab_bar = tab_bar.child(
            row()
                .key(format!("plan-tab-{label}"))
                .h(28.0)
                .px(12.0)
                .center()
                .radius(999.0)
                .fill(if active {
                    p.orange
                } else {
                    Color::TRANSPARENT
                })
                .focusable(true)
                .role("tab")
                .on_press(move |s: &mut AppState| s.plan_dialog = Some(tab))
                .child(
                    text(label)
                        .font(fs(11.5, 700.0))
                        .color(if active { p.dark_ink } else { p.ink_soft }),
                ),
        );
    }

    let body = match active_tab {
        PlanDialogTab::BuildPlan => {
            if let Some(md) = s.build_plan_md.as_deref().filter(|m| !m.trim().is_empty()) {
                col()
                    .w_full()
                    .gap(8.0)
                    .padding(18.0)
                    .radius(14.0)
                    .fill(p.cream)
                    .child(text(md.to_string()).font(fs(12.0, 500.0)).color(p.ink_on_cream).wrap())
            } else {
                col()
                    .w_full()
                    .padding(18.0)
                    .radius(14.0)
                    .fill(p.surface2)
                    .child(
                        text("No build-plan.md yet. Run `forgeflow init` or `/architect` to create your living build plan.")
                            .font(fs(12.0, 500.0))
                            .color(p.muted)
                            .wrap(),
                    )
            }
        }
        PlanDialogTab::ProgressTracker => {
            let mut list = col().w_full().gap(10.0);
            if s.milestones.is_empty() {
                list = list.child(
                    text("No milestones yet. Add one with `forgeflow track add \"Title\" --milestone \"Phase 1\"`.")
                        .font(fs(12.0, 500.0))
                        .color(p.muted)
                        .wrap(),
                );
            } else {
                for (mi, m) in s.milestones.iter().enumerate() {
                    let badge_color = if m.total > 0 && m.done == m.total {
                        p.mint
                    } else if m.total > 0 && m.deferred == m.total {
                        c(0xffd27a)
                    } else {
                        p.orange_light
                    };
                    let mut card = col()
                        .key(format!("dlg-ms-{mi}"))
                        .w_full()
                        .gap(6.0)
                        .padding(12.0)
                        .radius(12.0)
                        .fill(p.surface2)
                        .border(1.0, p.line)
                        .child(
                            row()
                                .w_full()
                                .items_center()
                                .gap(8.0)
                                .child(
                                    text(m.name.clone())
                                        .font(fs(12.5, 700.0))
                                        .color(p.ink)
                                        .grow(1.0)
                                        .min_w(0.0),
                                )
                                .child(
                                    text(format!("{}/{}", m.done, m.total))
                                        .font(fs(11.0, 700.0))
                                        .color(badge_color),
                                ),
                        );
                    for (ii, it) in m.items.iter().enumerate() {
                        let done = it.phase.eq_ignore_ascii_case("done")
                            || it.status.eq_ignore_ascii_case("done");
                        card = card.child(
                            row()
                                .key(format!("dlg-ms-{mi}-{ii}"))
                                .w_full()
                                .gap(8.0)
                                .items_center()
                                .child(
                                    text(if done { "✓" } else { "○" })
                                        .font(fs(11.0, 800.0))
                                        .color(if done { p.mint } else { p.muted }),
                                )
                                .child(text(it.id.clone()).font(fs(10.0, 700.0)).color(p.faint))
                                .child(
                                    text(it.title.clone())
                                        .font(fs(11.5, 500.0))
                                        .color(if done { p.muted } else { p.ink_soft })
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .wrap(),
                                ),
                        );
                    }
                    list = list.child(card);
                }
            }
            list
        }
    };

    let open_path = match active_tab {
        PlanDialogTab::BuildPlan => s.build_plan_path.clone(),
        PlanDialogTab::ProgressTracker => s.progress_tracker_path.clone(),
    };
    let mut foot = row().w_full().items_center().gap(8.0).child(spacer());
    if let Some(path) = open_path {
        foot = foot.child(ui::ghost_button(
            p,
            "plan-dialog-open-context",
            "Open full file in Context",
            move |s: &mut AppState| {
                s.plan_dialog = None;
                s.open_context_file(&path, true);
            },
        ));
    }
    foot = foot.child(ui::ghost_button(
        p,
        "plan-dialog-close",
        "Close",
        |s: &mut AppState| s.plan_dialog = None,
    ));

    col()
        .key("plan-dialog")
        .pin(Some(48.0), Some(72.0), Some(48.0), Some(72.0))
        .padding(20.0)
        .gap(14.0)
        .radius(22.0)
        .fill(p.surface)
        .border(1.0, p.line_strong)
        .box_shadow(theme::shadow(p, 24.0, 64.0, 0.72))
        .child(
            row()
                .w_full()
                .items_center()
                .gap(12.0)
                .child(tab_bar)
                .child(spacer())
                .child(view::close_button(p, |s: &mut AppState| {
                    s.plan_dialog = None;
                })),
        )
        .child(body.grow(1.0).min_h(0.0).scroll(ScrollSpec::default()))
        .child(foot)
}

/* ----------------------------------------------------------------- Drawer */

pub fn drawer(s: &AppState, item: &TrackerEvent, p: &Palette) -> El {
    let st = theme::status_style(p, &item.status);
    let ph = theme::phase_meta(p, &item.phase);
    let agent = if item.agent.trim().is_empty() {
        "unassigned".to_string()
    } else {
        item.agent.clone()
    };

    let mut d = col()
        .key("task-drawer")
        .pin(None, Some(0.0), Some(0.0), Some(0.0))
        .w(356.0)
        .fill(p.surface)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.line_strong)
        .border_layout()
        .px(18.0)
        .pt(16.0)
        .pb(18.0)
        .gap(11.0)
        .scroll(ScrollSpec::default())
        .on_press(|_: &mut AppState| {})
        .on_escape(|s: &mut AppState, _| s.selected_task = None)
        .box_shadow(rune::Shadow {
            x: -14.0,
            y: 0.0,
            blur: 44.0,
            spread: 0.0,
            color: Color::BLACK.alpha(0.5),
            inset: false,
        })
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(ui::eyebrow(p, "TASK DETAIL", p.muted))
                .child(view::close_button(p, |s: &mut AppState| {
                    s.selected_task = None
                })),
        )
        .child(
            row()
                .gap(7.0)
                .items_center()
                .child(
                    text(item.id.clone())
                        .font(fs(10.5, 600.0).mono())
                        .color(p.faint),
                )
                .child(el().grow(1.0).h(1.0).fill(p.line))
                .child(
                    text(ph.label.to_lowercase())
                        .font(fs(9.5, 600.0))
                        .color(ph.color),
                ),
        )
        .child(
            text(item.title.clone())
                .font(TextStyle::new(20.0, 800.0).tracking(-0.2))
                .color(p.ink)
                .wrap(),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .flex_wrap()
                .child(ui::phase_chip(p, &item.phase))
                .child(ui::status_chip(p, &item.status, false))
                .child(ui::agent_pill(p, &agent)),
        )
        .child(ui::divider(p))
        .child(ui::eyebrow(p, "NOTES", p.faint));

    if let Some(notes) = item.notes.as_deref().filter(|n| !n.trim().is_empty()) {
        d = d.child(
            col()
                .w_full()
                .padding(11.0)
                .radius(12.0)
                .fill(p.surface2)
                .border(1.0, p.line)
                .child(
                    text(notes.to_string())
                        .font(fs(11.5, 500.0).lh(17.5))
                        .color(p.ink_soft)
                        .wrap(),
                ),
        );
    } else {
        d = d.child(
            text("No notes attached to this task.")
                .font(fs(11.0, 500.0))
                .color(p.muted),
        );
    }

    d = d.child(ui::eyebrow(p, "SPEC", p.faint));
    if let Some(spec) = item.spec_path.as_deref().filter(|s| !s.trim().is_empty()) {
        d = d.child(
            row()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .items_start()
                .radius(11.0)
                .fill(c(0x111a24))
                .border(1.0, p.sky.alpha(0.18))
                .child(col().pt(4.0).child(ui::dot(p.sky, 6.0)))
                .child(
                    text(spec.to_string())
                        .font(fs(10.0, 500.0).mono())
                        .color(p.sky)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                ),
        );
    } else {
        d = d.child(
            text("No spec path linked.")
                .font(fs(11.0, 500.0))
                .color(p.muted),
        );
    }

    d = d
        .child(ui::eyebrow(p, "DETAILS", p.faint))
        .child(detail_row(p, "Status", st.label))
        .child(detail_row(p, "Phase", ph.label))
        .child(detail_row(p, "Agent", &agent))
        .child(detail_row(p, "Updated", &format_stamp(&item.updated_at)))
        .child(detail_row(p, "Tracker ID", &item.id))
        .child(detail_row(p, "Source", ".workflow/tracker.jsonl"))
        .child(
            row()
                .gap(5.0)
                .items_center()
                .pt(2.0)
                .child(ui::kbd(p, "Esc"))
                .child(
                    text("closes detail · click another card to switch")
                        .font(fs(9.5, 500.0))
                        .color(p.faint),
                ),
        );
    let _ = s;
    d
}

fn detail_row(p: &Palette, label: &str, value: &str) -> El {
    row()
        .w_full()
        .justify_between()
        .items_start()
        .gap(10.0)
        .py(6.0)
        .border_sides([0.0, 0.0, 0.6, 0.0], p.line)
        .child(text(label.to_string()).font(fs(10.0, 600.0)).color(p.muted))
        .child(
            text(value.to_string())
                .font(fs(10.5, 600.0))
                .color(p.ink_soft)
                .max_w(210.0)
                .truncate(),
        )
}

/* ------------------------------------------------------------ Empty shell */

pub fn empty_workspace(p: &Palette) -> El {
    col()
        .key("empty-workspace")
        .w_full()
        .min_h(420.0)
        .center()
        .gap(10.0)
        .radius(24.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .px(36.0)
        .py(40.0)
        .child(
            el()
                .size(48.0, 48.0)
                .radius(14.0)
                .linear_gradient(2.36, [(0.0, p.orange_light), (1.0, p.orange_deep)])
                .center()
                .child(text("F").font(fs(23.0, 800.0)).color(p.dark_ink)),
        )
        .child(
            text("ForgeFlow Mission Control")
                .font(fs(22.0, 800.0))
                .color(p.ink),
        )
        .child(
            text("No projects are registered yet. ForgeFlow reads ~/.config/forgeflow/projects.json. Create a workflow in any repository, then register it:")
                .font(fs(11.5, 500.0).lh(17.0))
                .color(p.muted)
                .wrap()
                .max_w(440.0)
                .align(Align::Center),
        )
        .child(ui::command_pill(
            p,
            "forgeflow init && forgeflow track sync",
            p.orange_light,
        ))
        .child(
            text("Then press R to refresh, or restart the app.")
                .font(fs(10.0, 500.0))
                .color(p.faint),
        )
}
