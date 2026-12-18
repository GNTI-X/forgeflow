<!-- forgeflow:start -->
## ForgeFlow Engineering Workflow

This repository uses **ForgeFlow** (`.workflow/`) as its file-backed engineering memory.
State lives on disk—never rely solely on chat history.

### Session Bootstrap (Read First)
1. Read this `AGENTS.md` (truths & invariants) and `.workflow/ACTIVE.md` (rolling active window, <=120 lines).
2. Do **not** load raw `.workflow/tracker.jsonl` or archived plans into context. Use `forgeflow search "<query>"` or the `context_search` MCP tool when you need historical decisions, specs, or UI assets.

### Tooling & Self-Setup
- MCP server: `forgeflow mcp` (stdio JSON-RPC tools: `context_search`, `context_reindex`, `tracker_query`, `tracker_log`, `project_status`).
- Wire or refresh agent configs anytime: `forgeflow connect` (auto-detects agents), `forgeflow connect --agents opencode,claude-code,cursor --global`, `forgeflow connect --all-agents`.
- CLI fallback when MCP is not connected: `forgeflow search "<q>"`, `forgeflow track list`, `forgeflow status --compact`, `forgeflow index`.
- Verify with `forgeflow doctor`; refresh skills, hooks, MCP configs, and board with `forgeflow upgrade`.

### Phase Skills (`.agents/skills/`)
Run only the phases a task needs:
- **Greenfield**: `/scope` -> `/architect` -> scaffold -> `/audit` -> feature loop
- **Brownfield**: `/audit` -> `/scope` -> feature loop
- **Feature Loop**: `/architect` -> `/develop` -> `/check verify` -> `/test` -> `/check review` -> `/document` -> `/sync`
- **Bugs**: `/debug` -> `/test`

### Non-Negotiable Rules
- **Plan before code**: Write `.workflow/plans/NNN-feature.md` and wait for human approval before modifying app code (shortcuts: one-sentence trivial edits or prompts starting with `just do it`).
- **Keep `AGENTS.md` under 170 lines**: Holds only truths that cannot be inferred from reading a single file. Prune via `/sync`.
- **Track & re-index**: Log state transitions with `forgeflow track` and run `forgeflow index` (incremental BLAKE3) after `/sync`.
<!-- forgeflow:end -->
