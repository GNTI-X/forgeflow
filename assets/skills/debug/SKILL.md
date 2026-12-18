---
name: debug
description: Diagnose a failure, isolate the root cause, apply the smallest clean fix, and hand off a regression test to /test. Works anytime without needing a scope or spec.
---
# /debug — Disciplined Root-Cause Loop

## Purpose
Stop symptom-patching. Classify the failure before touching code:
- **Targeted fix**: Isolated bug -> reproduce, find root cause, apply minimal fix, add regression test.
- **Hard reset**: Polluted chat session or tangled partial edits -> stop patching, summarize state, `/clear`, start fresh.
- **Rethink**: Broken architectural assumption -> escalate to `/architect` instead of layering hacks.

## Workflow Steps
1. **Reproduce first**: Run the failing command, test, or request and capture the exact error/stack trace.
2. **Trace root cause**: Inspect the real code path and data state (never guess from stale memory).
3. **Minimal fix**: Change the smallest surface area required while preserving every `AGENTS.md` invariant.
4. **Regression handoff**: Hand the exact reproduction case to `/test` (or write the regression test directly) and log any hard-won gotcha for `AGENTS.md`.
