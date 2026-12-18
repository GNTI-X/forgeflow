# ForgeFlow

**Universal engineering workflow + durable project memory for every coding agent.**

One Rust binary that gives OpenCode, Claude Code, Cursor, Codex, Gemini CLI, Antigravity, Windsurf, Cline, and any `AGENTS.md`-aware agent the same file-backed workflow: phase skills, cross-harness handoff, a scalable task tracker, a capped session bootstrap, a local Notice Board, hybrid context search, and an MCP server.

---

## Mission Control

![ForgeFlow Mission Control](docs/screenshots/board-mission-control.png)

*The Notice Board and native desktop Mission Control share one warm-charcoal visual system for tracking every coding agent's work.*

## How it works

ForgeFlow keeps the agent's working memory **on disk, in your repo** — so a new chat, a different agent, or another machine can pick up exactly where the last one stopped.

```mermaid
flowchart LR
  subgraph Setup["forgeflow init / forgeflow connect"]
    A[Detect agents] --> B[Install 10 phase skills + /handoff]
    A --> C[Inject AGENTS.md managed block]
    A --> D[Wire MCP + hooks per agent]
    A --> E[Create .workflow/ state]
  end

  subgraph Session["Every agent session"]
    F[Read AGENTS.md + .workflow/ACTIVE.md] --> G[Run phase skills]
    G --> H[forgeflow track add / update]
    G --> I[forgeflow search / MCP context_search]
  end

  E --> F
  H --> J[(.workflow/tracker.jsonl)]
  J --> K[ACTIVE.md ≤120 lines]
  J --> L[board.html + live board]
  D --> I
```

### The cross-session memory loop

1. **Bootstrap**: every session's `AGENTS.md` tells the agent to read `AGENTS.md` + `.workflow/ACTIVE.md` first. `ACTIVE.md` is a bounded rolling window (≤120 lines) of active work, recently shipped items, and the next step — no matter how large the tracker grows.
2. **Work**: the agent follows the phase skills (`/audit` → `/scope` → `/architect` → `/develop` → `/check` → `/test` → `/security-audit` → `/document` → `/sync`; `/debug` for bugs; `/handoff` when switching agents or harnesses).
3. **Record**: state transitions are appended to `.workflow/tracker.jsonl` (`forgeflow track add` / `update`), with a per-feature spec scaffolded under `.workflow/plans/NNN-slug.md`.
4. **Recall**: when an agent needs a past decision, it runs `forgeflow search "<query>"` or calls the `context_search` MCP tool instead of loading raw logs into context.
5. **Share & hand off**: because state lives in tracked files, another thread, agent, or clone can answer "where did we stop?" from `.workflow/ACTIVE.md` and `.workflow/tracker.jsonl`. `forgeflow handoff` also reads each installed harness's local session store read-only so an agent in OpenCode can see exactly where Antigravity, Claude Code, Codex, or Copilot stopped and continue from there.

### What lands in your repo

```text
AGENTS.md                       # your context + managed ForgeFlow block (≤170-line budget)
<agent configs>                 # opencode.json / .mcp.json / .cursor/mcp.json / ...
.workflow/
  config.json                   # project settings, depth, installed agents, indexer mode
  ACTIVE.md                     # auto-generated rolling window (≤120 lines)
  tracker.jsonl                 # append-only event log (scales to 10k+ items)
  plans/NNN-slug.md             # per-feature specs
  board.html                    # zero-build static Notice Board
  board-data.js                 # generated board data (gitignored)
  index.db                      # BLAKE3 incremental index (gitignored)
  security/                     # private security audit findings (gitignored)
  reviews/                      # private review findings (gitignored)
  .gitignore                    # protects local runtime state and private findings
```

---

## Quick start

### Install the binary

```bash
# Linux / macOS install script
curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh

# Or via npx (downloads the prebuilt native binary)
npx @gnti-x/forgeflow init

# Pin a version or install directory with the shell installer
curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | FORGEFLOW_VERSION=0.1.0 sh

# Or from source
cargo install --path crates/cli
# With in-process EmbeddingGemma 2 ONNX embeddings:
cargo install --path crates/cli --features onnx
```

### Initialize a project

```bash
# Auto-detect installed agents; installs skills, wires MCP, injects AGENTS.md, creates .workflow/
forgeflow init

# Explicitly configure all supported agents and enable the text-only indexer
forgeflow init --all-agents --depth beta --indexer text-only

# Multimodal indexing (text + screenshots/mockups/diagrams; requires --features onnx at build time)
forgeflow init --all-agents --indexer multimodal

# Skip MCP wiring or board generation
forgeflow init --no-mcp --no-board
```

`init` is idempotent and never touches user-authored content outside the `<!-- forgeflow:start --> ... <!-- forgeflow:end -->` block in `AGENTS.md` or existing keys in agent configs.

---

## Supported agents

Detection looks for project markers (`.claude`, `.opencode`, `.cursor`, `.gemini`, `.codex`, `.agent`, `.windsurf`/`.devin`, `.clinerules`) and home-directory markers. Use `--agents <list>` or `--all-agents`, and `forgeflow connect` to (re)wire MCP at any time.

| Agent | Skills directory | MCP config written by `init` / `connect` | Notes |
| --- | --- | --- | --- |
| **OpenCode** (first class) | `.opencode/skills/` | `opencode.json` (or `.opencode/opencode.json`) | Adds `mcp.servers.forgeflow` + `instructions: ["AGENTS.md", ".workflow/ACTIVE.md"]`; respects existing `$schema`, model, and servers |
| **Claude Code** | `.claude/skills/` | `.mcp.json` | Also merges `SessionStart` (`forgeflow status --compact`) and `PostToolUse` re-index hooks into `.claude/settings.json` |
| **Cursor** | `.cursor/skills/` | `.cursor/mcp.json` | Preserves other servers and settings |
| **Codex** | `.agents/skills/` | `.codex/config.toml` | Appends a `[mcp_servers.forgeflow]` managed block; preserves existing TOML |
| **Gemini CLI** | `.gemini/skills/` | `.gemini/settings.json` | Merges `mcpServers.forgeflow` |
| **Antigravity** | `.agent/skills/` | `.agents/mcp_config.json` | Workspace-scoped MCP config |
| **Windsurf / Devin Desktop** | `.windsurf/skills/` | `.devin/mcp_config.json` | Current Devin Desktop project config; global mode writes `~/.config/devin/mcp_config.json` |
| **Cline** | `.clinerules/skills/` | — | Cline stores MCP servers in editor `globalStorage/cline_mcp_settings.json`; ForgeFlow prints the exact manual entry to add (`command: forgeflow`, `args: ["mcp"]`) |
| **Universal / shared** | `.agents/skills/` | — | Shared skills folder read by multiple agents; no dedicated MCP config |

Other behavior:
- **Git post-commit hook**: installed at `.git/hooks/post-commit` (preserves existing hook content). Runs `forgeflow track sync --quiet` and `forgeflow index --quiet --changed-only`.
- **Global mode**: `forgeflow init --global` / `forgeflow connect --global` writes user-level skill and supported MCP configs instead of project files. Claude Code's user-scope MCP is left to `claude mcp add --scope user forgeflow -- forgeflow mcp`; the CLI prints that command rather than editing `~/.claude.json`.
- **Unparseable files are never clobbered**: JSON/JSONC files that fail to parse are skipped with a warning.

---

## Connect MCP to agents

ForgeFlow speaks JSON-RPC 2.0 over stdio via `forgeflow mcp`. `init` wires it automatically for detected agents, and you (or your agent) can re-run it any time:

```bash
forgeflow connect                                     # wire every detected agent (project scope)
forgeflow connect --agents opencode,cursor,codex      # wire specific agents
forgeflow connect --all-agents                        # wire all supported agents
forgeflow connect --global                            # user-level configs where supported
```

Example OpenCode config after wiring:

```json
{
  "$schema": "https://opencode.ai/config.json",
  "instructions": ["AGENTS.md", ".workflow/ACTIVE.md"],
  "mcp": {
    "servers": {
      "forgeflow": {
        "type": "local",
        "command": ["forgeflow", "mcp"]
      }
    }
  }
}
```

Generic `mcpServers`-style clients (Claude Code `.mcp.json`, Cursor `.cursor/mcp.json`, Gemini CLI `.gemini/settings.json`, Antigravity `.agents/mcp_config.json`) receive:

```json
{
  "mcpServers": {
    "forgeflow": {
      "command": "forgeflow",
      "args": ["mcp"]
    }
  }
}
```

Codex receives:

```toml
[mcp_servers.forgeflow]
command = "forgeflow"
args = ["mcp"]
```

### Exposed MCP tools

| Tool | What it does |
| --- | --- |
| `context_search` | Semantic + lexical search across indexed project context; returns file path, heading, snippet, score |
| `context_reindex` | Incremental BLAKE3 re-index; only changed/new files are re-embedded |
| `tracker_query` | Query projected tracker items (optionally filtered by phase) without loading raw JSONL |
| `tracker_log` | Append a tracker event (phase/status/agent/notes) and refresh `ACTIVE.md` + board |
| `project_status` | Compact project health: depth, active/shipped counts, line budgets |
| `handoff_brief` | Read-only cross-harness handoff: latest user request, assistant stopping point, resume hint per local harness (OpenCode, Claude Code, Codex, Antigravity, Copilot) + tracker/git state; `write=true` saves gitignored `.workflow/HANDOFF.md` |
| `board_open` | Refresh the Notice Board, start/reuse the live server in the background, and open it in the user's default browser |

If MCP is not connected, every capability has a CLI fallback: `forgeflow search`, `forgeflow index`, `forgeflow track list`, `forgeflow status`, `forgeflow handoff` for cross-harness continuity, and `forgeflow board --open` for the browser view.

---

## Daily workflow

```bash
forgeflow status                          # health + AGENTS.md / ACTIVE.md budgets
forgeflow doctor                          # verify managed block, budgets, MCP wiring
forgeflow track add "Billing idempotency" --phase architect --agent opencode
forgeflow track update F-001 --phase develop --status in_progress --notes "API done"
forgeflow track list --phase develop
forgeflow track sync                      # regenerate ACTIVE.md + board-data.js + registry
forgeflow board --open                    # start/reuse live board + open it in the browser
forgeflow board --serve                    # foreground live Notice Board at http://127.0.0.1:4321
forgeflow handoff                         # where did other local agents/harnesses stop?
forgeflow handoff --write                 # save the gitignored local .workflow/HANDOFF.md brief
forgeflow index                           # BLAKE3 incremental re-index
forgeflow search "idempotency credits"    # hybrid semantic + FTS5 recall
forgeflow upgrade                         # refresh skills, hooks, MCP configs, AGENTS.md, board
forgeflow projects                        # all tracked projects on this machine
```

### Phase & continuity skills

Installed as complete skill directories into each agent's skills directory (the security audit ships its companion reference files and Node.js helper scripts too):

| Skill | Purpose |
| --- | --- |
| `/scope` | Turn a request into a scoped spec and plan |
| `/audit` | Inspect a codebase and seed/refresh the lean `AGENTS.md` (≤170 lines) |
| `/architect` | Design the change, invariants, and file plan before code |
| `/develop` | Implement the approved plan and log progress in the tracker |
| `/check` | Review/verify against the plan and acceptance criteria |
| `/test` | Run/add targeted tests and verify behavior |
| `/security-audit` | Security gate: diff-review a feature/PR; full audit before GA/releases. Findings stay in the gitignored `.workflow/security/` |
| `/document` | Update docs, plans, and context truths |
| `/sync` | Reconcile `AGENTS.md`, `ACTIVE.md`, specs, and incrementally re-index |
| `/debug` | Systematic bug investigation and fix loop |
| `/handoff` | Check where another local harness stopped (OpenCode, Claude Code, Codex, Antigravity, Copilot) and continue from its exact stopping point; keep handoff notes local |

### Where the security audit fits

`/security-audit` is a **merge and release gate**, not the early codebase reconnaissance that `/audit` performs:

- **Feature/PR change**: run `/security-audit` in **diff-review** mode after `/test` and `/check review`, before `/document` and merge. It reviews only the change, in one bounded read-only pass.
- **GA / release / large feature**: run a **full audit** to establish a baseline, then use diff review against that baseline for later changes. Six-phase audits are available when you explicitly need sandboxed reproduction or a coverage ledger.
- **Findings are private**: ForgeFlow creates `.workflow/.gitignore` with `security/` and `reviews/`, so reports, baselines, SARIF/JSON files, and sensitive review notes are never committed. `forgeflow doctor` verifies the ignore rules. Only record that an audit ran and its non-sensitive outcome in the tracker.

The bundled skill is Cloudflare's MIT-licensed [`security-audit`](https://github.com/cloudflare/security-audit-skill) skill, pinned and vendored with its license and a small ForgeFlow integration note; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

---

## Cross-harness continuity

Work can stop in one harness and pick up in another without replaying the whole conversation. `forgeflow handoff` (also MCP `handoff_brief` and the `/handoff` skill) combines ForgeFlow's project state with **read-only** digests of the session stores each installed agent already keeps on disk:

| Harness | Local store read (read-only) | Resume hint |
| --- | --- | --- |
| OpenCode | `~/.local/share/opencode/opencode.db` (`session_v2`, `session_message`, `session_part`) | `opencode --session <id>` |
| Claude Code | `~/.claude/projects/*/*.jsonl` | `claude --resume <id>` |
| Codex | `~/.codex/sessions/**/rollout-*.jsonl` | `codex resume <id>` |
| Antigravity (desktop) | `~/.gemini/antigravity/conversation_summaries.db` + `conversations/*.db` (protobuf step payloads decoded) + `brain/<id>/` artifacts | Open conversation `<id>` |
| Antigravity CLI | `~/.gemini/antigravity-cli/` (same layout) | Open conversation `<id>` |
| GitHub Copilot | `~/.copilot/session-store.db` (`sessions`, `turns`) | Open Copilot session `<id>` |

```bash
forgeflow handoff                                   # markdown brief for matched project sessions
forgeflow handoff --harness antigravity             # latest Antigravity desktop/CLI activity
forgeflow handoff --all-projects --limit 5          # recent sessions across projects
forgeflow handoff --write                           # also write gitignored .workflow/HANDOFF.md
forgeflow handoff --json                            # structured output for tooling
```

- **What the brief includes**: project + git branch/dirty state, tracker priority items (`in_progress`/`blocked` first), `ACTIVE.md` pointer, then per harness the session title, updated time, step count, workspace, **last user request**, **assistant stopping point**, resume hint, and local Antigravity artifacts — followed by suggested next steps.
- **Matching**: sessions match when their workspace is inside the project root or their title/prompts mention the project directory/config name (e.g. "Forge Flow" matches `forgeflow`, even when OpenCode was started from `/`). A specific `--harness` filter surfaces that harness's latest sessions even if they belong to another project; otherwise the brief falls back to the newest local sessions when nothing matches.
- **Privacy**: stores are opened read-only and never modified; transcripts are not copied into the repo. `--write` saves `.workflow/HANDOFF.md`, which `.workflow/.gitignore` keeps out of git (and `forgeflow doctor` verifies). Never paste secrets or private security findings into shared docs.

```text
## Where other agents stopped

### Antigravity CLI

#### E-Commerce Frontend Redesign Revamp
- **Session**: `15b94ad3-...` · updated 2026-12-17 13:36 UTC · 6001 steps
- **Workspace**: `/home/.../sowa-monorepo`
- **Last user request**: "Continue the checkout redesign where the cart summary stopped."
- **Stopping point**: "Cart summary wired to the new totals API; next is the empty-cart state."
- **Resume**: Open Antigravity CLI conversation 15b94ad3-...
```

---

## Context indexer (optional ONNX embeddings, zero Ollama)

- **Default build**: deterministic feature-hash embeddings paired with SQLite FTS5 BM25 for instant offline hybrid search — no model download, no daemon.
- **`--features onnx` build**: in-process EmbeddingGemma 2 ONNX runtime via `ort` + `tokenizers` + `hf-hub` (no Ollama/Python). Auto mode picks **q8** — near-fp32 retrieval quality, CPU-friendly, and under 1 GB:
  - `text-only`: tokenizer + text model ≈ **347 MB** (q8)
  - `multimodal`: adds the vision encoder ≈ **542 MB** total (q8); the audio encoder (~340 MB–1.2 GB) is never downloaded
- **Size limits and existing-model reuse**:
  - `FORGEFLOW_EMBEDDING_PRECISION=q8|q4|fp16|fp32` overrides precision. Opting into a heavier format automatically downgrades (`fp32 → fp16 → q8 → q4`) to fit the budget; fp32 needs `FORGEFLOW_EMBEDDING_MAX_MB=3000`.
  - `FORGEFLOW_EMBEDDING_MAX_MB` sets the download budget in MB (default **1024**, clamped to 3072). Models over budget are never fetched; `forgeflow doctor` shows the planned download, budget, and cache state.
  - Before any network call, ForgeFlow looks for a complete local copy in `FORGEFLOW_EMBEDDING_MODEL_DIR` (flat directory or Hugging Face `onnx/...` layout) and in the Hugging Face cache (`HF_HUB_CACHE` / `HF_HOME` / `~/.cache/huggingface/hub`). Existing files are reused; `HF_HUB_OFFLINE=1` or `FORGEFLOW_EMBEDDING_OFFLINE=1` forbids downloads entirely.
  - If EmbeddingGemma 2 is unavailable or over budget, ForgeFlow prints a clear warning and falls back to the local hash + FTS5 embedder.
- **How it runs**: text is truncated to 8,192 tokens, embedded with the official task prompts (`task: search result | query:` / `task: code retrieval | query:` for code searches, `title: … | text: …` for documents), MRL-truncated to `embedding_dim`, and L2-normalized. Images in `multimodal` mode are resized/patchified like the Gemma 4 image processor, run through the vision encoder, and injected as soft tokens; if a single image fails, ForgeFlow logs a warning and embeds its filename instead.
- **Indexer modes**: `--indexer disabled|text-only|multimodal`.
- **Incremental only**: files are hashed with BLAKE3; modified/new files are re-embedded, deleted paths pruned, unchanged files skipped.
- **What gets indexed**: `.workflow/`, `AGENTS.md`, `docs/`, `design.md` — small, high-signal project context, not source code.

> Note: the prebuilt release binary is built without `--features onnx` (hash + FTS5 fallback). Build from source with `--features onnx` for EmbeddingGemma 2 inference. Check model readiness with `forgeflow doctor`.

---

## Mission Control: Notice Board & desktop dashboard

Both interfaces share one warm-charcoal visual system — an ambient orange/indigo glow, a project rail with an `AGENTS.md` budget meter, a violet hero with an in-flight pulse card, four stat cards (Open work, Shipped, `AGENTS.md` budget, Context indexer), five phase columns with charcoal cards for open work and pastel peach/coral/lavender/mint cards for in-progress, blocked, accepted, and done work.

### Notice Board (web / CLI)

![ForgeFlow Notice Board — Mission Control](docs/screenshots/board-mission-control.png)

- **Static board**: `.workflow/board.html` is a single self-contained offline file (embedded Manrope + Space Grotesk fonts, no CDN) written by `init`, `track`, `sync`, and `upgrade`.
- **Agent-triggered browser view**: `forgeflow board --open` (or the `board_open` MCP tool) refreshes board data, starts or reuses a background live server, and opens the Notice Board in the default browser. Use it whenever a user asks to "show me the board", "open the dashboard", or "see what is going on".
- **Live server**: `forgeflow board --serve --port 4321` (add `--open` to open the browser too) serves the board plus `/api/state` (polled every 3s, preserving filters, search, and the open drawer) and dynamic `/board-data.js`.
- **Board features**: five-column kanban with horizontal scroll on narrow screens, pill phase filters, a status filter, clear-filters action, multi-token search (`/`), a right-side task detail drawer (`Esc` to close), a date-grouped History timeline, a cream-paper rendered `ACTIVE.md` Context viewer, live connection indicator, refresh button, and a New task modal (`n`) that builds a copyable `forgeflow track add ...` command with live preview.
- **Mobile-ready**: below 860px the icon rail becomes a bottom bar, filters scroll inside their own container, and the kanban snaps column by column.
- **Accessible contrast**: every text/background pairing (including pastel cards, filter counts, placeholders, and the orange focal stat card) is tuned for WCAG AA contrast, with keyboard focus rings, `aria-pressed` filter state, and `prefers-reduced-motion` support.

| Filtered board | Task detail drawer | Context tab |
| --- | --- | --- |
| ![Filtered board](docs/screenshots/board-filtered.png) | ![Task drawer](docs/screenshots/board-task-drawer.png) | ![Context tab](docs/screenshots/board-context.png) |

| History timeline | New task command builder | Mobile board |
| --- | --- | --- |
| ![History](docs/screenshots/board-history.png) | ![New task](docs/screenshots/board-new-task.png) | ![Mobile board](docs/screenshots/board-mobile.png) |

### Desktop Mission Control (`desktop/`)

![ForgeFlow Desktop — Mission Control](docs/screenshots/desktop-mission-control.png)

A native GPU-rendered multi-project dashboard built on [`anomalyco/rune`](https://github.com/anomalyco/rune), sharing the same visual language and `.workflow/` state:

- **Project rail** — every ForgeFlow-registered repo, most recently synced first, with depth tag and active count, plus the selected project's `AGENTS.md` line-budget meter pinned to the sidebar.
- **Live board** — the same five phase columns, stat cards, hero, filter pills, cycling status filter, and multi-token search; polls `.workflow/tracker.jsonl` every 2s.
- **Tabs** — Board, History (day-grouped UTC timeline), and Context (`ACTIVE.md` rendered as a cream-paper sheet with markdown formatting, plus context-budget and workspace-file side cards).
- **Task detail drawer** — click any card or history row for ID, phase, status, agent, notes, spec path, tracker ID, and UTC timestamps.
- **Keyboard shortcuts** — `/` search, `1`/`2`/`3` Board/History/Context, `R` refresh, `n` clear filters and return to the board, `Esc` close the drawer.
- **Screenshots without a display** — `--snap <png> --scene <default|drawer|filtered|history|context|empty> --size 1440x1000`.

```bash
cd desktop && cargo run
# Isolated registry/screenshots:
XDG_CONFIG_HOME=/tmp/forgeflow-demo-config cargo run -- --snap /tmp/desktop.png --scene default
```

| Desktop task drawer | Desktop Context | Desktop filtered board |
| --- | --- | --- |
| ![Desktop drawer](docs/screenshots/desktop-task-drawer.png) | ![Desktop context](docs/screenshots/desktop-context.png) | ![Desktop filtered](docs/screenshots/desktop-filtered.png) |

**Environment override**: set `FORGEFLOW_BROWSER=firefox` (or another launcher) to choose the browser used by `--open`. On headless machines the CLI prints the live URL instead of failing silently.

---

## CLI reference

| Command | Description |
| --- | --- |
| `forgeflow init` | Initialize skills, `AGENTS.md` block, MCP configs, hooks, tracker, board, optional indexer |
| `forgeflow connect` | Wire/re-wire MCP config into detected or chosen agents (`--agents`, `--all-agents`, `--global`) |
| `forgeflow mcp` | Run the MCP stdio server |
| `forgeflow status [--compact]` | Show project health; `--compact` is used by session-start hooks |
| `forgeflow doctor` | Check managed block, line budgets, and MCP config wiring |
| `forgeflow upgrade` | Idempotently refresh skills, hooks, MCP configs, `AGENTS.md`, `ACTIVE.md`, board |
| `forgeflow track add <title>` | Create item + spec plan (`--phase`, `--agent`, `--notes`, `--with-plan`) |
| `forgeflow track update <id>` | Update phase/status/notes/agent (preserves omitted fields) |
| `forgeflow track list` | List projected items, optionally `--phase` |
| `forgeflow track sync` | Regenerate `ACTIVE.md`, `board-data.js`, project registry |
| `forgeflow board [--open] [--serve] [--port N]` | Write static board, open the live board in the browser (background server), or serve live HTTP in the foreground |
| `forgeflow index [--quiet]` | BLAKE3 incremental re-index |
| `forgeflow search <query> [--limit N] [--code]` | Hybrid search across indexed context |
| `forgeflow projects` | List all ForgeFlow projects registered on this machine |
| `forgeflow handoff [--write] [--json] [--harness names] [--limit N] [--all-projects]` | Cross-harness brief from local agent session stores + tracker/git; `--write` saves gitignored `.workflow/HANDOFF.md` |

Global flag: `forgeflow --dir <path> <command>` targets a project directory from anywhere.

---

## Repository layout

| Path | Contents |
| --- | --- |
| `crates/core` | Pure Rust workflow engine: agent detection/installation, MCP config + hook merging, `AGENTS.md` injection, sharded tracker, project registry, static board generation, read-only harness session adapters and cross-harness handoff briefs |
| `crates/indexer` | BLAKE3 incremental SQLite vector + FTS5 store, EmbeddingGemma 2 ONNX runtime (`feature = "onnx"`), MCP stdio server |
| `crates/cli` | The `forgeflow` binary; embeds `assets/` via `include_dir` |
| `assets/` | Canonical `SKILL.md` workflows (including `/handoff`), the vendored Cloudflare `security-audit` skill, `AGENTS.md` templates, hooks, `board.html` |
| `desktop/` | Optional `anomalyco/rune` multi-project Mission Control dashboard (excluded from default workspace build) |
| `npm/` | Thin `npx` launcher for the prebuilt binary |
| `scripts/` | `install.sh` and `install.ps1` release downloaders |
| `.github/workflows/` | CI (fmt, clippy, tests on Linux/macOS/Windows) and tag-triggered release builds |

## Releases, packages & verification

- **GitHub Releases** are cut from `v*` tags via [`.github/workflows/release.yml`](.github/workflows/release.yml): Linux x86_64/ARM64, macOS ARM64/x86_64, Windows x86_64, plus `SHA256SUMS` and auto-generated release notes.
- **Installers** (`scripts/install.sh`, `scripts/install.ps1`) support `FORGEFLOW_VERSION` (e.g. `0.1.0` or `v0.1.0`) and verify the `SHA256SUMS` entry when present.
- **npm launcher**: `@gnti-x/forgeflow` downloads the matching release binary and caches it under `~/.cache/forgeflow/v<version>/`.
  - **GitHub Packages** (automatic on every release): `npm install -g @gnti-x/forgeflow --registry=https://npm.pkg.github.com` (with a `read:packages` token, or `GITHUB_TOKEN` in Actions).
  - **npmjs** (automatic when the `NPM_TOKEN` repository secret is configured): `npx @gnti-x/forgeflow init`.
- **Versioning**: SemVer; `Cargo.toml` (`[workspace.package].version`), `npm/package.json`, and the release tag are enforced to match by `scripts/check-versions.sh`. Use `scripts/bump-version.sh <x.y.z>` to bump both and refresh `Cargo.lock`.
- **Release process**: see [docs/RELEASING.md](docs/RELEASING.md). GitHub Packages publishing uses the workflow's `GITHUB_TOKEN`; npmjs publishing runs automatically when `NPM_TOKEN` is configured and skips safely otherwise.

Verify a download manually:

```bash
curl -fsSL https://github.com/GNTI-X/forgeflow/releases/latest/download/SHA256SUMS
```

## Development

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release --package forgeflow
cargo build --release --package forgeflow --features onnx
sh scripts/check-versions.sh
```

Requires Rust 1.88+ (stable; `rust-toolchain.toml` pins channel and components). `ort`/`ort-sys` are pinned to `=2.0.0-rc.13` in `Cargo.lock` / `crates/indexer/Cargo.toml` so the `onnx` feature compiles reliably.

## Contributing & community

- [CONTRIBUTING.md](CONTRIBUTING.md) — setup, quality gates, agent integration guide, versioning & release flow
- [SECURITY.md](SECURITY.md) — private vulnerability reporting and security model
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) — Contributor Covenant 2.1
- [SUPPORT.md](SUPPORT.md) — where to get help
- [CHANGELOG.md](CHANGELOG.md) — release history
- [docs/RELEASING.md](docs/RELEASING.md) — maintainer release checklist
- [Issues](https://github.com/GNTI-X/forgeflow/issues/new/choose) · [Security advisories](https://github.com/GNTI-X/forgeflow/security/advisories/new)

## License, attribution & monetization

**Apache License 2.0** — see [LICENSE](LICENSE) and [NOTICE](NOTICE).

- **Use it freely, including commercially.** Apache-2.0 lets you use, modify, distribute, and monetize ForgeFlow — paid support, hosted/managed ForgeFlow, consulting, enterprise integrations, sponsorships, or paid products built on it. You do not need permission or a commercial license from the ForgeFlow maintainers, and you do not have to share revenue.
- **Visible credit is required for forks and derivative works.** If you fork, modify, redistribute, or build a product or service on top of ForgeFlow, give clear credit to **ForgeFlow (GNTI-X/forgeflow, https://github.com/GNTI-X/forgeflow)** in your README, docs, website, or About screen, and retain [NOTICE](NOTICE) in your distribution or documentation. Your fork must make clear that it is independently maintained — do not use the ForgeFlow name or branding as if your fork were the official project or endorsed by the maintainers. See [NOTICE](NOTICE) for the full attribution terms.
- **No retroactive change.** These terms apply to ForgeFlow from this repository forward. Rights already granted for copies received under the earlier MIT license cannot be revoked for those copies.
- **Third-party components** keep their own licenses: Cloudflare's MIT-licensed `security-audit` skill and the OFL-licensed Manrope and Space Grotesk fonts. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), `assets/skills/security-audit/LICENSE`, and `docs/licenses/`.
