# Project Agent Context (`AGENTS.md`)

> Holds every architectural decision and invariant that is **still true**. Keep strictly under **170 lines**. History lives in `.workflow/plans/` and `.workflow/tracker.jsonl`.

## What This Project Is
<!-- 2–3 sentences describing the product, users, and core loop. Run /audit to populate. -->
TBD — run `/audit` (existing codebase) or `/scope` (new project).

## Commands
- **Dev**: `TBD`
- **Build**: `TBD`
- **Test**: `TBD`
- **Lint / Typecheck**: `TBD`
- **Workflow Status**: `forgeflow status`

## Docs First
Never assume framework APIs from memory. Check exact pinned versions in project manifests and read local package docs or vendor skills before writing code.

## Who Owns What
<!-- Every service/module gets one clear responsibility. Ask before moving a responsibility. -->
- **Auth / Identity**: TBD
- **Primary Database**: TBD
- **Storage / Media**: TBD
- **Billing / Payments**: TBD

## Design Invariants
1. **Ownership Isolation**: Every read/write filters by owner/tenant ID; unauthorized lookups return `404` (never leak existence).
2. **Atomic State & Credits**: Balance/quota checks and mutations happen in a single DB transaction.
3. **Idempotency**: Paid or side-effecting operations require a unique idempotency key so retries/double-clicks never double-execute.
4. **Forward-Only Status**: Job/order state machines only transition forward (`queued -> running -> succeeded | failed`).
5. **Secrets**: Never hardcode or commit credentials; load exclusively from environment variables.
6. **Private Findings**: Security audit reports, baselines, SARIF/JSON artifacts, and review findings stay in `.workflow/security/` or `.workflow/reviews/` (both gitignored). Never commit or publish them.

## Reporting Format (After Every `/develop`)
Always report: **Done** | **Verified** | **Design** (principle + invariants touched) | **Spent** (API/AI cost) | **Test Yourself** | **Notes / Proposed AGENTS.md Updates**.

## Known Gotchas
<!-- Add hard-won lessons here only when approved. Prune via /sync when fixed. -->
- None recorded yet.
