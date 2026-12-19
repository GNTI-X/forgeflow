# Product Scope — forgeflow

## Goal and Current State
ForgeFlow (`v0.1.2`, released on GitHub Releases, npm `@gnti-x/forgeflow`, and GitHub Packages) provides persistent, file-backed engineering memory for coding agents across repositories without relying on chat history or external daemons.

- **Current version**: `0.1.2` (`Cargo.toml`, `desktop/Cargo.toml`, `npm/package.json`).
- **Release status**: All 15 `v0.1.2` assets published (default CLI, ONNX CLI incl. Windows `DirectML.dll`, 4 desktop binaries, and `SHA256SUMS`).
- **Local setup**: `forgeflow 0.1.2` (ONNX) and `forgeflow-desktop 0.1.2` installed in `~/.local/bin/`, repository initialized with `.workflow/` and 13 skills across 7 agent harnesses.

## Users and Use Cases
- **Individual developers using multiple coding agents** *(user-confirmed)*: Switch between OpenCode, Claude Code, Antigravity, Cursor, Codex, Gemini CLI, and Windsurf without losing where work stopped.
- **Maintainers managing multiple repositories** *(user-confirmed)*: View and switch between registered projects from one shared live Notice Board or the native desktop Mission Control dashboard without port conflicts.
- **CI / release automation consumers** *(inferred from `npm/` and `scripts/`)*: Install prebuilt, checksum-verified CLI and desktop binaries via `npx`, shell/PowerShell installers, or GitHub Releases without compiling Rust or ONNX locally.

## Shipped Capabilities
- **Universal Agent Skills & MCP Wiring**: `crates/core/src/agents.rs`, `crates/core/src/mcp_config.rs`, `assets/skills/` (13 skills incl. `/onboard`, `/handoff`, `/feedback`, and vendored Cloudflare `security-audit`).
- **Evidence-First Onboarding**: `crates/core/src/onboarding.rs` and `/onboard` validating all 5 context files against placeholders and line budgets.
- **Sharded Tracker & Bounded Context**: `crates/core/src/tracker.rs`, `crates/core/src/agents_md.rs` (`AGENTS.md <= 170` lines, `.workflow/ACTIVE.md <= 120` lines).
- **Context Browser & Highlight-to-Agent Inbox**: `crates/core/src/context.rs`, `crates/core/src/comments.rs`, `assets/board.html`.
- **Shared Multi-Project Live Notice Board**: `GET /api/projects`, `?project=<key>` API scoping, `ensure_live_board` reuse, `#project-switcher`, compact Context header, sticky sidebars, scroll-to-top + `#back-to-top` (`crates/cli/src/main.rs`, `crates/core/src/browser.rs`, `assets/board.html`).
- **Local Hybrid Indexer & MCP Server**: `crates/indexer/` (BLAKE3 incremental SQLite FTS5 + hash fallback, optional EmbeddingGemma 2 ONNX).
- **Prebuilt Releases & Verified Ask-First Updater**: `crates/core/src/update.rs`, `.github/workflows/release.yml`, `npm/bin/forgeflow.js`, `scripts/install.{sh,ps1}`.
- **Native Desktop Mission Control**: `desktop/` (`anomalyco/rune`, `--tab`, `--file`, `--item`, `--snap`, `--scene`, `--size`).
- **Upstream Feedback Workflow**: `crates/core/src/feedback.rs` and `/feedback` skill.

## Constraints and Non-Goals
- **No external Ollama daemon required** *(confirmed invariant in `AGENTS.md`)*: Embeddings run in-process via ONNX with FTS5 + hash fallback.
- **No silent auto-updates** *(confirmed invariant)*: Agents always ask the user before running `forgeflow update`.
- **Private findings stay local** *(confirmed invariant)*: `.workflow/security/`, `.workflow/reviews/`, `.workflow/HANDOFF.md`, and `.workflow/comments.json` are gitignored.
- **Intel macOS ONNX prebuilts** *(technical constraint)*: Excluded because `ort-sys 2.0.0-rc.13` publishes no Intel macOS distro.
- **Core CLI excludes desktop dependencies** *(confirmed invariant)*: `desktop/` remains outside the root Cargo workspace.

## Candidate Next Slices
- **Lighter default embedding option**: Make EmbeddingGemma 2 default to text-only (or offer a smaller ~30 MB default like `BGE-small-en-v1.5`) to reduce download size and CPU/RAM footprint for users who do not need vision embeddings.
- **Multi-project desktop parity & project tags**: Allow tagging/grouping projects in `projects.json` and opening the shared board filtered by tag.
- **Commit policy for self-hosted `.workflow/`**: Decide whether to track `.workflow/` and MCP configs in `main` or gitignore local harness directories.

## Open Questions
- **Assumption (unconfirmed)**: Keep `onnx-community/embeddinggemma-2-ONNX` `q8` as the current ONNX model for `v0.1.2` until the user picks between text-only default, `BGE-small-en-v1.5`, or FTS5-only default.
- **Assumption (unconfirmed)**: Keep the newly generated `.workflow/` and agent skill directories uncommitted until the user confirms which files should be committed to `main`.

## Workflow Depth
**Beta** — Publicly released (`v0.1.2`) with cross-platform CI, branch protection on `main`, prebuilt binaries, checksum verification, and npm trusted publishing, while embedding defaults and multi-project UX are still actively iterating.
