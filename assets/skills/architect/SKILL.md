---
name: architect
description: Make load-bearing technical decisions (stack, data model, provider, API contract, page design) and write an approved build spec in .workflow/plans/ before any code is written.
---
# /architect — Plan-Before-Code & Build Spec Authoring

## Purpose
Force clear system design before code is generated. Every load-bearing choice—database schema, auth boundary, idempotency key, failure mode, and cost budget—gets written down as a build spec and approved by the developer before `/develop` touches application code.

## When to Run
- Before building any non-trivial feature.
- Whenever `/develop` gates and flags an undecided architecture, schema, or provider choice.
- When the user says "plan with me" or "walk me through" (Design Session mode: write zero code, ask 1–2 questions at a time, hardest decisions last).

## Workflow Steps
1. **Understand**:
   - Read `AGENTS.md`, `.workflow/ACTIVE.md`, relevant source files, and installed package docs.
   - Query `context_search` (if MCP indexer is enabled) for related past plans and invariants.
2. **Ask**:
   - Surface every undecided trade-off using 2–4 concrete options with your recommended choice first.
3. **Write Build Spec (`.workflow/plans/NNN-feature-name.md`)**:
   Include every required section:
   - **Status**: `Proposed` (becomes `Approved` -> `In Progress` -> `Accepted`)
   - **Goal & Out of Scope**
   - **Design Principle** (one sentence naming the core system design rule)
   - **Data & Migrations** (tables, constraints, unique keys, migration name)
   - **Request Flow** (step-by-step path with every DB transaction and external network call marked)
   - **Invariants Touched** (which rules from `AGENTS.md` apply and how they hold)
   - **Failure Modes** (what happens if each step fails or crashes mid-flight)
   - **Trade-offs** (chosen option vs. strongest rejected alternative and why)
   - **Cost & Verification Budget** (paid API/AI calls per user action and max budget for real tests)
   - **Acceptance Criteria** (concrete, testable checklist)
4. **Stop & Wait for Approval**:
   - Write **NO application code**. Summarize the spec and ask: *Approve & build now*, *Approve & build in a fresh session*, or *Revise*.
   - Update `build-plan.md` (in `context/` or `.workflow/`) with the current objective and approved step-by-step sequence, and log the spec via `forgeflow track add --milestone "<Phase>"` so `ACTIVE.md`, `progress-tracker.md`, and the Notice Board Roadmap view reflect it.
