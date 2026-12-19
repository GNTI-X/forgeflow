# ForgeFlow Desktop (`anomalyco/rune`)

Native GPU-rendered multi-project **Mission Control** for ForgeFlow, kept separate from the core CLI so `forgeflow` stays lightweight and SSH-friendly. It shares the Notice Board's visual language: warm charcoal base, indigo hero, pastel status cards, a cream-paper context viewer, and the same highlight-to-agent comment inbox.

![ForgeFlow Desktop Mission Control](../docs/screenshots/desktop-mission-control.png)

## Features

- **Project rail** — every repo registered in `~/.config/forgeflow/projects.json`, most recently synced first, with depth tags and the selected project's `AGENTS.md` line-budget meter pinned at the bottom.
- **Live Notice Board** — `Scope`, `Architect`, `Develop`, `Verify`, and `Done` columns; charcoal cards for open work and pastel peach, coral, lavender, and mint cards for in-progress, blocked, accepted, and done work. Polls `.workflow/tracker.jsonl`, `.workflow/comments.json`, and the selected context file every two seconds, so CLI/agent updates appear without a manual refresh.
- **Hero + stats** — project name, depth, active-phase count, agent avatars, an in-flight pulse panel, and four cards: Open work, Shipped, `AGENTS.md` budget, and Context indexer.
- **Filters & search** — phase pills, a cycling status filter, clear-filters action, and multi-token search across ID, title, phase, status, agent, notes, and spec path. Tracker search is disabled on the Context tab, where the rail has its own file filter.
- **Context tab** — three-column browser: a searchable context-file rail, cream-paper rendered markdown viewer with **Copy path** / **Copy file**, and a side column with the `AGENTS.md` budget, selected-file details (kind — including the `/onboard` scope baseline — path, lines, size, inbox notes, tracked tasks, updated), and the **Agent inbox**. Reads the shared core context/comments modules, so it shows the exact same files, quotes, and threads as the web Notice Board, CLI, and MCP. Open comments badge the Context tab.
- **Highlight-to-agent comments** — drag-select a passage in the paper to open the floating **Comment on selection** composer pinned to the bottom of the viewport. A constant hint row stays in the paper so the document never reflows while you select. Submit to append to `.workflow/comments.json` (optional name, default author `user`), or clear with **Clear** / `Esc`. Inbox cards filter **All / Open / Resolved**, jump to the source file, reply inline (one editor at a time, default author `agent`), mark resolved or reopen, and **Copy for agent** builds a markdown prompt with the `comments_reply` MCP hint. Drafts reset when switching files or projects.
- **Task detail drawer** — click any card or History row (or open `--item <id>`) to inspect ID, phase, status, agent, notes, spec path, and UTC timestamps; `Esc` closes it.
- **History timeline** — newest-first tracker updates grouped by UTC day.
- **Deep links** — launch with `--tab board|history|context`, `--file <context path>`, or `--item <tracker id>`. `--file` implies the Context tab, `--item` implies Board, and both together open the item drawer over the context view. Invalid tabs, missing files, and missing tracker items show an error notice instead of failing silently. Unknown flags (such as Rune's `--snap`, `--scene`, and `--size`) are ignored so headless captures keep working.
- **Keyboard shortcuts** — `/` focuses search (the file filter on Context), `1` / `2` / `3` switch Board / History / Context, `R` refreshes, `n` clears filters and returns to the board, and `Esc` unwinds the topmost surface in order: task drawer → reply editor → held quote → notice. This works even while a text input is focused; the composer and reply editor also have explicit **Clear** / **Cancel** buttons.
- **Headless snapshots** — powered by Rune's `--snap` / `--scene` tooling, so agents and CI can render deterministic PNGs with no display server.

## Install prebuilt binary (no local compile)

Every ForgeFlow release publishes `forgeflow-desktop-<target>` for Linux x86_64 (`x86_64-unknown-linux-gnu`), macOS arm64/x64 (`aarch64-apple-darwin`, `x86_64-apple-darwin`), and Windows x64 (`x86_64-pc-windows-msvc.exe`) with a `SHA256SUMS` entry.

```bash
# macOS / Linux
curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh -s -- --desktop

# Windows PowerShell (piped installer uses env vars; or run install.ps1 -Desktop directly)
$env:FORGEFLOW_DESKTOP = "1"; irm https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.ps1 | iex

# Or via npx
npx --package @gnti-x/forgeflow forgeflow-desktop
```

The installer places `forgeflow-desktop` in `~/.local/bin` (or `$FORGEFLOW_INSTALL_DIR`). Linux builds link dynamically against system Vulkan/Wayland/X11 libraries; if a minimal machine lacks them, install your distro's `libvulkan`, `libwayland`, and `libxkbcommon` packages. On headless servers, use `--snap` with `cargo run` / the built binary.

## Running locally

```bash
cd desktop
cargo run
```

The app reads the same registry as the CLI (`~/.config/forgeflow/projects.json` on Linux; platform config dir elsewhere). To point it at an isolated registry during development or screenshots, set `XDG_CONFIG_HOME`:

```bash
XDG_CONFIG_HOME=/tmp/forgeflow-demo-config cargo run
```

Deep-link examples:

```bash
cargo run -- --tab context --file AGENTS.md
cargo run -- --item F-004
cargo run -- --file AGENTS.md --item F-004   # item drawer over the Context view
cargo run -- --version                       # print the desktop version without opening a window
cargo run -- --help                          # list launch, deep-link, and snapshot flags
```

The minimum window size is `1040×680`; the default is `1440×1000`. Run the state tests with `cargo test`.

## Headless screenshots

```bash
# Board overview
cargo run -- --snap ../docs/screenshots/desktop-mission-control.png --scene default --size 1440x1000

# Other scenes
cargo run -- --snap /tmp/desktop-drawer.png    --scene drawer    --size 1440x1000
cargo run -- --snap /tmp/desktop-filtered.png  --scene filtered  --size 1440x1000
cargo run -- --snap /tmp/desktop-history.png   --scene history   --size 1440x1000
cargo run -- --snap /tmp/desktop-context.png   --scene context   --size 1440x1000
cargo run -- --snap /tmp/desktop-inbox.png     --scene inbox     --size 1440x1000
cargo run -- --snap /tmp/desktop-empty.png     --scene empty     --size 1440x1000

# Deep links compose with headless snapshots
cargo run -- --snap /tmp/desktop-file.png --file AGENTS.md --size 1440x1000
cargo run -- --snap /tmp/desktop-item.png --item F-004 --size 1440x1000
```

Scenes: `default` (board top), `drawer` (blocked/in-progress task detail open), `filtered` (Develop + In progress), `history`, `context` (Context tab on the default file), `inbox` (first open comment with the sticky composer and inline reply editor pre-filled as a showcase — nothing is submitted), and `empty` (no registered projects).

## Layout

| File | Responsibility |
| --- | --- |
| `src/main.rs` | `AppSpec` wiring, scenes, launch-arg application, and keyboard shortcuts (`on_key`, `Esc` chain) |
| `src/state.rs` | Registry/tracker/ACTIVE.md/AGENTS.md loading, polling, filters, search, context-file selection, quote/composer/reply state, comment actions, deep-link parsing, and state tests |
| `src/theme.rs` | Palette, phase tokens, status card colors, avatar colors |
| `src/ui.rs` | Reusable chips, avatars, pills, meters, inline markdown spans |
| `src/view.rs` | App shell: sidebar, top bar, notice banner, Context badge, tab content, kanban board, history |
| `src/panels.rs` | Hero, stat cards, context rail/paper/details/inbox, sticky composer, task drawer, empty state |

Rune's official examples use `rune = { git = "https://github.com/anomalyco/rune", rev = "3ec230ef70d3b53e05fcc70825d5a6618ce63ff9" }`; keep the `[patch.crates-io]` entries in `desktop/Cargo.toml` on the same revision when bumping.

## License

Apache License 2.0 — see the repository `LICENSE` and `NOTICE`. Forks and derivative works must give visible credit to ForgeFlow (GNTI-X/forgeflow) and retain `NOTICE`.
