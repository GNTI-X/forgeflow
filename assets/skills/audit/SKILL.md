---
name: audit
description: Lightweight AGENTS.md refresh (legacy compatibility). For full first-time or undocumented codebase onboarding — AGENTS.md, README.md, docs/ARCHITECTURE.md, design, and scope — run /onboard instead.
---
# /audit — Lean AGENTS.md Refresh (Compatibility)

> **Use `/onboard` for onboarding.** Any existing/brownfield repo with missing or placeholder context should run `/onboard`: it infers from the repository, asks the user only what code cannot answer, and populates `AGENTS.md`, `README.md`, `docs/ARCHITECTURE.md`, `.workflow/design.md`, and `.workflow/scope/scope.md`. If `forgeflow onboard` or `forgeflow doctor` reports onboarding incomplete, switch to the full `/onboard` workflow now. Use `/audit` only when the other four files are already solid and you need a quick `AGENTS.md`-only refresh.

## Purpose
Keep the lean `AGENTS.md` (<170 lines) grounded in verified repository reality: exact stack versions, runnable commands, ownership boundaries, and architectural invariants.

> This is repository grounding, not a vulnerability audit. For security review, use `/security-audit` after verification/tests and before merge; run its full audit before GA or a release.

## Workflow Steps
1. **Inspect primary manifests**: read `package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, compose/schema files, and CI configs; pin exact versions and verify commands.
2. **Map ownership and invariants**: document **Who Owns What** with "ask before moving a responsibility"; list code-grounded invariants that must never break.
3. **Refresh lean `AGENTS.md` (<170 lines)**: replace `TBD`/starter text with verified facts an agent cannot infer from one file; preserve the `<!-- forgeflow:start --> ... <!-- forgeflow:end -->` managed block untouched; keep existing true user rules.
4. **Verify**: run `forgeflow doctor` (line budget + onboarding state) and `forgeflow context list`; trigger `context_reindex` if the indexer is enabled. If onboarding is still incomplete, report that and run `/onboard`.
