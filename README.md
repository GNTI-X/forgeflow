# ForgeFlow

**Universal engineering workflow + durable project memory for every coding agent.**

One Rust binary that gives OpenCode, Claude Code, Cursor, Codex, Gemini CLI, Antigravity, Windsurf, Cline, and any `AGENTS.md`-aware agent the same file-backed workflow: evidence-first codebase onboarding, phase skills, cross-harness handoff, a scalable task tracker, a capped session bootstrap, a context browser with a highlight-to-agent inbox, a local Notice Board, hybrid context search, an MCP server, sanitized upstream feedback drafting, and update notices that always ask the user first.

> **Fastest path:** paste the [agent setup prompt](#let-your-agent-set-it-up) into your coding agent — it installs ForgeFlow, initializes the repository, and runs `/onboard` for you. Prefer manual steps? See [docs/AGENT_SETUP.md](docs/AGENT_SETUP.md).

---

## Mission Control

![ForgeFlow Mission Control](docs/screenshots/board-mission-control.png)

*The Notice Board and native desktop Mission Control share one warm-charcoal visual system for tracking every coding agent's work.*

## How it works

ForgeFlow keeps the agent's working memory **on disk, in your repo** — so a new chat, a different agent, or another machine can pick up exactly where the last one stopped.

```mermaid
flowchart LR
  subgraph Setup["forgeflow init / forgeflow connect"]
    A[Detect agents] --> B[Install 13 skills incl. /onboard, /handoff & /feedback]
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
2. **Work**: the agent onboards the codebase (`/onboard`), then follows the phase skills (`/scope` → `/architect` → `/develop` → `/check` → `/test` → `/security-audit` → `/document` → `/sync`; `/debug` for bugs; `/handoff` when switching agents or harnesses; `/feedback` for upstream bug reports and feature requests; `/audit` only for a quick `AGENTS.md`-only refresh).
3. **Record**: state transitions are appended to `.workflow/tracker.jsonl` (`forgeflow track add` / `update`), with a per-feature spec scaffolded under `.workflow/plans/NNN-slug.md`.
4. **Recall**: when an agent needs a past decision, it runs `forgeflow search "<query>"` or calls the `context_search` MCP tool instead of loading raw logs into context.
5. **Share & hand off**: because state lives in tracked files, another thread, agent, or clone can answer "where did we stop?" from `.workflow/ACTIVE.md` and `.workflow/tracker.jsonl`. `forgeflow handoff` also reads each installed harness's local session store read-only so an agent in OpenCode can see exactly where Antigravity, Claude Code, Codex, or Copilot stopped and continue from there.
6. **Improve & stay current**: `/feedback` drafts a sanitized, repository-grounded issue for `GNTI-X/forgeflow`, searches existing issues first, and posts only after the user approves the exact title and body (vulnerabilities go to the private advisory form). When a newer release exists, `forgeflow status --compact`, MCP `initialize` instructions / `project_status`, and `forgeflow doctor` tell the agent to ask the user before running `forgeflow update` — updates are never silent.

### What lands in your repo

```text
AGENTS.md                       # your context + managed ForgeFlow block (≤170-line budget)
<agent configs>                 # opencode.json / .mcp.json / .cursor/mcp.json / ...
.workflow/
  config.json                   # project settings, depth, installed agents, indexer mode
  ACTIVE.md                     # auto-generated rolling window (≤120 lines)
  tracker.jsonl                 # append-only event log (scales to 10k+ items)
  design.md                     # real design system / output conventions (/onboard replaces the template)
  scope/scope.md                # living product scope baseline (/onboard, then /scope)
  plans/NNN-slug.md             # per-feature specs
  board.html                    # zero-build static Notice Board
  board-data.js                 # generated board data (gitignored)
  comments.json                 # highlight-to-agent inbox backlog (gitignored)
  HANDOFF.md                    # local cross-harness brief (gitignored)
  index.db                      # BLAKE3 incremental index (gitignored)
  security/                     # private security audit findings (gitignored)
  reviews/                      # private review findings (gitignored)
  .gitignore                    # protects runtime state, inbox, handoff, and private findings
docs/ARCHITECTURE.md            # deep architecture reference written by /onboard
README.md                       # product overview + verified quickstart (/onboard fills gaps)
```

---

## Quick start

### Let your agent set it up

Copy this prompt into any coding agent with shell access (OpenCode, Claude Code, Cursor, Codex, Gemini CLI, Antigravity, Windsurf, Cline, …) from your project root. The agent installs ForgeFlow if needed, runs `forgeflow init`, follows the installed `/onboard` skill, and verifies completion before reporting back:

```text
Set up ForgeFlow in this repository and onboard it end to end. ForgeFlow is the Apache-2.0 workflow CLI and skills suite at https://github.com/GNTI-X/forgeflow. Work autonomously, do not commit or push, and do not change application code.

1. Ensure the CLI is available. Run `forgeflow --version`. If it is missing:
   - macOS/Linux: `curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh`
   - Windows (PowerShell): `irm https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.ps1 | iex`
   - The installers put the binary in `~/.local/bin` (`%USERPROFILE%\.local\bin` on Windows); add that directory to PATH or call the binary by its full path. If installation fails, fall back to `cargo install --git https://github.com/GNTI-X/forgeflow --locked forgeflow`. If you cannot install it, stop and show me the exact error.
2. From the repository root, run `forgeflow init`. It is idempotent and non-destructive: it detects installed coding agents, installs ForgeFlow's skills (including `/onboard`), wires the ForgeFlow MCP server and hooks, adds only its managed block to `AGENTS.md`, and creates `.workflow/`. If it did not install skills for your harness, rerun `forgeflow init --all-agents`.
3. Now execute the installed `/onboard` skill in this session. Read the `onboard/SKILL.md` that `init` installed (for example `.claude/skills/onboard/SKILL.md`, `.opencode/skills/onboard/SKILL.md`, `.cursor/skills/onboard/SKILL.md`, or `.agents/skills/onboard/SKILL.md`) and follow it exactly. In summary:
   - Run `forgeflow onboard --json`, then inspect the repository yourself: manifests, lockfiles, source, routes/schema, config, CI, tests, styles/tokens, docs, and git history.
   - Infer everything the code proves and cite real paths and commands; never invent facts. Ask me at most 5 concise numbered questions for what the code cannot answer, each with your best default. If I do not answer, record explicit assumptions and open questions instead of waiting or guessing.
   - Populate `AGENTS.md` (≤170 lines; leave the `<!-- forgeflow:start -->` / `<!-- forgeflow:end -->` managed block untouched), `README.md` (keep existing voice, content, and attribution), `docs/ARCHITECTURE.md`, `.workflow/design.md`, and `.workflow/scope/scope.md` with detailed, project-specific content. Leave no `TBD`, template/starter text, or empty headings, and never copy `.env` values or secrets into any file.
4. Verify before finishing: `forgeflow onboard --check` must exit 0 (5/5 context files ready) and `forgeflow doctor` must report `Project onboarding complete`. Fix anything flagged and rerun until both pass.
5. Report what you installed, files written or updated, key facts you inferred, questions asked plus assumptions/open questions, and the verification output. End with the recommended next step (`/scope`) and remind me to reload or restart this harness so the newly installed skills and ForgeFlow MCP server load.
```

Nothing is committed or pushed, application code is not modified, and user-authored content outside the managed block in `AGENTS.md` plus existing `README.md` content are preserved. See [docs/AGENT_SETUP.md](docs/AGENT_SETUP.md) for the one-line URL variant, manual steps, what gets added, and troubleshooting.

### Install the binary

Every release ships prebuilt binaries for macOS, Linux, and Windows, so no local compile is needed — including the ONNX-enabled CLI and the native desktop Mission Control app:

```bash
# Default CLI (hash + FTS5 indexer) — Linux / macOS / Windows
curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh
irm https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.ps1 | iex   # Windows PowerShell

# ONNX-enabled CLI (EmbeddingGemma 2 in-process, statically linked; installed as `forgeflow`)
curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh -s -- --onnx
# or: ... | FORGEFLOW_ONNX=1 sh
$env:FORGEFLOW_ONNX = "1"; irm https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.ps1 | iex

# Desktop Mission Control (installed as `forgeflow-desktop`)
curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh -s -- --desktop
$env:FORGEFLOW_DESKTOP = "1"; irm https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.ps1 | iex

# Or via npx (downloads the matching prebuilt native binary + verifies SHA256SUMS)
npx @gnti-x/forgeflow init
FORGEFLOW_ONNX=1 npx @gnti-x/forgeflow init        # ONNX-enabled CLI
npx --package @gnti-x/forgeflow forgeflow-desktop # desktop launcher

# Pin a version or install directory with the shell installer
curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | FORGEFLOW_VERSION=0.1.2 sh

# Or from source
cargo install --path crates/cli
# With in-process EmbeddingGemma 2 ONNX embeddings:
cargo install --path crates/cli --features onnx
```

Installers verify the release's `SHA256SUMS` entry before installing. The default CLI asset is `forgeflow-<target>`, the ONNX build is `forgeflow-onnx-<target>`, and the desktop app is `forgeflow-desktop-<target>` (`.exe` on Windows). On Windows the ONNX build also needs `DirectML.dll`: installers, npx, and `forgeflow update` download the companion `forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll` asset, verify its `SHA256SUMS` entry, and place it beside `forgeflow.exe`.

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

### Onboard a codebase (including repos with no docs)

`forgeflow init` creates the workflow scaffolding; `/onboard` fills it with verified, project-specific truth. In your coding agent run `/onboard` — or start with the deterministic, read-only recon:

```bash
forgeflow onboard                         # readiness + manifests, scripts, languages, tests, CI, env keys, git state
forgeflow onboard --json                  # structured recon for agents and tooling
forgeflow onboard --check                 # non-zero exit until all five context files pass validation
```

`/onboard` is evidence-first: it inspects manifests, source, routes, schema, configs, CI, tests, styles/tokens, and git history, infers everything the repository proves, and asks the user at most five concise questions for what code cannot answer (product intent, target users, non-goals, external constraints). It then writes or updates five files in detail, citing real paths/commands/tokens and never leaving template text behind:

| File | What `/onboard` writes | Guardrail |
| --- | --- | --- |
| `AGENTS.md` | Dense agent index: product summary, verified commands, ownership map, architecture pointers, code-grounded invariants, and gotchas | ≤170 lines; managed block preserved untouched |
| `docs/ARCHITECTURE.md` | Deep reference: component map, request/CLI flows, data model, interfaces, integrations, trust boundaries, failure modes, testing, build/deploy | Size to fit the repo; evidence paths cited |
| `.workflow/design.md` | Real design system from code (tokens, typography, spacing, components, states, accessibility) or real CLI/API/output conventions for non-UI projects | Replaces the `DESIGN.template.md` placeholder completely |
| `.workflow/scope/scope.md` | Living baseline: goal and current state, users, shipped capabilities, constraints/non-goals, candidate next slices, open questions, workflow depth | Read by `/scope` and shown in the context browser as kind `scope` |
| `README.md` | Product overview and verified quickstart; existing good READMEs keep their voice and get only gap-fills or fixes | Never deletes user-authored content or attribution |

**Anti-placeholder validation** is built in (`forgeflow onboard`, `forgeflow status [--compact]`, `forgeflow doctor`, MCP `onboarding_report` and `project_status`). It flags `TBD` tokens, starter/template markers, the untouched design template, a missing ForgeFlow managed block, over-budget `AGENTS.md`, missing files, and files too brief to be real documentation. Unanswered intent becomes an explicit assumption or open question — never silently invented and never left as `TBD`. A greenfield stack runs `/scope` → `/architect` → scaffold → `/onboard`; brownfield repos start with `/onboard` → `/scope`. `/audit` remains as a compatibility fast path when only `AGENTS.md` needs refreshing.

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
| `context_files` | List every discoverable context file the Notice Board and desktop expose (same bounds and kinds); `include_content: true` returns all bounded contents in one call |
| `context_read` | Read one discoverable context file by repository-relative `path`; arbitrary files and path traversal are refused |
| `comments_list` | Read the local highlight-to-agent inbox (`.workflow/comments.json`), filtered by `status` (`open`/`resolved`/`all`), `file`, and `limit` |
| `comments_add` | Add a comment anchored to highlighted text (`file`, `quote`, `body`, optional `author` default `user`) |
| `comments_reply` | Append an agent reply (`id`, `body`, optional `author` default `agent`; `resolve: true` closes the comment in the same call) |
| `comments_resolve` | Move a comment between `open` and `resolved` (default `resolved`) without replying |
| `tracker_query` | Query projected tracker items (optionally filtered by phase) without loading raw JSONL |
| `tracker_log` | Append a tracker event (phase/status/agent/notes) and refresh `ACTIVE.md` + board |
| `project_status` | Compact project health: depth, active/shipped counts, line budgets, onboarding readiness (complete, ready/total, issues, next step), and cached update status (`update.available`, `latest_version`, `release_url`, `notice` telling the agent to ask the user before updating) |
| `onboarding_report` | Read-only onboarding recon: readiness of the five context files (placeholder, template, and budget checks) plus manifests, package scripts, languages, test files, configs, CI workflows, env key names (never values), docs, and git state |
| `handoff_brief` | Read-only cross-harness handoff: latest user request, assistant stopping point, resume hint per local harness (OpenCode, Claude Code, Codex, Antigravity, Copilot) + tracker/git state; `write=true` saves gitignored `.workflow/HANDOFF.md` |
| `board_open` | Refresh the Notice Board, start/reuse the live server in the background, and open it in the user's default browser; optional `tab` (`board|context|history`), `file`, and `item` arguments deep-link to a view, context file, or tracker item drawer |

MCP `initialize` also returns `instructions` covering the project workflow, the `/feedback` approval rule, and — when a newer ForgeFlow release exists — a notice to inform the user and ask whether they want to update before running `forgeflow update`.

If MCP is not connected, every capability has a CLI fallback: `forgeflow search`, `forgeflow index`, `forgeflow track list`, `forgeflow onboard`, `forgeflow status`, `forgeflow context list|show`, `forgeflow comments list|add|reply|resolve`, `forgeflow handoff` for cross-harness continuity, `forgeflow feedback` for upstream issues, `forgeflow update --check`, and `forgeflow board --open` (with `--tab`, `--file`, and `--item` deep links) for the browser view.

---

## Daily workflow

```bash
forgeflow status                          # health + AGENTS.md / ACTIVE.md budgets + onboarding readiness
forgeflow onboard                         # codebase recon + five context files readiness
forgeflow doctor                          # verify managed block, onboarding, budgets, MCP wiring
forgeflow track add "Billing idempotency" --phase architect --agent opencode
forgeflow track update F-001 --phase develop --status in_progress --notes "API done"
forgeflow track list --phase develop
forgeflow track sync                      # regenerate ACTIVE.md + board-data.js + registry
forgeflow context list                    # every context file shared by board, CLI, MCP, desktop
forgeflow context show docs/ARCHITECTURE.md
forgeflow comments list --status open     # highlight-to-agent inbox backlog
forgeflow comments reply c-001 --body "Covered in docs/ARCHITECTURE.md" --resolve
forgeflow board --open                    # start/reuse live board + open it in the browser
forgeflow board --open --file docs/ARCHITECTURE.md  # deep link to Context tab + file
forgeflow board --open --item F-004       # deep link to a tracker item drawer
forgeflow board --serve                    # foreground live Notice Board at http://127.0.0.1:4321
forgeflow handoff                         # where did other local agents/harnesses stop?
forgeflow handoff --write                 # save the gitignored local .workflow/HANDOFF.md brief
forgeflow index                           # BLAKE3 incremental re-index
forgeflow search "idempotency credits"    # hybrid semantic + FTS5 recall
forgeflow upgrade                         # refresh skills, hooks, MCP configs, AGENTS.md, board
forgeflow feedback --kind feature --title "..." --body-file draft.md --print-url  # sanitized GitHub issue draft
forgeflow update --check                  # is a newer release available? (never installs by itself)
forgeflow projects                        # all tracked projects on this machine
```

### Phase & continuity skills

Installed as complete skill directories into each agent's skills directory (the security audit ships its companion reference files and Node.js helper scripts too):

| Skill | Purpose |
| --- | --- |
| `/onboard` | Evidence-first onboarding for any repo (especially undocumented brownfield): infer from code/manifests/CI/tokens/history, ask only what code cannot answer, then populate `AGENTS.md`, `README.md`, `docs/ARCHITECTURE.md`, `.workflow/design.md`, and `.workflow/scope/scope.md` with zero placeholders |
| `/scope` | Turn a request into a scoped spec and plan, grounded in `.workflow/scope/scope.md` |
| `/audit` | Compatibility quick refresh of the lean `AGENTS.md` (≤170 lines) when the other four context files are already solid |
| `/architect` | Design the change, invariants, and file plan before code |
| `/develop` | Implement the approved plan and log progress in the tracker |
| `/check` | Review/verify against the plan and acceptance criteria |
| `/test` | Run/add targeted tests and verify behavior |
| `/security-audit` | Security gate: diff-review a feature/PR; full audit before GA/releases. Findings stay in the gitignored `.workflow/security/` |
| `/document` | Update docs, plans, and context truths |
| `/sync` | Reconcile `AGENTS.md`, `ACTIVE.md`, specs, and incrementally re-index |
| `/debug` | Systematic bug investigation and fix loop |
| `/handoff` | Check where another local harness stopped (OpenCode, Claude Code, Codex, Antigravity, Copilot) and continue from its exact stopping point; keep handoff notes local |
| `/feedback` | Draft a repository-grounded, sanitized upstream bug report or feature request for `GNTI-X/forgeflow`; search existing issues first, show the exact title/body, submit only after explicit user approval (via `gh` or a prefilled GitHub form), and route vulnerabilities to the private security advisory form |

### Where the security audit fits

`/security-audit` is a **merge and release gate**, not the evidence-first codebase onboarding that `/onboard` performs:

- **Feature/PR change**: run `/security-audit` in **diff-review** mode after `/test` and `/check review`, before `/document` and merge. It reviews only the change, in one bounded read-only pass.
- **GA / release / large feature**: run a **full audit** to establish a baseline, then use diff review against that baseline for later changes. Six-phase audits are available when you explicitly need sandboxed reproduction or a coverage ledger.
- **Findings are private**: ForgeFlow creates `.workflow/.gitignore` with `security/` and `reviews/`, so reports, baselines, SARIF/JSON files, and sensitive review notes are never committed. `forgeflow doctor` verifies the ignore rules. Only record that an audit ran and its non-sensitive outcome in the tracker.

The bundled skill is Cloudflare's MIT-licensed [`security-audit`](https://github.com/cloudflare/security-audit-skill) skill, pinned and vendored with its license and a small ForgeFlow integration note; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

---

## Updates & upstream feedback

ForgeFlow checks GitHub Releases for a newer version at most once every 24 hours (cached in `~/.cache/forgeflow/update-check.json`, with a short failure retry window). It **never updates silently**: when a newer release exists, the notice tells the coding agent to inform the user and ask before updating.

- **Where notices appear**: `forgeflow status --compact` (used by the Claude Code `SessionStart` hook), `forgeflow doctor`, MCP `initialize` instructions, and the MCP `project_status` result (`update.available`, `update.latest_version`, `update.release_url`, `update.notice`). The managed block in `AGENTS.md` states the same rule: ask the user first, never update without approval.
- **Updating**: after the user approves, `forgeflow update` downloads the matching release asset (the ONNX asset when the running binary was built with the `onnx` feature, otherwise the default CLI), verifies its `SHA256SUMS` entry, and atomically replaces the installed binary (on Windows ONNX builds it also verifies and installs the companion `DirectML.dll` beside the executable); then run `forgeflow upgrade` to refresh embedded skills, hooks, MCP configs, `AGENTS.md`, `ACTIVE.md`, and `board.html`.
- **Checking manually**: `forgeflow update --check [--json]` reports whether a newer release exists without installing it. `forgeflow update --force` reinstalls the latest release (same version) without ever downgrading to an older cached version.
- **Opting out / custom feeds**: set `FORGEFLOW_DISABLE_UPDATE_CHECK=1` to skip automatic checks, and `FORGEFLOW_UPDATE_FEED` to point at another GitHub Releases API, npm registry `latest`, or plain-version feed.

### Upstream feedback

`/feedback` (the 13th embedded skill) and `forgeflow feedback` prepare bug reports and feature requests for `GNTI-X/forgeflow`:

```bash
# Draft and inspect the prefilled GitHub form URL (nothing is posted)
forgeflow feedback --kind feature --title "Add ..." --body-file /tmp/feedback.md --print-url
forgeflow feedback --kind bug --title "Crash on ..." --body-file - --json   # read the draft from stdin

# After showing the user the exact title/body and getting explicit approval:
forgeflow feedback --kind bug --title "Crash on ..." --body-file /tmp/feedback.md --submit   # via gh
forgeflow feedback --kind feature --title "Add ..." --body-file /tmp/feedback.md --open     # prefilled browser form
```

- **Repository-grounded & sanitized**: the skill starts from real command output, installed version, install method, platform, and code references. The helper rejects missing or unknown template sections, invalid dropdown choices, and obvious secrets (GitHub/npm/Slack tokens, cloud keys, API keys, private key blocks). Review the draft for private repo names, customer data, internal hostnames, and `.env` values before submitting.
- **Duplicate search first**: the skill searches existing issues with `gh issue list --repo GNTI-X/forgeflow --state all --search "<keywords>" --limit 20` and links matching threads instead of filing duplicates.
- **Explicit approval before posting**: never submits, opens, or posts without the user approving the exact final title and body. `--open` prefills the GitHub issue form in the browser (the user clicks Submit); `--submit` runs `gh issue create --repo GNTI-X/forgeflow` and prints the created issue URL.
- **Private security routing**: vulnerabilities must never go into a public issue. Report them at <https://github.com/GNTI-X/forgeflow/security/advisories/new> with the affected version, impact, and minimal reproduction.
- **Template validation**: section headings must match `.github/ISSUE_TEMPLATE/feature_request.yml` or `bug_report.yml`; bug drafts autofill `forgeflow <version>` and `<os> <arch>` when omitted, and drafts too long for a URL fall back to a title-only form URL (use `--submit` for the full body).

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

> Note: the default prebuilt release binary uses the hash + FTS5 fallback. The release also ships `forgeflow-onnx-<target>` (Linux x86_64/ARM64, macOS ARM64, Windows x64; no Intel macOS build from upstream `ort-sys`) with EmbeddingGemma 2 ONNX Runtime statically linked in — install it with `install.sh --onnx` / `install.ps1 -Onnx` (or `FORGEFLOW_ONNX=1`), `FORGEFLOW_ONNX=1 npx @gnti-x/forgeflow ...`, or `cargo install --path crates/cli --features onnx`. On Windows the DirectML build loads `DirectML.dll` at runtime, so `install.ps1`, npx, and `forgeflow update` also fetch and verify the companion `forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll` asset next to `forgeflow.exe`. Check model readiness with `forgeflow doctor`.

---

## Context browser, recall & highlight-to-agent inbox

Every surface — Notice Board, desktop Mission Control, CLI, and MCP — reads the same bounded set of **context files**, so a person can highlight a passage and leave a note that the next agent picks up without pasting logs into chat.

### Context files (shared by board, CLI, MCP, desktop)

- **Discovered set**: `.workflow/ACTIVE.md`, `AGENTS.md`, `.workflow/design.md`, `.workflow/scope/scope.md`, `design.md`, root `README.md`, `.workflow/HANDOFF.md`, `.workflow/plans/*.md` (excluding `template.md`), markdown/text files under `docs/` and `.workflow/plans/`, and tracker `spec_path` files. Kinds are `active`, `agents`, `design`, `scope`, `readme`, `handoff`, `plan`, `doc`, or `spec`.
- **Bounded and safe**: at most **48 files**; each read is capped at **64 KiB** (larger files are marked `truncated`); paths are normalized repository-relative; `.git`, `node_modules`, `target`, `dist`, `build`, `vendor`, `licenses`, `__pycache__`, and hidden subdirectories are skipped; symlinks are refused in every path component. `..`, absolute paths, NUL bytes, and files outside the discovered set are rejected.
- **CLI**: `forgeflow context list [--json]` prints path, kind, line count, bytes, and truncation; `forgeflow context show <path> [--json]` prints one file.
- **MCP**: `context_files` returns metadata for every file (`include_content: true` returns all bounded contents at once) and `context_read` returns one file by path — enough for an agent to read all context in one or two calls.

### Highlight-to-agent comment inbox

- **Leaving a note**: on the Notice Board or desktop Context tab, select any passage in the rendered paper and submit the **Comment on selection** composer (optional name, default author `user`). The highlighted quote and note are stored locally; **Copy for agent** produces a ready-to-paste prompt with file, quote, thread, and the MCP reply hint.
- **Working the inbox**: filter **All / Open / Resolved**, reply inline (default author `agent`), mark resolved or reopen, and watch the open-count badge on the Context tab and Notice Board rail. Items sort open-first, then newest activity; the desktop app polls `.workflow/comments.json` and the selected context file, and the live board polls `/api/state` every 3s.
- **Storage**: `.workflow/comments.json` — a local, pretty-printed JSON array (gitignored through `.workflow/.gitignore`, written atomically, up to 500 comments; quote ≤4,000 chars, body ≤8,000 chars, author ≤60 chars). IDs look like `c-001`; replies look like `c-001-r-001`.
- **Agent loop**: `comments_list` (`status: "open"`) → `context_read` for the file and quote → `comments_reply` with `resolve: true` (or CLI `forgeflow comments reply c-001 --body "..." --resolve`). Everything stays on disk in the repo, so any harness sees the same backlog.

```bash
forgeflow context list
forgeflow context show docs/ARCHITECTURE.md
forgeflow comments list --status open --file docs/ARCHITECTURE.md
forgeflow comments add docs/ARCHITECTURE.md --quote "Event sourcing powers the billing ledger." --body "Does this cover refunds too?"
forgeflow comments reply c-001 --body "Yes — see the Decisions section." --author opencode --resolve
forgeflow comments resolve c-001 --status open   # reopen
```

### Deep links

- **Browser / CLI / MCP**: `?tab=board|context|history&file=<context path>&item=<tracker id>`; the same parameters are accepted after `#` (e.g. `#?tab=context&file=docs/ARCHITECTURE.md`) and query parameters win when both are present. `--file` implies the Context tab, `--item` implies Board, and both together open the item drawer over the context view. Unknown tabs, missing files, or missing tracker items show an error toast/notice instead of failing silently.
  - `forgeflow board --open --file docs/ARCHITECTURE.md`
  - `forgeflow board --open --item F-004`
  - `forgeflow board --serve`, then open `http://127.0.0.1:4321/?tab=context&file=docs%2FARCHITECTURE.md`
  - MCP `board_open` accepts the same `tab`, `file`, and `item` arguments and validates them before opening the browser.
- **Live HTTP API** (`forgeflow board --serve`):
  - `GET /api/state` — full `BoardState`: project, items, `active_md`, `context_files`, `comments`, and `open_comments`.
  - `GET /api/context?path=<relative path>` — one `ContextFile`.
  - `GET /api/comments?status=open|resolved|all&file=<path>&limit=<n>` — filtered inbox list.
  - `POST /api/comments` — JSON body with `action: "add" | "reply" | "resolve"`; returns `{ "comment": …, "state": … }` and rewrites the static board. Requires `Content-Type: application/json` (415 otherwise), rejects bodies over 160 KiB, and rejects any non-loopback `Origin` with 403. Responses carry `Cache-Control: no-store`.
  - `GET /board-data.js` — dynamic `window.__FORGEFLOW_DATA__ = …` script used by the static board.

---

## Mission Control: Notice Board & desktop dashboard

Both interfaces share one warm-charcoal visual system — an ambient orange/indigo glow, a project rail with an `AGENTS.md` budget meter, a violet hero with an in-flight pulse card, four stat cards (Open work, Shipped, `AGENTS.md` budget, Context indexer), five phase columns with charcoal cards for open work and pastel peach/coral/lavender/mint cards for in-progress, blocked, accepted, and done work.

### Notice Board (web / CLI)

![ForgeFlow Notice Board — Mission Control](docs/screenshots/board-mission-control.png)

- **Static board**: `.workflow/board.html` is a single self-contained offline file (embedded Manrope + Space Grotesk fonts, no CDN) written by `init`, `track`, `sync`, and `upgrade`.
- **Agent-triggered browser view**: `forgeflow board --open` (or the `board_open` MCP tool) refreshes board data, starts or reuses a background live server, and opens the Notice Board in the default browser. Use it whenever a user asks to "show me the board", "open the dashboard", or "see what is going on".
- **Live server**: `forgeflow board --serve --port 4321` (add `--open` to open the browser too) serves the board plus `GET /api/state` (polled every 3s, preserving filters, search, the open drawer, selected context file, and inbox), `GET /api/context?path=`, `GET /api/comments`, `POST /api/comments` (`action: add|reply|resolve`), and dynamic `/board-data.js`. See [Context browser, recall & highlight-to-agent inbox](#context-browser-recall--highlight-to-agent-inbox) for the API contract and safety rules.
- **Board features**: five-column kanban with horizontal scroll on narrow screens, pill phase filters, a status filter, clear-filters action, multi-token search (`/`), a right-side task detail drawer (`Esc` to close), a date-grouped History timeline, live connection indicator, refresh button, and a New task modal (`n`) that builds a copyable `forgeflow track add ...` command with live preview.
- **Context tab & inbox**: a three-column browser — searchable file rail, cream-paper rendered context file, and a side column with selected-file details and the **Agent inbox** (filter All/Open/Resolved, reply, resolve/reopen, copy for agent). Highlight any passage in the paper to open the comment composer; open comments badge the Context tab in the rail. Static boards prompt you to run `forgeflow board --open` for live commenting.
- **Deep links**: `?tab=board|context|history&file=<context path>&item=<tracker id>` (the same parameters after `#` also work); CLI `--file`/`--item`/`--tab` and MCP `board_open` build these links. The live UI keeps the URL in sync as you switch files, open items, or change tabs, so views are shareable.
- **Mobile-ready**: below 860px the icon rail becomes a bottom bar, filters scroll inside their own container, and the kanban snaps column by column. On the Context tab the side column drops under the paper below 1160px, and below 900px the file rail becomes a horizontal scroller with the paper and side panel stacked.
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
- **Tabs** — Board, History (day-grouped UTC timeline), and Context (three-column layout: searchable context-file rail, cream-paper markdown viewer, and a side column with budget, selected-file metadata, and the Agent inbox). Context data is read directly from ForgeFlow's core modules, so the desktop sees the same files and comments as the web board, CLI, and MCP. Polling watches `tracker.jsonl`, `.workflow/comments.json`, and the selected context file, with an open-comment badge on the Context tab.
- **Highlight-to-agent inbox** — drag-select text in the paper to open the floating **Comment on selection** composer pinned to the bottom of the viewport (content never reflows); submit to add to the inbox or clear with the button/`Esc`. Inbox cards filter All/Open/Resolved, open a single inline reply editor (default author `agent`), resolve/reopen, jump to the source file, and **Copy for agent** builds a prompt with the MCP reply hint. Drafts clear on file and project switches.
- **Deep links** — `--tab board|history|context`, `--file <context path>`, and `--item <tracker id>` open the app directly on a view, file, or task drawer (`--file` implies Context, `--item` implies Board; both open the drawer over the viewer). Invalid tabs, missing files, or missing items show a dismissible notice instead of failing silently.
- **Task detail drawer** — click any card or history row (or deep-link with `--item`) for ID, phase, status, agent, notes, spec path, tracker ID, and UTC timestamps.
- **Keyboard shortcuts** — `/` focuses search (file filter on Context), `1`/`2`/`3` switch Board/History/Context, `R` refreshes, `n` clears filters and returns to the board, and `Esc` unwinds the topmost surface in order: task drawer → reply editor → held quote → notice (works even while an input is focused).
- **Screenshots without a display** — `--snap <png> --scene <default|drawer|filtered|history|context|inbox|empty> --size 1440x1000`; launch deep-link flags work with `--snap` too.

Prebuilt desktop binaries are published with every release (`forgeflow-desktop-<target>`, `.exe` on Windows) for Linux x86_64, macOS arm64/x64, and Windows x64:

```bash
# No local compile needed
curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh -s -- --desktop
npx --package @gnti-x/forgeflow forgeflow-desktop

# Or from source
cd desktop && cargo run
# Isolated registry/screenshots:
XDG_CONFIG_HOME=/tmp/forgeflow-demo-config cargo run -- --snap /tmp/desktop.png --scene default
# Deep-link straight to a context file or tracker item:
cargo run -- --tab context --file docs/ARCHITECTURE.md
cargo run -- --item F-004
```

| Desktop task drawer | Desktop Context | Desktop inbox & composer |
| --- | --- | --- |
| ![Desktop drawer](docs/screenshots/desktop-task-drawer.png) | ![Desktop context](docs/screenshots/desktop-context.png) | ![Desktop inbox](docs/screenshots/desktop-inbox.png) |

| Desktop filtered board | Desktop History | Desktop empty state |
| --- | --- | --- |
| ![Desktop filtered](docs/screenshots/desktop-filtered.png) | ![Desktop history](docs/screenshots/desktop-history.png) | ![Desktop empty](docs/screenshots/desktop-empty.png) |

**Environment override**: set `FORGEFLOW_BROWSER=firefox` (or another launcher) to choose the browser used by `--open`. On headless machines the CLI prints the live URL instead of failing silently.

---

## CLI reference

| Command | Description |
| --- | --- |
| `forgeflow init` | Initialize skills, `AGENTS.md` block, MCP configs, hooks, tracker, board, optional indexer |
| `forgeflow connect` | Wire/re-wire MCP config into detected or chosen agents (`--agents`, `--all-agents`, `--global`) |
| `forgeflow mcp` | Run the MCP stdio server |
| `forgeflow status [--compact]` | Show project health, onboarding readiness, and an update notice (telling the agent to ask the user) when a newer release exists; `--compact` is used by session-start hooks |
| `forgeflow onboard [--json] [--check]` | Read-only codebase recon (manifests, scripts, languages, tests, CI, configs, env key names, docs, git) + five-file onboarding readiness; `--check` exits non-zero until complete |
| `forgeflow doctor` | Check managed block, onboarding readiness, line budgets, private ignores, MCP config wiring, indexer state, and update availability |
| `forgeflow upgrade` | Idempotently refresh skills, hooks, MCP configs, `AGENTS.md`, `ACTIVE.md`, board (does not replace the binary) |
| `forgeflow update [--check] [--force] [--json]` | Ask-before-update binary updater: checks for a newer release and, with user approval, downloads the matching asset, verifies `SHA256SUMS`, and replaces the running binary (plus `DirectML.dll` for Windows ONNX builds). `--check` only reports; `--force` reinstalls the latest |
| `forgeflow feedback --kind feature\|bug --title T (--body B \| --body-file F) [--print-url] [--open] [--submit] [--json]` | Validate and sanitize an upstream issue draft matching the GitHub issue form, build a prefilled form URL, open it in the browser, or submit after explicit user approval with `gh` |
| `forgeflow track add <title>` | Create item + spec plan (`--phase`, `--agent`, `--notes`, `--with-plan`) |
| `forgeflow track update <id>` | Update phase/status/notes/agent (preserves omitted fields) |
| `forgeflow track list` | List projected items, optionally `--phase` |
| `forgeflow track sync` | Regenerate `ACTIVE.md`, `board-data.js`, project registry |
| `forgeflow board [--open] [--serve] [--port N] [--tab T] [--file PATH] [--item ID]` | Write static board, open the live board in the browser (background server), or serve live HTTP in the foreground; deep-link to a tab, context file, or tracker item drawer |
| `forgeflow context list [--json]` | List discoverable context files with kind, line count, size, and truncation flag |
| `forgeflow context show <path> [--json]` | Print one context file by repository-relative path (`--json` includes metadata + content) |
| `forgeflow comments list [--status open\|resolved\|all] [--file PATH] [--limit N] [--json]` | List the highlight-to-agent inbox (open items first, newest activity within each group) |
| `forgeflow comments add <file> --quote Q --body B [--author NAME]` | Add a comment anchored to highlighted text (default author `user`) |
| `forgeflow comments reply <id> --body B [--author NAME] [--resolve]` | Append a reply (default author `agent`) and optionally resolve |
| `forgeflow comments resolve <id> [--status resolved\|open]` | Resolve or reopen a comment without replying |
| `forgeflow index [--quiet]` | BLAKE3 incremental re-index |
| `forgeflow search <query> [--limit N] [--code]` | Hybrid search across indexed context |
| `forgeflow projects` | List all ForgeFlow projects registered on this machine |
| `forgeflow handoff [--write] [--json] [--harness names] [--limit N] [--all-projects]` | Cross-harness brief from local agent session stores + tracker/git; `--write` saves gitignored `.workflow/HANDOFF.md` |

Global flag: `forgeflow --dir <path> <command>` targets a project directory from anywhere.

---

## Repository layout

| Path | Contents |
| --- | --- |
| `crates/core` | Pure Rust workflow engine: agent detection/installation, MCP config + hook merging, `AGENTS.md` injection, deterministic onboarding recon + anti-placeholder readiness checks, sharded tracker, project registry, static board generation, shared context-file discovery/reader, highlight-to-agent comment backlog, read-only harness session adapters and cross-harness handoff briefs |
| `crates/indexer` | BLAKE3 incremental SQLite vector + FTS5 store, EmbeddingGemma 2 ONNX runtime (`feature = "onnx"`), MCP stdio server |
| `crates/cli` | The `forgeflow` binary; embeds `assets/` via `include_dir` |
| `assets/` | Canonical `SKILL.md` workflows (13 skills including `/onboard`, `/handoff`, and `/feedback`), the vendored Cloudflare `security-audit` skill, `AGENTS.md` / design templates, hooks, `board.html` |
| `docs/` | [Agent setup prompt](docs/AGENT_SETUP.md), release checklist, third-party license texts, screenshots |
| `desktop/` | Optional `anomalyco/rune` multi-project Mission Control dashboard with the shared context browser and comment inbox (excluded from default workspace build) |
| `npm/` | Thin `npx` launchers (`forgeflow` and `forgeflow-desktop`) that verify `SHA256SUMS` and run prebuilt binaries |
| `scripts/` | `install.sh` and `install.ps1` release downloaders |
| `.github/workflows/` | CI (fmt, clippy, tests on Linux/macOS/Windows) and tag-triggered release builds |

## Releases, packages & verification

- **GitHub Releases** are cut from `v*` tags via [`.github/workflows/release.yml`](.github/workflows/release.yml): default CLI (`forgeflow-<target>`) for Linux x86_64/ARM64, macOS ARM64/x86_64, and Windows x86_64; ONNX-enabled CLI (`forgeflow-onnx-<target>`) for Linux x86_64/ARM64, macOS ARM64, and Windows x86_64 (upstream `ort-sys` has no Intel macOS ONNX Runtime build), plus the Windows DirectML runtime (`forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll`, installed as `DirectML.dll`); and desktop Mission Control (`forgeflow-desktop-<target>`) for Linux x86_64, macOS ARM64/x86_64, and Windows x86_64 — plus `SHA256SUMS` and auto-generated release notes. The embedded ONNX Runtime is statically linked into each `forgeflow-onnx-*` binary.
- **Installers** (`scripts/install.sh`, `scripts/install.ps1`) support `FORGEFLOW_VERSION` (e.g. `0.1.2` or `v0.1.2`), `--onnx`/`-Onnx` (or `FORGEFLOW_ONNX=1`), and `--desktop`/`-Desktop` (or `FORGEFLOW_DESKTOP=1`), and verify the `SHA256SUMS` entry before installing. On Windows `-Onnx` also installs the verified `DirectML.dll` beside `forgeflow.exe`.
- **npm launchers**: `@gnti-x/forgeflow` downloads the matching release binary (verifying `SHA256SUMS`) and caches it under `~/.cache/forgeflow/v<version>/`; set `FORGEFLOW_ONNX=1` to run the ONNX asset (on Windows the launcher also caches the verified `DirectML.dll` beside it). The package also exposes the `forgeflow-desktop` bin for the desktop app.
  - **GitHub Packages** (automatic on every release): `npm install -g @gnti-x/forgeflow --registry=https://npm.pkg.github.com` (with a `read:packages` token, or `GITHUB_TOKEN` in Actions).
  - **npmjs** (automatic via npm trusted publishing / OIDC): `npx @gnti-x/forgeflow init`.
- **Versioning**: SemVer; `Cargo.toml` (`[workspace.package].version`), `desktop/Cargo.toml`, `npm/package.json`, and the release tag are enforced to match by `scripts/check-versions.sh`. Use `scripts/bump-version.sh <x.y.z>` to bump all three and refresh both lockfiles.
- **Release process**: see [docs/RELEASING.md](docs/RELEASING.md). GitHub Packages publishing uses the workflow's `GITHUB_TOKEN`; npmjs publishing uses npm trusted publishing (OIDC) from the `release.yml` workflow, with no stored npm token.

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
