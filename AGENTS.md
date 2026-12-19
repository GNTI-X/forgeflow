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
