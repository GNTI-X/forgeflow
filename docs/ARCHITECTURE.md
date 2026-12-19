# ForgeFlow Architecture

## System Overview
ForgeFlow (`0.1.2`, Apache-2.0, Rust edition 2021, `rust-version = "1.88"`) is a local-first engineering workflow engine for coding agents. It ships a fast single CLI binary (`forgeflow`), an embedded universal Agent Skills suite (including `/onboard` and the vendored Cloudflare `security-audit` skill), a sharded JSONL project tracker, a live/static HTML Notice Board, an optional in-process EmbeddingGemma 2 ONNX + SQLite FTS5 hybrid context indexer and MCP server, and an isolated optional `anomalyco/rune` desktop dashboard (`desktop/`).

All project memory lives on disk inside the repository under `.workflow/`, keeping `AGENTS.md` and `.workflow/ACTIVE.md` bounded regardless of project age.

## Component Map
- **`crates/core`** (`forgeflow-core`): Pure Rust workflow library with zero ML/GPU dependencies.
  - `agents.rs`: Detects installed coding agents and installs embedded skill packs and lifecycle hooks.
  - `agents_md.rs`: Non-destructive `<!-- forgeflow:start --> ... <!-- forgeflow:end -->` managed-block injector and line-budget counter (`<= 170` lines).
  - `board.rs`: Builds `BoardState` JSON snapshots and writes static `.workflow/board.html`.
  - `browser.rs`: Starts/reuses the live loopback Notice Board server (`ensure_live_board`), registers projects in the global registry, constructs deep-link URLs (`?project=`, `?tab=`, `?file=`, `?item=`), and opens the user's browser.
  - `comments.rs`: Highlight-to-agent comment backlog stored in gitignored `.workflow/comments.json` (`add`, `list`, `reply`, `resolve`).
  - `config.rs`: `.workflow/config.json` loader/writer (`ProjectConfig`, `WorkflowDepth`, `IndexerMode`).
  - `context.rs`: Safe repository context-file discovery and reader (48-file / 64 KiB bounds, path traversal and symlink refusal).
  - `continuity.rs` & `sessions.rs`: Read-only adapters for local coding-agent session stores and generator for gitignored `.workflow/HANDOFF.md`.
  - `feedback.rs`: Repo-grounded, sanitized upstream feedback draft builder/validator for `GNTI-X/forgeflow`.
  - `mcp_config.rs`: Idempotent MCP server config wiring across supported agent harnesses (`claude-code`, `opencode`, `antigravity`, `cursor`, `codex`, `gemini-cli`, `windsurf`).
  - `onboarding.rs`: Deterministic repository recon and 5-file anti-placeholder readiness validator (`AGENTS.md`, `README.md`, `docs/ARCHITECTURE.md`, `.workflow/design.md`, `.workflow/scope/scope.md`).
  - `registry.rs`: Global project registry stored in the user config dir (`forgeflow/projects.json`).
  - `tracker.rs`: Sharded append-only `.workflow/tracker.jsonl` log, state projection, capped `.workflow/ACTIVE.md` generator (`<= 120` lines), and `.workflow/.gitignore` maintenance.
  - `update.rs`: Cached release check with ask-before-update notices, semver comparison, platform asset naming, and companion Windows `DirectML.dll` naming.
- **`crates/indexer`** (`forgeflow-indexer`): Incremental BLAKE3 SQLite vector + FTS5 store (`store.rs`), chunker (`chunker.rs`), embedder (`embedder.rs` with `LightweightHashEmbedder` fallback and optional `onnx` feature using `ort =2.0.0-rc.13` + `tokenizers 0.20` + `hf-hub 0.4.3`), and stdio JSON-RPC 2.0 MCP server (`mcp.rs`).
- **`crates/cli`** (`forgeflow`): Single binary entrypoint (`crates/cli/src/main.rs`) built on `clap 4.5`, `tiny_http 0.12`, and `include_dir 0.7`, embedding `assets/`.
- **`assets/`**: Canonical `SKILL.md` files (13 skills), vendored Cloudflare `security-audit` skill, hook templates, `AGENTS.md`/design templates, and the single-file Notice Board UI (`assets/board.html`).
- **`desktop/`**: Excluded from root Cargo workspace so default/headless builds stay small and fast. Native Mission Control app built on `anomalyco/rune` (`main.rs`, `panels.rs`, `state.rs`, `theme.rs`, `ui.rs`, `view.rs`), supporting `--tab`, `--file`, `--item`, `--snap`, `--scene`, and `--size`.
- **`npm/`**: Thin `@gnti-x/forgeflow` launcher (`npm/bin/forgeflow.js`) downloading verified release binaries (and companion `DirectML.dll` on Windows ONNX).
- **`scripts/`**: Version verification (`scripts/check-versions.sh`) and platform installers (`scripts/install.sh`, `scripts/install.ps1`).

## Runtime and Request Flows
1. **CLI Initialization (`forgeflow init`)**:
   - Loads/creates `.workflow/config.json`, `.workflow/.gitignore`, `.workflow/tracker.jsonl`, `.workflow/ACTIVE.md`, and `.workflow/design.md`.
   - Injects the managed block into `AGENTS.md` without overwriting user-authored text outside the markers (`crates/core/src/agents_md.rs`).
   - Installs embedded skills into detected/requested agent directories (`crates/core/src/agents.rs`) and writes MCP configs (`crates/core/src/mcp_config.rs`).
   - Registers the project in `~/.config/forgeflow/projects.json` (`crates/core/src/registry.rs`) and generates `.workflow/board.html`.
2. **Live Multi-Project Notice Board (`forgeflow board --serve` / `--open`)**:
   - `ensure_live_board` (`crates/core/src/browser.rs`) registers the current project, probes `http://127.0.0.1:{port}/api/state`, and reuses an already-running ForgeFlow server (returning `?project=<encoded>` for secondary projects) instead of failing on port conflicts.
   - `tiny_http` handler in `crates/cli/src/main.rs` (`board_response`) resolves `?project=<key>` via `resolve_board_project` and serves `/api/projects`, `/api/state`, `/api/context`, `/api/comments`, `POST /api/comments`, `/board-data.js`, and `assets/board.html`.
   - `POST /api/comments` enforces `Content-Type: application/json`, 160 KiB body limit, and loopback `Origin` checks.
3. **Incremental Indexing & MCP (`forgeflow index`, `forgeflow mcp`)**:
   - `crates/indexer/src/store.rs` hashes candidate files with BLAKE3, skips unchanged files, prunes deleted paths, and stores chunks in `.workflow/index.db` with FTS5 BM25 + vector embeddings.
   - `crates/indexer/src/mcp.rs` serves JSON-RPC 2.0 over stdio exposing `context_search`, `context_reindex`, `context_files`, `context_read`, `tracker_query`, `tracker_log`, `project_status`, `onboarding_report`, `handoff_brief`, `board_open`, `comments_list`, `comments_add`, `comments_reply`, and `comments_resolve`.

## Data Model
- **`.workflow/config.json`**: Project name, workflow depth (`prototype|alpha|beta|ga`), indexer mode (`disabled|text-only|multimodal`), budgets.
- **`.workflow/tracker.jsonl`**: Append-only JSONL event log of task transitions (`id`, `title`, `phase`, `status`, `agent`, `notes`, timestamps).
- **`.workflow/ACTIVE.md`**: Auto-generated rolling summary strictly capped at `<= 120` lines.
- **`.workflow/comments.json`** (gitignored): Local highlight-to-agent comment threads (`id`, `file`, `quote`, `body`, `author`, `status`, `replies`).
- **`.workflow/index.db`** (gitignored): SQLite database with chunk metadata, embeddings, and FTS5 virtual table.
- **`.workflow/HANDOFF.md`** (gitignored): Read-only cross-harness session digest.
- **`~/.config/forgeflow/projects.json`**: Global registry of initialized projects used by the desktop app and shared live Notice Board switcher.

## Interfaces
### HTTP API (Loopback Live Board)
- `GET /api/projects` — Lists registered projects with existing directories (`key`, `name`, `path`, `depth`, `active_items`, `shipped_items`). Uses canonical path as `key` when project names collide.
- `GET /api/state[?project=<key>]` — Returns serialized `BoardState` including `project`, `items`, `context_files`, `comments`, and metrics.
- `GET /api/context?path=<rel>[&project=<key>]` — Reads a single discovered context file (traversal and symlink refused).
- `GET /api/comments[?status=&file=&limit=&project=<key>]` — Lists filtered comment inbox entries.
- `POST /api/comments[?project=<key>]` — JSON-only mutation supporting `action`: `add | reply | resolve`.
- `GET /board-data.js[?project=<key>]` — Script payload setting `window.__FORGEFLOW_DATA__`.

### Environment Variables
- `FORGEFLOW_EMBEDDING_PRECISION` — Optional (`q4|q8|fp16|fp32`; auto defaults to `q8` within budget).
- `FORGEFLOW_EMBEDDING_MAX_MB` — Optional download budget cap in decimal MB (default `1024`).
- `FORGEFLOW_BROWSER` — Optional executable override for `open_in_browser`.
- `ORT_CACHE_DIR` — Used by `ort-sys` during ONNX builds (set in `.github/workflows/release.yml` to stage `DirectML.dll` on Windows).

## External Integrations & Ownership
- **Hugging Face Hub (`hf-hub 0.4.3`, `ureq`)**: Owned by `crates/indexer/src/embedder.rs` (only active when built with `--features onnx` and indexer mode is `text-only` or `multimodal`).
- **ONNX Runtime (`ort =2.0.0-rc.13`)**: Owned by `crates/indexer/Cargo.toml` and `crates/indexer/src/embedder.rs` (Linux default, macOS `coreml`, Windows `directml`; `copy-dylibs` disabled).
- **GitHub Releases / npm / GitHub Packages**: Owned by `.github/workflows/release.yml`, `.github/workflows/publish-github-package.yml`, `crates/core/src/update.rs`, `npm/bin/forgeflow.js`, and `scripts/install.{sh,ps1}`.

## Auth, Trust Boundaries, and Invariants
- Local-only loopback binding (`127.0.0.1`); `POST /api/comments` rejects non-loopback `Origin` headers.
- Context file reads are limited to discovered files with symlink and path-traversal refusal (`crates/core/src/context.rs`).
- Private findings (`.workflow/security/`, `.workflow/reviews/`, `.workflow/HANDOFF.md`, `.workflow/comments.json`, `.workflow/index.db`) are gitignored.
- `forgeflow update` enforces mandatory `SHA256SUMS` verification and never downgrades on `--force` to an older cached version.
- Updates are ask-first: agents notify the user and only run `forgeflow update` after explicit approval.
- `AGENTS.md` stays `<= 170` lines and `.workflow/ACTIVE.md` stays `<= 120` lines.

## Testing Strategy & CI Gates
- **Workspace unit tests**: `cargo test --workspace --locked` (8 CLI, 46 core, 12 indexer tests as of `v0.1.2`).
- **ONNX tests**: `cargo test --workspace --locked --features forgeflow/onnx` (CI job `ONNX tests (ubuntu-latest)`).
- **Lint & Format**: `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- **Version consistency**: `sh scripts/check-versions.sh <version>`.
- **CI workflows**: `.github/workflows/ci.yml` (`Test (ubuntu-latest)`, `Test (macos-latest)`, `Test (windows-latest)`, `ONNX tests (ubuntu-latest)`, `Versions & packaging`) and `.github/workflows/release.yml` (tag-triggered `v*` matrix for default CLI, ONNX CLI + Windows `DirectML.dll`, desktop binaries, `SHA256SUMS`, GitHub Release, npm, and GitHub Packages).

## Known Limitations & Open Questions
- **Intel macOS (`x86_64-apple-darwin`) ONNX**: Excluded from prebuilt ONNX release assets because `ort-sys 2.0.0-rc.13` publishes no distro for that target.
- **Embedding default**: `onnx-community/embeddinggemma-2-ONNX` `q8` text+vision (~542 MB) is the current ONNX default; switching to text-only by default or adding a smaller model (`BGE-small-en-v1.5`) is an open product decision.
