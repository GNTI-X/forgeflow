---
name: handoff
description: Switch between coding agents or harnesses — surface where another local agent (OpenCode, Claude Code, Codex, Antigravity, Copilot) stopped, report its latest request and stopping point, and continue the work cleanly.
---
# /handoff — Cross-Harness Continuity

## Purpose
Pick up work across coding-agent harnesses without losing the thread. ForgeFlow reads each installed harness's local session store (read-only), combines the latest request + stopping point + resume hint with `.workflow/ACTIVE.md`, tracker items, and git state, and gives the current agent an exact place to continue from.

## When to Use
- The user asks to check another harness's status ("where did Antigravity stop?", "what was Claude Code doing?", "continue from Codex").
- You are starting in a different harness from the previous session.
- You are pausing and want the next agent to resume cleanly.

## Workflow Steps
1. **Generate the brief**: run `forgeflow handoff` (or MCP `handoff_brief`). Add `--write` to also save the gitignored `.workflow/HANDOFF.md`; use `--harness <name>` or `--all-projects` when the work may have happened in another directory.
2. **Report the handoff**: summarize each relevant session with harness, title, updated time, last user request, stopping point, workspace, local artifacts, and resume hint. Cross-check the tracker priority items and git state.
3. **Resume**: open `.workflow/ACTIVE.md` and the active plan, then continue from the stopping point. If no session matches the project, say so and try `forgeflow handoff --all-projects --harness <name>`.
4. **Leave a clean handoff**: update the tracker with the current state and next step (`forgeflow track update <id> --notes "next: ..."`), then run `forgeflow handoff --write` before stopping.

## Rules
- Session stores are read-only and local; never copy transcripts, secrets, or private security findings into committed files.
- `.workflow/HANDOFF.md` is gitignored. Keep handoff notes local.
- Never invent session content: if a store is missing or has no captured assistant response, state that explicitly.
