# Progress Tracker — forgeflow

Living roadmap grouped by milestone. For compact agent context, read `.workflow/ACTIVE.md` (<=120 lines) or search with `forgeflow search`.

<!-- forgeflow:tracker-start -->
## Tracked Milestones

> Auto-projected from `.workflow/tracker.jsonl` (15 items). Do not edit inside these markers.

### 1. General Milestones (Completed ✅ — 14/14)

- [x] **F-001**: Core CLI, skills suite & Apache-2.0 release (v0.1.0) — spec: `.workflow/plans/f-001-core-cli-skills-suite-apache-2-0-release-v0-1-0.md` — Tag v0.1.0 (b7fa383): Apache-2.0 + NOTICE, EmbeddingGemma 2 q8 runtime, security-audit skill. _(done / antigravity)_
- [x] **F-002**: Context browser, highlight-to-agent inbox & deep links — spec: `.workflow/plans/f-002-context-browser-highlight-to-agent-inbox-deep-links.md` — PR #4 (c457120): discovered context files, local .workflow/comments.json inbox, deep links. _(done / antigravity)_
- [x] **F-003**: Evidence-first /onboard & forgeflow onboard — spec: `.workflow/plans/f-003-evidence-first-onboard-forgeflow-onboard.md` — PR #5 (e70c629): deterministic recon and 5-file anti-placeholder validator. _(done / antigravity)_
- [x] **F-004**: npm trusted publishing & agent setup prompt (v0.1.1) — spec: `.workflow/plans/f-004-npm-trusted-publishing-agent-setup-prompt-v0-1-1.md` — PR #6 (04e2688) & PR #7 (ea748fd): docs/AGENT_SETUP.md and v0.1.1 npm release. _(done / antigravity)_
- [x] **F-005**: /feedback skill, verified ask-first updater & desktop tooling — spec: `.workflow/plans/f-005-feedback-skill-verified-ask-first-updater-desktop-tooling.md` — PR #8 (7412e63): crates/core/src/feedback.rs, update.rs, Rune tooling feature. _(done / antigravity)_
- [x] **F-006**: ONNX ARM64 Linux & Windows DirectML release fix — spec: `.workflow/plans/f-006-onnx-arm64-linux-windows-directml-release-fix.md` — PR #9 (81299f6): hf-hub 0.4.3 ureq, ort default-features=false, companion DirectML.dll. _(done / antigravity)_
- [x] **F-007**: Compact Context header, sticky sidebars & shared multi-project board — spec: `.workflow/plans/f-007-compact-context-header-sticky-sidebars-shared-multi-project-board.md` — PR #10 (cb15478): GET /api/projects, ?project= scoping, #project-switcher, sticky .context-side, ↑ Top button. _(done / antigravity)_
- [x] **F-008**: ForgeFlow v0.1.2 release published (15 assets + npm) — spec: `.workflow/plans/f-008-forgeflow-v0-1-2-release-published-15-assets-npm.md` — Run 50506647288: all CLI, ONNX, desktop binaries, SHA256SUMS, npm @gnti-x/forgeflow@0.1.2, GitHub Packages. _(done / antigravity)_
- [x] **F-009**: Self-onboarding complete (5/5 context files, doctor green) — spec: `.workflow/plans/f-009-self-onboarding-complete-5-5-context-files-doctor-green.md` — Populated docs/ARCHITECTURE.md, .workflow/design.md, .workflow/scope/scope.md; 7/7 MCP configs wired. _(done / antigravity)_
- [x] **F-010**: Choose lighter default embedding model — spec: `.workflow/plans/f-010-choose-lighter-default-embedding-model.md` — Decision: keep EmbeddingGemma 2 q8 for prebuilt ONNX binaries (zero user compile) and keep IndexerMode::Disabled (FTS5 + hash fallback) as default for new projects unless user opts into --indexer text-only|multimodal. _(done / human)_
- [x] **F-011**: Seed Notice Board during /onboard from real git history & scope — spec: `.workflow/plans/f-011-seed-notice-board-during-onboard-from-real-git-history-scope.md` — Updated assets/skills/onboard/SKILL.md to seed verified git history/releases (--phase done) and real scope.md next slices (--phase scope) whenever tracker.jsonl is empty. _(done / antigravity)_
- [x] **F-012**: Multi-project desktop parity & project tags — spec: `.workflow/plans/f-012-multi-project-desktop-parity-project-tags.md` — Added backwards-compatible optional tags field to RegisteredProject in crates/core/src/registry.rs, exposed tags in GET /api/projects, and displayed them in #project-switcher. _(done / antigravity)_
- [x] **F-013**: Decide commit policy for self-hosted .workflow/ & harness configs — spec: `.workflow/plans/f-013-decide-commit-policy-for-self-hosted-workflow-harness-configs.md` — Decision: track shared project memory (AGENTS.md, docs/ARCHITECTURE.md, .workflow/config.json, tracker.jsonl, ACTIVE.md, design.md, scope/scope.md, plans/) and gitignore private/local files including .workflow/comments.json. _(done / human)_
- [x] **F-014**: Replace older port 4321 board server with v0.1.2 — spec: `.workflow/plans/f-014-replace-older-port-4321-board-server-with-v0-1-2.md` — v0.1.2 live board is running on http://127.0.0.1:4322/ with the latest UI; restart/stop the legacy 0.1.1 server on port 4321 whenever convenient. _(done / antigravity)_

### 2. v0.2.0 — Hybrid Context & Roadmap (Completed ✅ — 1/1)

- [x] **F-015**: Hybrid context/ adoption, living build-plan.md & phased Roadmap — spec: `.workflow/plans/f-015-hybrid-context-adoption-living-build-plan-md-phased-roadmap.md` — Implemented Slices 1-4; all tests, clippy, JS check, and caa-ai-driven-school read-only smoke test passed. _(done / antigravity)_

<!-- forgeflow:tracker-end -->
