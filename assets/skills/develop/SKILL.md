---
name: develop
description: Build a feature, UI, or backend slice strictly from its approved build spec in .workflow/plans/. Gates back to /architect if a load-bearing decision is missing.
---
# /develop — Spec-Driven Implementation

## Purpose
Implement an approved feature step-by-step, enforcing architectural invariants, keeping UI aligned with `design.md` tokens, and deleting replaced legacy code so two implementations never coexist.

## Pre-Flight Gate
1. Check `AGENTS.md`, `.workflow/ACTIVE.md`, and the target `.workflow/plans/NNN-feature.md`.
2. **Architecture Gate**: If implementing requires inventing an undecided schema, provider, security rule, or major layout, **STOP** and route to `/architect`.
   - Shortcuts allowed: one-sentence trivial edits (e.g., "make the sidebar narrower") or prompts explicitly starting with `just do it`.
   - If the user overrides the gate, record an `Assumed` spec in `.workflow/plans/` and flag it in the tracker for later ratification.

## Workflow Steps
1. **Mark In Progress**: Update the spec status line to `In Progress` and log the transition via `forgeflow track update`.
2. **Build Incrementally**:
   - Follow docs-first for installed dependency versions.
   - For UI work: map every color, spacing, radius, and typography rule to theme tokens in `design.md` / CSS. Never invent fake testimonials, logos, or usage metrics; ask before substituting stock images.
   - Delete superseded code cleanly rather than leaving dead branches.
3. **Self-Verify & Commit**:
   - Run the exact lint, typecheck, and build commands listed in `AGENTS.md`.
4. **Structured Closeout Report**:
   End every `/develop` run with this exact 6-part report:
   - **Done**: Files changed and capabilities added.
   - **Verified**: Exact commands/checks run and observed outputs.
   - **Design**: System design principle applied and `AGENTS.md` invariants touched.
   - **Spent**: Paid API/generation credits consumed during testing (or `$0 / none`).
   - **Test Yourself**: 1–3 concrete manual checks for the human developer.
   - **Notes / AGENTS.md Updates**: Any newly discovered gotchas proposed for `AGENTS.md` (require user approval).
