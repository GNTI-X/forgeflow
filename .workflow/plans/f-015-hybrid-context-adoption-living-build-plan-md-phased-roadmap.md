# F-015 — Hybrid context/ adoption, living build-plan.md & phased Roadmap

- **Status**: `develop` / `open`
- **Owner**: `antigravity`
- **Depth**: Beta (targeting `v0.2.0`)
- **Date**: 2026-12-20

## Goal
Combine ForgeFlow's bounded agent memory (`AGENTS.md <= 170L`, `ACTIVE.md <= 120L`, `tracker.jsonl`, incremental BLAKE3 + FTS5/ONNX search) with the human-readable `context/` workflow (`build-plan.md`, phased `progress-tracker.md`, modular `ui-*.md` and `*-plan.md` docs).

## Slices
1. **Slice 1 — Native `context/` adoption, smart categorization & large-file section reader**
   - `ProjectConfig::context_dir` + `resolved_context_dir()`
   - `CONTEXT_FILE_LIMIT = 96`, `HeadingAnchor` TOC scanning (capped at 200), `classify_context_kind()`, `context/` walking, `read_context_section()`
   - `onboarding.rs` `alt_paths` fallback + informational `build-plan.md` / `progress-tracker.md` notes
   - `crates/indexer/src/store.rs` indexing `context/` (and custom `context_dir`)
2. **Slice 2 — Dual-layer tracking: milestones, `build-plan.md`, non-destructive `progress-tracker.md`**
   - `assets/templates/BUILD_PLAN.template.md`
   - `TrackerEvent::milestone`, `status = "deferred"`, `build_plan_path()`, `progress_tracker_path()`, `sync_progress_tracker_md()` with managed markers
   - `init --context-dir`, `track add/update --milestone`, `track sync`, `context section`, `GET /api/context?heading=`
3. **Slice 3 — Notice Board & Desktop "Roadmap & Build Plan" view**
   - `BoardState`: `build_plan_path`, `build_plan_md`, `progress_tracker_path`, `milestones` (`MilestoneSummary`)
   - `assets/board.html`: Roadmap tab, grouped Context file rail, section-jump `<select>` for truncated large files
   - `desktop/`: `Tab::Roadmap`, `--tab roadmap`, grouped Context sidebar
4. **Slice 4 — Skills & managed router block alignment**
   - `AGENTS.managed-block.md`, `/onboard`, `/architect`, `/sync`

## Acceptance Criteria
- Repos with `context/` are adopted in-place with zero duplication.
- Hand-authored `progress-tracker.md` files are never clobbered.
- Large files (> 64 KiB) expose heading TOC and on-demand section reads.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo check --manifest-path desktop/Cargo.toml --locked`, and `node --check` all pass.
- Read-only smoke test against `/home/nifsec/gitcloned/caa-ai-driven-school` discovers `context/` docs cleanly without modifying the target repo.
