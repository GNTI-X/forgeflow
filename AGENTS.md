# ForgeFlow — Repository Agent Context (`AGENTS.md`)

> Holds every architectural decision and invariant that is **still true**. Strictly under **170 lines**.

## What This Project Is
ForgeFlow is an open-source Rust CLI, universal Agent Skills suite (including evidence-first `/onboard` and the vendored Cloudflare `security-audit` skill), deterministic onboarding recon/readiness checks, sharded project tracker, local HTML Notice Board, optional EmbeddingGemma 2 ONNX incremental context indexer + MCP server, and optional `anomalyco/rune` multi-project desktop dashboard.

## Commands
- **Test workspace**: `cargo test --workspace`
- **Lint**: `cargo clippy --workspace --all-targets -- -D warnings`
- **Build CLI (default)**: `cargo build --release --package forgeflow`
- **Build CLI with EmbeddingGemma 2 ONNX**: `cargo build --release --package forgeflow --features onnx`
- **Run Rune desktop dashboard**: `cd desktop && cargo run`

## Who Owns What
- `assets/`: Canonical `SKILL.md` workflows (13 skills incl. `/onboard`, `/handoff`, `/feedback`), the vendored Cloudflare `security-audit` skill, hook templates, `AGENTS.md` / design templates, and `board.html`.
- `crates/core`: Pure Rust workflow engine (agent detection/installation, managed-block `AGENTS.md` injection, deterministic onboarding recon + five-file anti-placeholder readiness checks, sharded JSONL tracker + capped `ACTIVE.md`, global project registry, static board generator, shared context-file discovery/reader, highlight-to-agent comment backlog in `.workflow/comments.json`, read-only harness session adapters + handoff briefs, upstream feedback draft validation/sanitization, cached update checks with ask-first notices). Zero GPU/ML dependencies.
- `crates/indexer`: BLAKE3 incremental SQLite vector + FTS5 store, EmbeddingGemma 2 ONNX runtime (`feature = "onnx"`), and JSON-RPC 2.0 MCP stdio server.
- `crates/cli`: Fast single binary (<5ms startup) embedding `assets/`.
- `desktop/`: Isolated optional `anomalyco/rune` multi-project Mission Control UI with the shared context browser, highlight-to-agent inbox, deep-link launch args, and headless scenes (excluded from default workspace build).
- `npm/`: Thin `npx` binary launcher.
- `docs/`: Release checklist, license texts, screenshots, and the copy-paste agent setup prompt (`docs/AGENT_SETUP.md`); `llms.txt` is the agent entry point.

## Design Invariants
1. **Non-Destructive Injection**: Never overwrite user-authored `AGENTS.md` content outside `<!-- forgeflow:start --> ... <!-- forgeflow:end -->`.
2. **Bounded Context Windows**: `AGENTS.md` stays <=170 lines; `.workflow/ACTIVE.md` stays <=120 lines regardless of how large `.workflow/tracker.jsonl` grows.
3. **Zero-Ollama Local Embeddings**: In-process ONNX (`ort` + `tokenizers` + `hf-hub`) with hybrid FTS5 fallback; never require an external Ollama daemon.
4. **Incremental Only**: `reindex_incremental` hashes files with BLAKE3 and only re-embeds modified/new files while pruning deleted paths.
5. **Workspace Isolation**: Keep `desktop/` (`anomalyco/rune`) decoupled from the core CLI so headless/SSH users always get a tiny, fast binary.
6. **Private Findings**: Never commit or publish `.workflow/security/` or `.workflow/reviews/`; `init`/`upgrade` maintain `.workflow/.gitignore`, and `doctor` verifies it.
7. **Local Session Digests**: `forgeflow handoff` reads installed harness stores read-only, never copies transcripts into tracked files, and writes only the gitignored `.workflow/HANDOFF.md`.
8. **Local Comment Inbox**: Highlight-to-agent comments live only in gitignored `.workflow/comments.json`; context readers expose only discovered files (48-file / 64 KiB bounds, traversal and symlink refusal); `POST /api/comments` is JSON-only and rejects non-loopback origins.
9. **Evidence-First Onboarding**: `/onboard` and `forgeflow onboard` infer from repo evidence before asking the user, never fabricate facts or copy `.env` values/secrets, and validate that all five context files are free of `TBD`, starter/template markers, and over-budget content; user-authored `AGENTS.md` outside the managed block is never clobbered.

<!-- forgeflow:start -->
## ForgeFlow Engineering Workflow

This repository uses **ForgeFlow** (`.workflow/`) as its file-backed engineering memory.
State lives on disk—never rely solely on chat history.

### Session Bootstrap (Read First)
1. Read this `AGENTS.md` (truths & invariants) and `.workflow/ACTIVE.md` (rolling active window, <=120 lines).
2. Do **not** load raw `.workflow/tracker.jsonl` or archived plans into context. Use `forgeflow search "<query>"` or the `context_search` MCP tool when you need historical decisions, specs, or UI assets.

### Tooling & Self-Setup
- MCP server: `forgeflow mcp` (stdio JSON-RPC tools: `context_search`, `context_reindex`, `tracker_query`, `tracker_log`, `project_status`, `onboarding_report`, `handoff_brief`, `board_open`).
- Wire or refresh agent configs anytime: `forgeflow connect` (auto-detects agents), `forgeflow connect --agents opencode,claude-code,cursor --global`, `forgeflow connect --all-agents`.
- CLI fallback when MCP is not connected: `forgeflow search "<q>"`, `forgeflow track list`, `forgeflow status --compact`, `forgeflow onboard`, `forgeflow index`, `forgeflow feedback`, `forgeflow update --check`.
- **Updates need user approval**: if `forgeflow status --compact`, MCP `initialize` instructions, or `project_status` announce a newer ForgeFlow release, tell the user and ask whether they want to update. Only after they agree, run `forgeflow update` (then `forgeflow upgrade` to refresh project skills). Never update silently.
- **Upstream feedback**: use `/feedback` (or `forgeflow feedback`) to draft a repo-grounded, sanitized GitHub issue for `GNTI-X/forgeflow`, search existing issues first, and get explicit user approval of the exact title and body before submitting via `gh` or a prefilled form. Security vulnerabilities go only to the private security advisory form, never a public issue.
- Show the user the Notice Board/status in their browser: call MCP `board_open` or run `forgeflow board --open` (starts/reuses the live server and opens the default browser automatically). Do this unprompted when the user asks to "show me", "open the board", or "see what is going on".
- **Switching agents/harnesses?** Read `.workflow/HANDOFF.md` if present, or call MCP `handoff_brief` / run `forgeflow handoff` (add `--write` to save the gitignored local brief) to see where other local harnesses stopped. Never commit transcripts.
- Verify with `forgeflow doctor`; refresh skills, hooks, MCP configs, and board with `forgeflow upgrade`.

### Phase Skills (`.agents/skills/`)
Run only the phases a task needs:
- **Onboarding**: `/onboard` — run first in any existing/undocumented repo (or after scaffolding a greenfield stack). Inspect manifests, code, config, CI, tests, tokens, and git history; infer everything the repo proves; ask the user only what code cannot answer; populate `AGENTS.md`, `README.md`, `docs/ARCHITECTURE.md`, `.workflow/design.md`, and `.workflow/scope/scope.md` in detail with zero `TBD`/template leftovers. Check readiness with `forgeflow onboard`.
- **Greenfield**: `/scope` -> `/architect` -> scaffold -> `/onboard` -> feature loop
- **Brownfield**: `/onboard` -> `/scope` -> feature loop
- **Feature Loop**: `/architect` -> `/develop` -> `/check verify` -> `/test` -> `/check review` -> `/security-audit` -> `/document` -> `/sync`
- **Security Gate**: `/security-audit` uses diff-review mode for a feature/PR and full-audit mode before GA/releases or when explicitly requested. Findings, baselines, and reports go only under `.workflow/security/` (gitignored); general review findings go under `.workflow/reviews/` (gitignored). Never commit or publish them.
- **Bugs**: `/debug` -> `/test` -> `/security-audit` if the bug crossed a trust boundary

### Non-Negotiable Rules
- **Plan before code**: Write `.workflow/plans/NNN-feature.md` and wait for human approval before modifying app code (shortcuts: one-sentence trivial edits or prompts starting with `just do it`).
- **No lazy context**: if onboarding is incomplete (`forgeflow doctor` / `forgeflow status`), run `/onboard` before feature work. Never ship starter/template placeholders or `TBD` in context files, and never invent facts the repository can prove or the user has not confirmed.
- **Keep `AGENTS.md` under 170 lines**: Holds only truths that cannot be inferred from reading a single file. Prune via `/sync`.
- **Track & re-index**: Log state transitions with `forgeflow track` and run `forgeflow index` (incremental BLAKE3) after `/sync`.
<!-- forgeflow:end -->
