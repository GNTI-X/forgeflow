# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1] - 2026-12-20

### Added

- **Desktop tabbed Build Plan | Progress Tracker dialog** (`desktop/src/`): added a **Plan** (`P`) button in the topbar (shortcut `p`, dismiss with `Esc` or backdrop click) opening a single tabbed modal with **Build Plan** (`build-plan.md`) and **Progress Tracker** (phased milestone summary with progress counts and checkmarks), plus an **Open full file in Context** button.

### Fixed

- **Desktop Context independent scrolling** (`desktop/src/view.rs`, `desktop/src/panels.rs`): disabled outer `page` scrolling on `Tab::Context` and gave the left file rail, middle cream paper viewer, and right sidebar independent full-height scroll containers so reading long files never scrolls the entire page away.

## [0.2.0] - 2026-12-20

### Added

- **Hybrid Context & Roadmap Engine (`F-015`)**: combines ForgeFlow's bounded agent memory (`AGENTS.md <= 170L`, `ACTIVE.md <= 120L`, `tracker.jsonl`, incremental BLAKE3 + FTS5/ONNX search) with the human-readable `context/` book workflow (`build-plan.md`, phased `progress-tracker.md`, modular `ui-*.md` and `*-plan.md` docs).
  - **Native `context/` adoption**: `ProjectConfig::context_dir` and `resolved_context_dir()` auto-detect top-level `context/` directories; `init --context-dir <dir>` supports explicit opt-in for greenfield repos. `onboarding.rs` accepts `context/architecture.md`, `context/ui-tokens.md`, `context/ui-context.md`, `context/project-overview.md`, and `context/progress-tracker.md` without forcing duplication. `crates/indexer/src/store.rs` incrementally indexes `context/` (and custom `context_dir`).
  - **Smart categorization & large-file section reader**: raised `CONTEXT_FILE_LIMIT` to `96`, added `HeadingAnchor` markdown TOC scanning (capped at 200 headings across full files), smart `classify_context_kind()` (`build-plan`, `roadmap`, `rules`, `design`, `scope`, `plan`), and `read_context_section()` exposed via `forgeflow context section <path> --heading <text>` and `GET /api/context?path=...&heading=...`.
  - **Dual-layer tracking**: added `assets/templates/BUILD_PLAN.template.md`, optional `TrackerEvent::milestone`, `status = "deferred"`, `build_plan_path()`, `progress_tracker_path()`, `ensure_build_plan()`, `group_items_by_milestone()`, and non-destructive managed-marker `sync_progress_tracker_md()` (preserves hand-authored prose). Added `--milestone` to `forgeflow track add`/`update` and a 1-line `Build Plan` pointer in `ACTIVE.md`.
  - **Roadmap & Build Plan view (Web + Desktop)**: extended `BoardState` with `build_plan_path`, `build_plan_md`, `progress_tracker_path`, and `milestones` (`MilestoneSummary`). Added the **Roadmap** tab, grouped Context file rail (`Core`, `Build & Roadmap`, `Design & UI`, `Rules & Standards`, `Feature Plans`, `Docs`), and `#section-jump` dropdown for files > 64 KiB in `assets/board.html`, plus `Tab::Roadmap`, `--tab roadmap`, Roadmap panel, and grouped Context sidebar in `desktop/`.
  - **Skills & managed router block**: aligned `AGENTS.managed-block.md`, `/onboard`, `/architect`, and `/sync` with `build-plan.md`, `--milestone`, and on-demand section reads.

## [0.1.3] - 2026-12-19

### Added

- **Notice Board UX toggles & layout controls** (`assets/board.html`):
  - **Expand columns / Scroll columns** toggle (`#toggle-colmode-btn`, persisted in `localStorage` as `ff-col-mode`) lets users switch between independently scrollable viewport-fitted columns and full-height expanded columns.
  - **Compact / Full cards** toggle (`#toggle-density-btn`, persisted as `ff-card-density`) defaults to compact 2-line cards (click to open drawer) with one-click expansion to full note previews.
  - **Minimize top / Expand top** toggle (`#toggle-header-btn`, persisted as `ff-header-collapsed`) collapses `.hero` and `.stats` into a slim summary strip.
- **Project tags (`F-012`)**: optional backwards-compatible `tags: Vec<String>` on `RegisteredProject` (`crates/core/src/registry.rs`), exposed in `GET /api/projects`, and rendered in `#project-switcher`.
- **`/onboard` Notice Board seeding (`F-011`)**: `assets/skills/onboard/SKILL.md` now seeds empty trackers with verified shipped milestones from git history/releases and real candidate next slices from `scope.md`.
- **Self-hosted ForgeFlow memory (`F-013`)**: added `docs/ARCHITECTURE.md`, shared `.workflow/` tracking files, and `.workflow/comments.json` in `.gitignore`.

### Fixed

- **Column scroll-reset during live polling**: `stateSignature()` strips volatile `updated_at` and `renderBoard()` preserves each column's `.col-cards.scrollTop` across refreshes.

## [0.1.2] - 2026-12-19

### Added

- **`/feedback` skill + `forgeflow feedback` helper**: the 13th embedded skill drafts repository-grounded upstream bug reports and feature requests for `GNTI-X/forgeflow`, searches existing issues first (`gh issue list --repo GNTI-X/forgeflow --state all --search ...`), and requires explicit user approval of the exact title and body before posting. `forgeflow feedback --kind feature|bug --title ... (--body ... | --body-file <path|->)` validates the `###` sections against `.github/ISSUE_TEMPLATE/{feature_request,bug_report}.yml`, enforces dropdown choices (`Area`, install method), normalizes `feat:`/`bug:` title prefixes, autofills bug version and OS/architecture, rejects obvious secrets (GitHub/npm/Slack tokens, cloud/API keys, private key blocks) with private advisory guidance, renders a prefilled GitHub issue-form URL (`--print-url`, `--open`, title-only fallback when the draft is too long for a URL), emits JSON (`--json`), and submits only on explicit `--submit` via `gh issue create`. Security vulnerabilities are routed to the private advisory form (<https://github.com/GNTI-X/forgeflow/security/advisories/new>) and never to public issues.
- **Ask-before-update notifications**: new `forgeflow-core::update` module performs a cached GitHub Releases check (24h success TTL, short failure retry, `~/.cache/forgeflow/update-check.json`, `curl` with a 2s timeout, SemVer comparison, `FORGEFLOW_UPDATE_FEED`/`FORGEFLOW_CACHE_DIR`/`FORGEFLOW_DISABLE_UPDATE_CHECK` overrides). When a newer release exists, an agent-facing notice tells the coding agent to inform the user and ask whether to update — never updating silently — and appears in `forgeflow status --compact`, `forgeflow doctor`, MCP `initialize` `instructions`, and MCP `project_status` (`update.available`, `latest_version`, `release_url`, `notice`). The `AGENTS.md` managed block states the same approval rule.
- **`forgeflow update [--check] [--force] [--json]`**: user-approved binary updater. Downloads the matching release asset (ONNX asset when the running binary was built with `--features onnx`, default CLI otherwise), verifies the asset against the release `SHA256SUMS` (SHA-256 via `sha2`), and atomically replaces `current_exe` (`.old.exe` swap-and-restore on Windows), with clear guidance for read-only install directories. `--check` reports availability only; `forgeflow upgrade` remains the project assets refresh.
- **Prebuilt ONNX release assets**: the release workflow now builds `forgeflow-onnx-<target>` for Linux x86_64/aarch64, macOS arm64 (CoreML), and Windows x64 (DirectML) (`--features onnx`, ONNX Runtime statically linked via `ort-sys`; no Intel macOS ONNX build because upstream `ort-sys` 2.0.0-rc.13 has no `x86_64-apple-darwin` runtime), so users no longer need a slow local ONNX compile.
- **Prebuilt desktop release assets**: the release workflow builds `forgeflow-desktop-<target>` for Linux x86_64, macOS arm64/x64, and Windows x64 from `desktop/` and publishes it with the release; `SHA256SUMS` now covers all default, ONNX, and desktop assets.
- **Installer & npx support for the new assets**: `scripts/install.sh` (`--onnx`, `--desktop`, `FORGEFLOW_ONNX`, `FORGEFLOW_DESKTOP`), `scripts/install.ps1` (`-Onnx`, `-Desktop`, matching env vars), and the npm launchers (`FORGEFLOW_ONNX=1`, new `forgeflow-desktop` bin + `bin/forgeflow-desktop.js`) download the right prebuilt asset and verify its `SHA256SUMS` entry (Node `crypto` SHA-256; checksum mismatch or missing manifest aborts).
- **Release/agent docs**: README, `docs/AGENT_SETUP.md`, `docs/RELEASING.md`, `desktop/README.md`, `npm/README.md`, `llms.txt`, and `AGENTS.md` document the feedback flow, update approval behavior, prebuilt ONNX/desktop assets, installer flags, and 13 embedded skills; the managed `AGENTS.md` block now tells agents how to handle update notices and upstream feedback.

### Changed

- `npm/package.json` now exposes the `forgeflow-desktop` binary and includes `bin/forgeflow-desktop.js` in the published files; launchers cache binaries under `~/.cache/forgeflow/v<version>/` (CLI) and `desktop-v<version>/` (desktop).
- `status`, `doctor`, and MCP `project_status` include update awareness; MCP `initialize` returns `instructions` describing the workflow, feedback approval rule, and any available update.

## [0.1.1] - 2026-12-19

### Added

- **Public npm launcher & trusted publishing**: `@gnti-x/forgeflow` is published on npmjs, so `npx @gnti-x/forgeflow init` works without auth; `0.1.1` is the first release published through npm trusted publishing (OIDC), replacing the optional `NPM_TOKEN` secret path.
- **Copy-paste agent setup prompt**: [`docs/AGENT_SETUP.md`](docs/AGENT_SETUP.md) and the README **Let your agent set it up** section provide a self-contained prompt that installs ForgeFlow if needed, runs `forgeflow init`, follows the installed `/onboard` skill to populate all five context files, and verifies `forgeflow onboard --check` before reporting back. Includes a one-line URL variant, manual setup commands, what gets added to the repo, troubleshooting, and a root [`llms.txt`](llms.txt) for agent entry.
- **Evidence-first codebase onboarding**: new `/onboard` skill (12th skill) plus deterministic `forgeflow onboard [--json] [--check]` recon and readiness checks. `/onboard` inspects manifests, source, config, CI, tests, styles/tokens, and git history; infers everything the repository proves; asks the user at most five concise questions for non-inferable product intent/users/non-goals/constraints; then populates `AGENTS.md`, `README.md`, `docs/ARCHITECTURE.md`, `.workflow/design.md`, and `.workflow/scope/scope.md` with verified, project-specific detail. Validation flags `TBD` tokens, starter/template markers, untouched design templates, missing managed blocks, over-budget `AGENTS.md`, missing files, and too-brief files; `--check` exits non-zero until complete. `/audit` remains as a lean compatibility refresh for `AGENTS.md`-only work.
- **Onboarding surface everywhere**: `forgeflow status [--compact]` and `forgeflow doctor` show onboarding readiness; MCP adds `onboarding_report` (read-only structured recon: manifests, package scripts, languages, test counts, configs, CI, env key names with values never read, docs, git state) and extends `project_status` with `onboarding_complete`, `onboarding_ready`, `onboarding_total`, `onboarding_issues`, and `onboarding_next_step`. `forgeflow init` and brownfield `.workflow/ACTIVE.md` now direct users to `/onboard`; starter `AGENTS.md` and `DESIGN.template.md` carry explicit onboarding/template markers.
- **Scope context file**: `.workflow/scope/scope.md` is discovered as kind `scope` across CLI, Notice Board, desktop Context tab, and MCP; `/scope` builds on the `/onboard` baseline.
- **Cross-harness continuity**: `forgeflow handoff` (plus MCP `handoff_brief` and the `/handoff` skill) builds a local brief of where work stopped across ForgeFlow and every installed coding harness — OpenCode, Claude Code, Codex, Antigravity desktop & CLI, and GitHub Copilot — read-only from their native session stores. It surfaces the last user request, assistant stopping point, workspace, artifacts, resume hint, tracker priority items, and git state; `--write` saves a gitignored `.workflow/HANDOFF.md`, and `--harness` / `--all-projects` cover work started in another directory.
- `forgeflow board --open` starts/reuses the live Notice Board server in the background and opens it in the default browser; `board --serve --open` opens the browser in foreground mode.
- New `board_open` MCP tool so agents can immediately show the user the Notice Board/status report in their browser when asked ("show me what is going on").
- `FORGEFLOW_BROWSER` override and headless-safe URL fallback for browser launching; live `/board-data.js` is now generated dynamically.
- Bundled Cloudflare's MIT-licensed [`security-audit`](https://github.com/cloudflare/security-audit-skill) skill as `/security-audit`, installed recursively with all companion references and Node.js helper scripts.
- Security gate in the phase workflow: diff review after `/test` and `/check review`, before `/document`/merge; full audit before GA/releases or on explicit request.
- `forgeflow init` / `upgrade` now create `.workflow/security/` and `.workflow/.gitignore`, keeping security reports, baselines, review findings, index state, and board data out of git; `forgeflow doctor` verifies the private-findings ignore rules.
- **Shared context browser**: the Notice Board, desktop Mission Control, CLI, and MCP read the same bounded discovery set (`ACTIVE.md`, `AGENTS.md`, design/README/HANDOFF docs, plans, tracker specs, and `docs/` markdown). Limits: 48 files, 64 KiB per file with truncation flag, normalized relative paths, skipped build directories, symlink refusal, and traversal rejection.
- **Highlight-to-agent comment inbox** stored locally in gitignored `.workflow/comments.json` (`c-001`, replies `c-001-r-001`): select text in the Notice Board or desktop Context tab to comment, reply, mark resolved/reopened, filter by All/Open/Resolved, and copy a ready-to-paste agent prompt with the MCP reply hint.
- **CLI context & comments commands**: `forgeflow context list|show`, `forgeflow comments list|add|reply|resolve` (all with JSON output where useful).
- **New MCP tools**: `context_files` (metadata, or `include_content: true` for every file), `context_read`, `comments_list`, `comments_add`, `comments_reply`, and `comments_resolve`; `board_open` now accepts validated `tab`, `file`, and `item` deep-link arguments.
- **Deep links everywhere**: `?tab=&file=&item=` (and identical hash parameters) open the Context tab file, tracker item drawer, or History view in the live Notice Board, mirror into the URL as you browse, and map to `forgeflow board --tab/--file/--item` and desktop `--tab/--file/--item` launch flags. Unknown values show an error toast/notice.
- **Live HTTP API for context and comments**: `GET /api/context?path=`, `GET /api/comments?status=&file=&limit=`, and `POST /api/comments` (`action: add|reply|resolve`, JSON-only, loopback-origin-checked, 160 KiB body cap, `Cache-Control: no-store`, rewrites static board state).
- **Desktop Context tab & inbox**: three-column file rail / rendered paper / side column with Agent inbox, searchable file filter, project/task count for the selected file, sticky bottom highlight-to-comment composer, inline reply/resolve/reopen, copy-for-agent, and live polling of `comments.json` and the selected context file. `Esc` unwinds the topmost surface (drawer → reply editor → quote → notice) even from inputs; new `inbox` headless scene.

### Changed

- `scripts/bump-version.sh` and `scripts/check-versions.sh` now include `desktop/Cargo.toml` and refresh both lockfiles; the desktop footer reads its version from Cargo metadata instead of a hard-coded string.
- **Relicensed to Apache-2.0** (from MIT), with full git history rewritten so every commit and tag carries Apache-2.0 licensing. Added [`NOTICE`](NOTICE) requiring visible credit to ForgeFlow (GNTI-X/forgeflow) and retention of the notice for forks and derivative works; package metadata (`Cargo.toml`, `desktop/Cargo.toml`, `npm/package.json`) and `npm/LICENSE` updated. Commercial use and monetization remain permitted. Third-party components (Cloudflare `security-audit` skill under MIT; Manrope and Space Grotesk fonts under OFL 1.1) keep their original licenses — see `THIRD_PARTY_NOTICES.md`.
- **Mission Control redesign** for both the Notice Board and the native desktop dashboard: warm-charcoal shell with ambient orange/indigo glow, a sidebar project rail with AGENTS.md budget meter, a violet hero with an in-flight pulse card, four stat cards, five phase columns with charcoal-and-pastel status cards, pill phase/status filters, multi-token search, a right-side task detail drawer, a date-grouped History timeline, and a cream-paper ACTIVE.md Context viewer.
- Notice Board ships self-contained Manrope + Space Grotesk (OFL 1.1) fonts embedded in `assets/board.html`; the page is fully offline and adapts to mobile with horizontal kanban scrolling, a compact icon rail, and scrollable filter pills.
- The desktop app reads the same `.workflow/` state as the CLI, polls `tracker.jsonl` for live updates, supports `XDG_CONFIG_HOME` isolation, and provides keyboard shortcuts (`/` search, `1/2/3` tabs, `R` refresh, `n` clear filters, `Esc` close detail).
- Raised text contrast across the Notice Board and desktop app to WCAG AA (muted/faint labels, pastel card notes and spec pills, filter counts, orange focal stat card, disabled search hint), while keeping the dark Mission Control palette.
- `AGENTS.md` managed block now lists `onboarding_report`, `handoff_brief`, and the `/onboard` phase flow, and tells agents to check `.workflow/HANDOFF.md` / `forgeflow handoff` when switching harnesses; `.workflow/.gitignore` protects `HANDOFF.md`; ForgeFlow installs 12 skills (including `/onboard` and `/handoff`).
- **Notice Board Context tab** is now a three-column context browser (file rail, rendered paper, details + Agent inbox) with highlight-to-comment composer, inbox filters, inline replies, resolve/reopen, copy-for-agent, static-board live prompt, and URL-synced deep links. On narrow screens the file rail becomes a horizontal scroller and the columns stack.
- **Desktop Context tab** is now the same three-column browser with the full inbox workflow, sticky composer, deep-link launch args, and open-comment badge; polling watches tracker, comments, and selected context file. Headless scenes now include `context` and `inbox`.
- `.workflow/.gitignore` (maintained by `init`/`upgrade`) now also ignores `comments.json`; `.workflow/board-data.js` reflects context files, comments, and `open_comments` for static boards.

### Fixed

- Normalized the npm launcher `bin` path (`bin/forgeflow.js`) so `npm publish` no longer rewrites `package.json`, and updated README, npm README, setup, contributing, and release docs for public npm availability and trusted publishing.
- **Managed block detection when docs mention the markers**: `forgeflow init`/`upgrade` and `forgeflow doctor` only recognize `<!-- forgeflow:start -->` / `<!-- forgeflow:end -->` when each marker sits on its own line. Inline mentions of the markers in prose (such as an `AGENTS.md` invariant explaining the non-destructive injection rule) no longer get sliced through or mistaken for a managed block. Shared `managed_block_range` helper used by injection, doctor, and onboarding readiness.

## [0.1.0] - 2026-12-18

### Added

- Universal coding-agent workflow CLI (`forgeflow`) that auto-detects OpenCode, Claude Code, Cursor, Codex, Gemini CLI, Antigravity, Windsurf, and Cline, and installs all 9 phase skills (`/scope`, `/audit`, `/architect`, `/develop`, `/check`, `/test`, `/document`, `/sync`, `/debug`).
- Non-destructive managed `AGENTS.md` router block with a 170-line budget and phase workflow bootstrap.
- First-class OpenCode integration: merges `mcp.servers.forgeflow` and `instructions: ["AGENTS.md", ".workflow/ACTIVE.md"]` into `opencode.json` (or `.opencode/opencode.json`) while preserving existing config.
- Automatic MCP config wiring for Claude Code (`.mcp.json`), Cursor (`.cursor/mcp.json`), Gemini CLI (`.gemini/settings.json`), Antigravity (`.agents/mcp_config.json`), Codex (`.codex/config.toml` managed block), and Windsurf/Devin Desktop (`.devin/mcp_config.json`); Cline prints manual guidance.
- `forgeflow connect` command to wire/re-wire MCP configs for detected or chosen agents, with `--all-agents` and `--global` scopes.
- Lifecycle hooks merged into real agent config files: Claude Code `SessionStart`/`PostToolUse` hooks in `.claude/settings.json`, and an executable `.git/hooks/post-commit` hook (non-destructive append) that syncs the tracker and incrementally re-indexes.
- Sharded, append-only project tracker (`.workflow/tracker.jsonl` + per-feature plan files), capped `.workflow/ACTIVE.md` (≤120 lines), and global project registry.
- Zero-build static HTML Notice Board plus live local server (`forgeflow board --serve`) with `/api/state` and `/board-data.js`.
- Optional BLAKE3 incremental context indexer with SQLite FTS5 + vector hybrid search, and MCP stdio server exposing `context_search`, `context_reindex`, `tracker_query`, `tracker_log`, and `project_status`.
- Optional in-process EmbeddingGemma 2 ONNX runtime (`--features onnx`; text-only 270M and multimodal 440M modes) with no Ollama or Python dependency.
- Optional `anomalyco/rune` multi-project desktop dashboard (`desktop/`), excluded from the default workspace build.
- Installers (`scripts/install.sh`, `scripts/install.ps1`) with optional pinned versions and SHA256 verification, plus an npm launcher (`@gnti-x/forgeflow`).
- `@gnti-x/forgeflow` published automatically to GitHub Packages with every release, and to npmjs as well when `NPM_TOKEN` is configured.
- Tag-driven release workflow building Linux x64/ARM64, macOS ARM64/x64, and Windows x64 binaries with `SHA256SUMS`, GitHub Release notes, GitHub Packages, and optional npmjs publishing; CI on Linux/macOS/Windows plus version/packaging checks.
- Project docs and governance: README, CONTRIBUTING, SECURITY, CODE_OF_CONDUCT, SUPPORT, issue/PR templates, Dependabot, and release guide.

### Fixed

- **EmbeddingGemma 2 ONNX runtime** now matches the real `onnx-community/embeddinggemma-2-ONNX` graph contract: supplies the required empty modality-feature inputs, reads the `sentence_embedding` output instead of the first token of `last_hidden_state`, downloads external `.onnx_data` weights, and runs the vision encoder with the proper 2,520×768 patch tensor, `[col, row]` position ids, and soft-token placeholder expansion. Defaults to q8 under a 1024 MB budget, reuses existing local/HF-cache copies before downloading, never fetches the audio encoder, tolerates per-image failures with a filename fallback, and reports cache/budget status in `forgeflow doctor`.
- Preserve the existing tracker agent on `forgeflow track update` unless `--agent` is explicitly supplied.
- Serve `/board-data.js` with a JavaScript content type from `forgeflow board --serve`.
- Pinned `ort`/`ort-sys` to `2.0.0-rc.9` in `Cargo.lock` and `crates/indexer/Cargo.toml` so `--features onnx` compiles reliably.
- Fixed clippy `chunks_exact` lint in the indexer and formatted the workspace so CI passes.
