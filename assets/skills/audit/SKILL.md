---
name: audit
description: Inspect a real codebase (brownfield or freshly scaffolded) and author or update the lean AGENTS.md context file (<170 lines) every other skill reads.
---
# /audit — Codebase Audit & AGENTS.md Seeding

## Purpose
Ground every coding agent in verified repository reality: exact stack versions, runnable commands, ownership boundaries ("who owns what"), non-negotiable architectural invariants, and known gotchas.

> This is repository grounding, not a vulnerability audit. For security review, use `/security-audit` after verification/tests and before merge; run its full audit before GA or a release.

## When to Run
- **Brownfield (existing codebase)**: Run `/audit` FIRST before any planning or feature work.
- **Greenfield**: Run `/audit` right after the stack is chosen and scaffolded so `AGENTS.md` reflects real files, not guesses.
- **Monorepo**: Create nested `AGENTS.md` files per workspace package when commands or stacks differ.

## Workflow Steps
1. **Inspect primary manifests**:
   - Read `package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, `docker-compose.yml`, schema files, and CI configs.
   - Pin exact framework versions and verify local docs-first conventions (never assume outdated APIs from memory).
2. **Map Ownership & Invariants**:
   - Document **Who Owns What** (e.g., Auth provider, DB, storage, billing) with an explicit rule: *ask before moving a responsibility*.
   - Identify **Design Invariants** that must never break (ownership isolation, idempotency, transactional credits/balances, forward-only state transitions, secret handling).
3. **Draft Lean `AGENTS.md` (<170 lines)**:
   - Include ONLY facts an agent cannot trivially infer by reading one file.
   - Preserve the `<!-- forgeflow:start --> ... <!-- forgeflow:end -->` managed block untouched.
   - Present the diff for user approval before overwriting existing sections.
4. **Refresh Index & Tracker**:
   - Run `forgeflow doctor` to verify line budget (<170 lines).
   - If the ForgeFlow indexer is enabled, trigger `context_reindex`.
