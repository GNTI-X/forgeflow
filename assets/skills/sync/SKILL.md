---
name: sync
description: Reconcile AGENTS.md (<170 lines), .workflow/ACTIVE.md, scope, and spec statuses to match what the repository actually contains right now, then incrementally re-index context.
---
# /sync — Context Reconciliation & Pruning

## Purpose
Prevent context rot across long-running projects. Bring `AGENTS.md`, `.workflow/ACTIVE.md`, build spec statuses, and the semantic context index back into exact alignment with the codebase around merge or milestone boundaries.

## Workflow Steps
1. **Audit drift**:
   - Compare `AGENTS.md` claims, commands, and invariants against the actual repo.
   - Prune any command, file path, or rule that is no longer true. Keep `AGENTS.md` strictly **under 170 lines**.
   - Show the proposed `AGENTS.md` diff to the developer and wait for approval before applying.
2. **Reconcile specs & tracker**:
   - Mark shipped specs `Accepted` and record completion via `forgeflow track update`.
   - Regenerate `.workflow/ACTIVE.md` (`forgeflow track sync`) so the active window stays under 120 lines and `board.html` reflects live status.
3. **Incremental re-index**:
   - Run `forgeflow index` (or MCP `context_reindex`) so only modified files are re-embedded in milliseconds.
4. **Suggest `/clear`**: Close out cleanly so the next feature begins with a fresh context window.
