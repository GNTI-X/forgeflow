---
name: check
description: Verify a change before merge in two modes: /check verify runs the real app against acceptance criteria; /check review performs a fresh-eyes senior architectural review and writes findings to .workflow/reviews/.
---
# /check — Live Verification & Fresh-Eyes Code Review

## Modes
- **`/check verify`**: Proves the feature actually works in the running application against its build spec acceptance criteria.
- **`/check review`**: Performs a read-only senior architectural review (ideally in a fresh session or second model) and writes findings sorted worst-first into `.workflow/reviews/NNN-review.md`.

## Security Handoff
- `/check review` is the general senior review, not the dedicated vulnerability audit. When a change crosses a trust boundary (auth, input parsing, file/network access, secrets, permissions, payments, or tenant data), invoke `/security-audit` in **diff review** mode after `/test` and before `/document`/merge.
- For GA or a release, run `/security-audit` in **full audit** mode first to establish a baseline; later changes use its diff review against that baseline.
- Keep security reports, baselines, and sensitive review notes under `.workflow/security/` or `.workflow/reviews/`. Both directories are gitignored and must never be committed or published.

## `/check verify` Steps
1. Read the feature's build spec acceptance criteria and `AGENTS.md` invariants.
2. Run the real app, database migrations, and proof scripts listed in `AGENTS.md`.
3. For UI changes: inspect desktop and mobile viewports (or headless screenshots) against the target design.
4. Confirm negative paths (404 on non-owned resources, double-click idempotency, invalid input rejection).
5. Log verification result via `forgeflow track update`.

## `/check review` Steps
1. Inspect `git diff` against the spec's invariants, failure modes, and acceptance criteria.
2. **Read-only rule**: Never silently edit code during `/check review`. Write findings to `.workflow/reviews/` ordered **Critical -> High -> Medium -> Nit** with exact file paths, line numbers, and concrete fixes.
3. Present findings so the developer decides what to fix before merge.
