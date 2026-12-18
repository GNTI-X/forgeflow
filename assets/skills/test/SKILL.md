---
name: test
description: Write a senior regression and behavioral test suite for uncommitted or recently changed code, covering normal paths, edge cases, error states, and architectural invariants.
---
# /test — Behavioral & Invariant Test Suite

## Purpose
Ensure that what was proven once stays proven. Write real tests against the project's actual test runner—no fake mocks that hide broken database transactions or ownership bugs.

## Workflow Steps
1. **Detect test framework**: Check `AGENTS.md` and workspace manifests (Vitest, Jest, Playwright, `cargo test`, `go test`, `pytest`). Save the framework command to `AGENTS.md` if missing.
2. **Cover all 4 layers**:
   - **Happy path**: Matches build spec acceptance criteria.
   - **Edge cases & boundaries**: Empty inputs, pagination limits, concurrent double-submits.
   - **Invariants & security**: Ownership isolation (404 on foreign IDs), atomic credit/state transitions, idempotency keys.
   - **Regression**: Any bug handed off from `/debug`.
3. **Run & Prove**:
   - Execute the full relevant test suite and verify zero flakes and zero skipped assertions.
   - Log test completion via `forgeflow track update`.
