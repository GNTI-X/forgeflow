---
name: scope
description: Turn a product idea or next milestone into a living, coarse scope in .workflow/scope/scope.md and set the workflow depth (Prototype, Alpha, Beta, GA). Run bare anytime to see where things stand.
---
# /scope — Living Product Scope & Milestone Planner

## Purpose
Turn a vague idea or upcoming feature slice into a coarse, ordered plan stored in `.workflow/scope/scope.md` and recorded in `.workflow/tracker.jsonl`. State lives in files, never only in chat.

## When to Run
- **Greenfield**: Run `/scope` first to define the product slices and workflow depth; after scaffolding the stack, run `/onboard` so all context files reflect real code.
- **Brownfield**: Run `/onboard` first so `AGENTS.md`, `README.md`, `docs/ARCHITECTURE.md`, `.workflow/design.md`, and `.workflow/scope/scope.md` capture the real codebase, then run `/scope` to refine the baseline and plan the next slice.
- **Status check**: Run bare `/scope` anytime to inspect `.workflow/ACTIVE.md` and summarize what is shipped, in progress, and next.

## Workflow Steps
1. **Read current state**:
   - Read `AGENTS.md`, `.workflow/scope/scope.md` (if present), and `.workflow/ACTIVE.md` (never dump raw multi-thousand-line logs). If onboarding is incomplete (`forgeflow onboard`), run `/onboard` before qualifying the slice.
   - If the ForgeFlow MCP indexer is enabled, query `context_search` for prior scope or architecture decisions.
2. **Clarify before writing**:
   - Ask 2–4 concise multiple-choice questions (recommended option first) if target users, core slices, or boundaries are ambiguous.
3. **Select Workflow Depth** (overrideable per feature):
   - `Prototype`: `/develop` self-checked (throwaway work; `/security-audit` optional).
   - `Alpha`: `/develop` -> `/check verify` (internal proof against real app; run `/security-audit` when the change touches auth, input, files, network, or secrets).
   - `Beta`: adds `/test` and a `/security-audit` diff review before merge.
   - `GA`: adds a full `/security-audit` baseline before release, fresh-model `/check review`, and `/document`; every change gets a `/security-audit` diff review.
4. **Write & Sync**:
   - Update `.workflow/scope/scope.md` with ordered slices, explicit Out of Scope items, and acceptance outcomes.
   - Log new planned features via `forgeflow track add` (or MCP `tracker_log`) so `.workflow/ACTIVE.md` and `board.html` update automatically.
   - Suggest `/clear` before moving to `/architect` to keep context windows fresh.
