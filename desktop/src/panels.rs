//! Mission Control panels: hero, stat cards, context paper viewer, history and task drawer.

use crate::state::{format_minute, format_stamp, AppState};
use crate::theme::{self, Palette};
use crate::ui::{self, fs};
use crate::view;
use forgeflow_core::tracker::TrackerEvent;
use rune::{col, el, row, text, Align, Color, El, ScrollSpec, TextStyle};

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
    let shipped_pct = if total > 0 {
        (shipped * 100) / total
    } else {
        0
    };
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

/* ---------------------------------------------------------------- Context */

pub fn context(s: &AppState, p: &Palette) -> El {
    row()
        .key("context-view")
        .w_full()
        .gap(14.0)
        .items_start()
        .child(paper(s, p))
        .child(context_side(s, p))
}

fn paper(s: &AppState, p: &Palette) -> El {
    let header = row()
        .w_full()
        .justify_between()
        .items_center()
        .pb(10.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.cream_line)
        .border_layout()
        .child(
            row()
                .gap(7.0)
                .items_center()
                .child(el().size(7.0, 7.0).radius(2.0).fill(p.orange_deep))
                .child(
                    text("ACTIVE.md")
                        .font(fs(10.5, 700.0).mono())
                        .color(p.ink_on_cream),
                )
                .child(
                    text("auto-generated rolling window")
                        .font(fs(9.5, 500.0))
                        .color(p.cream_muted),
                ),
        )
        .child(
            text("forgeflow track sync")
                .font(fs(9.5, 600.0).mono())
                .color(p.cream_muted),
        );

    let mut sheet = col()
        .key("context-paper")
        .grow(1.0)
        .min_w(0.0)
        .radius(20.0)
        .padding(24.0)
        .fill(p.cream)
        .border(1.0, p.cream_line)
        .box_shadow(theme::shadow(p, 16.0, 40.0, 0.45))
        .child(header);

    if s.active_md.trim().is_empty() {
        sheet = sheet.child(
            col()
                .w_full()
                .py(70.0)
                .center()
                .gap(8.0)
                .child(
                    text("ACTIVE.md not found")
                        .font(fs(18.0, 800.0))
                        .color(p.ink_on_cream),
                )
                .child(
                    text("Run forgeflow track sync in this repo to generate the rolling context window.")
                        .font(fs(11.5, 500.0))
                        .color(p.cream_muted)
                        .wrap()
                        .max_w(380.0)
                        .align(Align::Center),
                )
                .child(ui::command_pill(p, "forgeflow track sync", p.orange_light)),
        );
    } else {
        sheet = sheet.child(markdown_lines(p, &s.active_md));
    }
    sheet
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
                            .wrap(),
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
                    .pb(2.0),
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
                            .color(c(0x8a5a2a)),
                    ),
            );
        } else if let Some(rest) = trimmed.strip_prefix("### ") {
            body = body.child(
                text(rest.to_string())
                    .font(fs(12.5, 800.0))
                    .color(strong)
                    .wrap()
                    .pt(4.0),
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
                            .min_w(0.0),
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
                            .min_w(0.0),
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
                        .wrap(),
                );
            }
        } else {
            body = body.child(ui::inline_md(p, trimmed, 12.0, strong, strong, code_bg).w_full());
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
                .min_w(0.0),
        )
}

fn context_side(s: &AppState, p: &Palette) -> El {
    let budget = s.agents_md_budget.max(1);
    let lines = s.agents_md_lines;
    let ratio = lines as f32 / budget as f32;
    let over = ratio > 1.0;
    let budget_color = if over { p.red } else { p.lilac };
    let depth = s
        .selected_project()
        .map(|pr| pr.depth.clone())
        .unwrap_or_else(|| "—".to_string());

    let budget_panel = col()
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
        );

    let indexer_short = s
        .indexer_mode
        .split_whitespace()
        .next()
        .unwrap_or("disabled");
    let files_panel = col()
        .w_full()
        .padding(13.0)
        .gap(8.0)
        .radius(16.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .child(ui::section_label(p, "WORKSPACE FILES", None))
        .child(file_row(
            p,
            p.orange,
            "ACTIVE.md",
            ".workflow/",
            format!("{} lines · {} B", s.active_md_lines, s.active_md_bytes),
            !s.active_md.is_empty(),
        ))
        .child(file_row(
            p,
            p.lilac,
            "tracker.jsonl",
            ".workflow/",
            format!("{} items", s.total()),
            s.tracker_exists,
        ))
        .child(file_row(
            p,
            p.mint,
            "AGENTS.md",
            "./",
            format!("{lines} / {budget} lines"),
            s.agents_md_exists,
        ))
        .child(file_row(
            p,
            p.sky,
            "config.json",
            ".workflow/",
            format!("{depth} · indexer {indexer_short}"),
            true,
        ));

    let refresh_panel = col()
        .w_full()
        .padding(13.0)
        .gap(8.0)
        .radius(16.0)
        .fill(p.surface)
        .border(1.0, p.line)
        .child(ui::section_label(p, "WORKSPACE", None))
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .gap(8.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(text("Last refreshed").font(fs(9.5, 600.0)).color(p.muted))
                        .child(
                            text(format_stamp(&s.refreshed_at))
                                .font(fs(10.0, 600.0).mono())
                                .color(p.ink_soft)
                                .truncate(),
                        ),
                )
                .child(ui::ghost_button(
                    p,
                    "ctx-refresh",
                    "Refresh",
                    |s: &mut AppState| s.refresh_all(),
                )),
        )
        .child(
            row().gap(5.0).items_center().child(ui::kbd(p, "R")).child(
                text("also polls tracker.jsonl every 2s")
                    .font(fs(9.0, 500.0))
                    .color(p.faint),
            ),
        );

    col()
        .w(272.0)
        .gap(12.0)
        .items_start()
        .child(budget_panel)
        .child(files_panel)
        .child(refresh_panel)
}

fn file_row(p: &Palette, color: Color, name: &str, dir: &str, meta: String, present: bool) -> El {
    row()
        .w_full()
        .items_start()
        .gap(8.0)
        .child(col().pt(3.5).child(ui::dot(color, 6.0)))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    row()
                        .gap(5.0)
                        .items_center()
                        .child(
                            text(name.to_string())
                                .font(fs(10.5, 600.0).mono())
                                .color(p.ink),
                        )
                        .child(
                            text(if present { dir } else { "missing" })
                                .font(fs(8.5, 600.0).mono())
                                .color(if present { p.faint } else { p.red }),
                        ),
                )
                .child(text(meta).font(fs(9.0, 500.0)).color(p.muted).truncate()),
        )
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
