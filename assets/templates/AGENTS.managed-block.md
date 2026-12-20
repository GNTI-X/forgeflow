<!-- forgeflow:start -->
## ForgeFlow Engineering Workflow

This repository uses **ForgeFlow** (`.workflow/`) as its file-backed engineering memory.
State lives on disk—never rely solely on chat history.

### Session Bootstrap (Read First)
1. Read this `AGENTS.md` (truths & invariants), `.workflow/ACTIVE.md` (rolling active window, <=120 lines), and `build-plan.md` (in `context/` or `.workflow/`, if present) for the current step-by-step objective.
2. Do **not** load raw `.workflow/tracker.jsonl`, archived plans, or large `progress-tracker.md` files wholly into context. Use `forgeflow search "<query>"`, `forgeflow context section <path> --heading "<text>"`, or the `context_search` MCP tool when you need historical decisions, milestones, specs, or UI assets.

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
