# ForgeFlow Desktop (`anomalyco/rune`)

Native GPU-rendered multi-project **Mission Control** for ForgeFlow, kept separate from the core CLI so `forgeflow` stays lightweight and SSH-friendly. It shares the Notice Board's visual language: warm charcoal base, indigo hero, pastel status cards, and a cream-paper context viewer.

![ForgeFlow Desktop Mission Control](../docs/screenshots/desktop-mission-control.png)

## Features

- **Project rail** — every repo registered in `~/.config/forgeflow/projects.json`, most recently synced first, with depth tags and the selected project's `AGENTS.md` line-budget meter pinned at the bottom.
- **Live Notice Board** — `Scope`, `Architect`, `Develop`, `Verify`, and `Done` columns; charcoal cards for open work and pastel peach, coral, lavender, and mint cards for in-progress, blocked, accepted, and done work. Polls `.workflow/tracker.jsonl` every two seconds, so CLI/agent updates appear without a manual refresh.
- **Hero + stats** — project name, depth, active-phase count, agent avatars, an in-flight pulse panel, and four cards: Open work, Shipped, `AGENTS.md` budget, and Context indexer.
- **Filters & search** — phase pills, a cycling status filter, clear-filters action, and multi-token search across ID, title, phase, status, agent, notes, and spec path. Search is disabled on the Context tab.
- **Task detail drawer** — click any card (or a History row) to inspect ID, phase, status, agent, notes, spec path, and UTC timestamps; `Esc` closes it.
- **History timeline** — newest-first tracker updates grouped by UTC day.
- **Context viewer** — renders `.workflow/ACTIVE.md` as a styled markdown paper sheet, alongside `AGENTS.md` budget, indexer mode, and which workspace files are present.
- **Keyboard shortcuts** — `/` focuses search, `1` / `2` / `3` switch Board / History / Context, `R` refreshes, `n` clears filters and returns to the board, `Esc` closes the detail drawer.
- **Headless snapshots** — powered by Rune's `--snap`/`--scene` tooling, so agents and CI can render deterministic PNGs with no display server.

## Running locally

```bash
cd desktop
cargo run
```

The app reads the same registry as the CLI (`~/.config/forgeflow/projects.json` on Linux; platform config dir elsewhere). To point it at an isolated registry during development or screenshots, set `XDG_CONFIG_HOME`:

```bash
XDG_CONFIG_HOME=/tmp/forgeflow-demo-config cargo run
```

The minimum window size is `1040×680`; the default is `1440×1000`.

## Headless screenshots

```bash
# Board overview
cargo run -- --snap ../docs/screenshots/desktop-mission-control.png --scene default --size 1440x1000

# Other scenes
cargo run -- --snap /tmp/desktop-drawer.png    --scene drawer    --size 1440x1000
cargo run -- --snap /tmp/desktop-filtered.png  --scene filtered  --size 1440x1000
cargo run -- --snap /tmp/desktop-history.png   --scene history   --size 1440x1000
cargo run -- --snap /tmp/desktop-context.png   --scene context   --size 1440x1000
cargo run -- --snap /tmp/desktop-empty.png     --scene empty     --size 1440x1000
```

Scenes: `default` (board top), `drawer` (blocked/in-progress task detail open), `filtered` (Develop + In progress), `history`, `context`, and `empty` (no registered projects).

## Layout

| File | Responsibility |
| --- | --- |
| `src/main.rs` | `AppSpec` wiring, scenes, and keyboard shortcuts (`on_key`) |
| `src/state.rs` | Registry/tracker/ACTIVE.md/AGENTS.md loading, polling, filters, search |
| `src/theme.rs` | Palette, phase tokens, status card colors, avatar colors |
| `src/ui.rs` | Reusable chips, avatars, pills, meters, inline markdown spans |
| `src/view.rs` | App shell: sidebar, top bar, tab content, kanban board, history |
| `src/panels.rs` | Hero, stat cards, context paper viewer, task drawer, empty state |

Rune's official examples use `rune = { git = "https://github.com/anomalyco/rune", rev = "3ec230ef70d3b53e05fcc70825d5a6618ce63ff9" }`; keep the `[patch.crates-io]` entries in `desktop/Cargo.toml` on the same revision when bumping.

## License

Apache License 2.0 — see the repository `LICENSE` and `NOTICE`. Forks and derivative works must give visible credit to ForgeFlow (GNTI-X/forgeflow) and retain `NOTICE`.
