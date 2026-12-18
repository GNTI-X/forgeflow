---
name: document
description: Write human-facing documentation (PR body, CHANGELOG.md entry, release notes, or postmortem) strictly from the real git diff and verified tracker logs.
---
# /document — Diff-Grounded Human Documentation

## Purpose
Produce concise, factual PR descriptions, changelog entries, release notes, or incident postmortems directly from the real `git diff` and build specs—never from guesswork.

## Rules
- Never touch application code or build specs during `/document`.
- Ground every claim in `git diff`, test outputs, and `.workflow/plans/`.
- Write PR bodies with: **Summary**, **System Design / Invariants**, **Verification Proof**, and **Migration / Rollback Notes**.
- Append user-visible changes to `CHANGELOG.md` under `[Unreleased]` or the target release tag in `.workflow/releases/`.
