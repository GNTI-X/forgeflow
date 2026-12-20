---
name: onboard
description: Evidence-first onboarding for any repository, especially an existing codebase with no docs. Inspect manifests, source, config, CI, tests, tokens, and git history; infer everything the repo proves; ask the user only what code cannot answer; then populate AGENTS.md, README.md, docs/ARCHITECTURE.md, .workflow/design.md, and .workflow/scope/scope.md in detailed, project-specific prose with no TBD or template placeholders.
---
# /onboard — Evidence-First Codebase Onboarding

## Purpose
Turn a repository into a fully documented, agent-ready ForgeFlow project in one pass. Infer everything derivable from the codebase first; ask the user only for what the repository cannot prove; then write all five context files with concrete, verified, project-specific detail.

This is repository onboarding, not a security review. For vulnerability work use `/security-audit`.

## When to Run
- **Any existing/brownfield codebase**, including one with zero documentation: run `/onboard` before planning or feature work.
- **Right after scaffolding a greenfield stack**: run `/onboard` after `/scope` + `/architect` + scaffolding so the context reflects real files.
- **Incomplete onboarding**: whenever `forgeflow onboard`, `forgeflow status --compact`, or `forgeflow doctor` reports onboarding incomplete, or when context files still contain starter/template text or `TBD`.
- **Refresh**: re-running `/onboard` on an already-onboarded repo verifies and updates the context without clobbering good user-authored content.

## Non-Negotiable Contract (Anti-Laziness)
1. **Inspect before writing.** Run `forgeflow onboard --json` and read the actual manifests, source, configs, CI, tests, schema, styles, and docs. Never describe a stack, command, route, token, or invariant you did not verify in the repository. Cite repo-relative evidence paths in the documents you write.
2. **No placeholders or boilerplate.** When you finish, the five files must contain zero `TBD` tokens, zero `forgeflow:` starter/template markers, zero untouched template lines ("None recorded yet.", "Clean, high-contrast, minimal.", `<placeholder>` text), and zero empty headings. Every section has real project-specific content or is deliberately omitted with a reason. A file that merely renamed the template is a failure.
3. **Infer first, ask second.** If the repository answers it (languages, versions, scripts, entrypoints, routes, schema, tokens, tests, ownership paths), do not ask the user. Ask only what code cannot prove: product purpose and target users, non-goals, pricing/tenancy/business rules, external operational constraints, ambiguous ownership, or user-confirmed workflow depth.
4. **Ask concisely and only once.** Batch unresolved questions into at most **5 numbered questions**, each with your best inferred default. Prefer multiple choice. Wait for answers when interactive. If answers are unavailable or the user declines, proceed with explicit `Assumption (unconfirmed): …` entries under `## Open Questions` in the relevant document and list them in your final report — never silently invent or leave `TBD`.
5. **Bounded but detailed.** `AGENTS.md` stays **≤170 lines including the managed block** and `.workflow/ACTIVE.md` stays auto-generated **≤120 lines**. Deep evidence goes to `docs/ARCHITECTURE.md`, `.workflow/design.md`, `.workflow/scope/scope.md`, and `README.md`; `AGENTS.md` is a dense index of non-inferable truths plus pointers to those files.
6. **Non-destructive.** Preserve the `<!-- forgeflow:start --> … <!-- forgeflow:end -->` block exactly. Preserve existing user-authored docs and README voice; extend and correct them rather than overwriting. Never delete user sections, badges, license notices, or attribution. Never copy secrets or `.env` values into any file.
7. **Verify before claiming done.** Run `forgeflow onboard --check` (and `forgeflow doctor`); onboarding must report `complete: true` (5/5) with a zero exit code before you report success.

## Step 1 — Recon (before writing anything)
If `.workflow/config.json` is missing, run `forgeflow init` once first (it creates `.workflow/`, the starter `AGENTS.md` + managed block, the design template, and this skill); if the skill looks stale, run `forgeflow upgrade`. Then run `forgeflow onboard` (add `--json` when you need full structured data, or `--check` to get a non-zero exit code while onboarding is incomplete). Also check `forgeflow context list --json` and `forgeflow comments list --status open`; existing notes or comments may flag gaps. Then inspect:

- **Manifests, versions, commands**: `package.json` + lockfile, `Cargo.toml`/`Cargo.lock`, `pyproject.toml`/`requirements.txt`, `go.mod`, `Gemfile`, `pom.xml`/`build.gradle*`, `composer.json`, `*.csproj`, `Makefile`/`justfile`, workspace configs, Dockerfiles/compose. Read scripts and CI to verify every command you document.
- **Entrypoints and architecture**: `main`/`lib`/bin files, HTTP/GraphQL/RPC routes, CLI definitions, workers/jobs/cron, serverless handlers, frontend pages/components/state, module boundaries, shared packages, generated code.
- **Data and state**: database engine, schemas/models/migrations, queues/topics, object storage, caches, auth/session model, transaction boundaries.
- **Interfaces and config**: public endpoints or operations, CLI commands/flags, env vars (names + purpose from `.env.example`, config loaders, docs — never values), feature flags, third-party integrations and which module owns each.
- **Quality and delivery**: test directories/frameworks/naming/fixtures, lint/format/typecheck config, CI jobs and matrix, release/packaging scripts, pre-commit hooks, coverage gates.
- **Design and UX**: CSS/Tailwind/theme tokens, fonts, colors, spacing, radii, shadows, breakpoints, component library, icons, interaction states, accessibility. For non-UI projects, capture output/report/CLI/prompt conventions and formatting instead.
- **History and governance**: recent `git log`, tags/releases, `CONTRIBUTING`, `SECURITY`, `CODEOWNERS`, `LICENSE`/`NOTICE`, ADRs or existing docs, open tracker items/plans.
- **Existing context**: read `AGENTS.md`, `README.md`, `docs/**`, `.workflow/design.md`, `.workflow/scope/scope.md`, `.workflow/ACTIVE.md`. Separate what is verified from stale or placeholder text.

## Step 2 — Fact Sheet and Gap Questions
Classify every finding as **Verified** (path/command proves it), **Inferred** (strong but unconfirmed), or **Unknown** (only the user can answer). Ask the user only the Unknown items that change the documentation. Keep questions concise, numbered, and batched. Do not stall on questions whose answers are not required to write accurate documentation — record those as open questions instead.

## Step 3 — Write All Five Context Files in Detail
Read existing files first. Keep them project-specific: names, paths, commands, tokens, routes, tables, and invariants from this repository.

1. **`AGENTS.md` (≤170 lines, managed block last and untouched)**
   - `## What This Project Is`: 2–4 concrete sentences naming the product, users, core loop, and domain.
   - `## Commands`: exact verified install, dev, build, test (full + single), lint, typecheck, format, migration, and run commands copied from manifests/CI/README. Omit scripts that do not exist; never invent commands.
   - `## Docs First`: real frameworks/libraries with pinned versions and where their docs/rules live.
   - `## Who Owns What`: one bullet per real module/service/package with its path and responsibility; name external services and their owning integration path. Keep "ask before moving a responsibility".
   - `## Architecture`: 3–8 lines on runtime/data flow and key directories, pointing to `docs/ARCHITECTURE.md`.
   - `## Design Invariants`: concrete, code-grounded rules that must not break (tenant/ownership scoping, transaction and idempotency boundaries, state machines, auth boundaries, secret handling, private findings, migration rules). Keep generic entries only when the repo actually follows them; add the repo-specific ones you discovered.
   - `## Conventions & Gotchas`: real sharp edges from the code/config/history (generated files, migration ordering, error shapes, test setup, feature flags, platform-specific behavior).
   - Keep `## Reporting Format`. Remove starter comments and every placeholder line.

2. **`docs/ARCHITECTURE.md` (deep reference; size to fit the repo)**
   Cover: System Overview (problem, context, runtime shape); Component Map (each module/package/service, its path, responsibility, dependencies); Runtime and Request Flows (numbered steps for primary request/CLI/job paths with file pointers); Data Model (entities/tables/files, relationships, indexes/constraints, migrations); Interfaces (HTTP/GraphQL/RPC routes with methods and handler paths, CLI commands/flags, events/queues, env var table with name, purpose, required/default — no secret values); External Integrations and ownership; Auth and Trust Boundaries; Failure Modes and Invariants (what fails, retries, idempotency, transaction edges); Testing Strategy (frameworks, locations, run commands, CI gates); Build, Packaging, Deploy and local prerequisites; Known Limitations and Open Questions.

3. **`.workflow/design.md` (replace any template completely)**
   Document the real design system from the code: visual direction and evidence; color tokens with actual values and source files; typography (families, scale, weights, line heights); spacing/radius/shadow/motion tokens; layout and responsive breakpoints; component inventory and states (hover, focus, disabled, loading, empty, error); accessibility and contrast rules; content voice and truthfulness rules; a verification checklist tailored to this project's actual preview/test commands. For CLI/API/non-UI projects, document the real output formats, table/report layout, error style, prompts, and UX conventions instead — never ship a generic UI template.

4. **`.workflow/scope/scope.md` (baseline living scope)**
   Include `# Product Scope — <name>`, `## Goal and Current State` (what exists now, verified), `## Users and Use Cases` (label user-confirmed vs inferred), `## Shipped Capabilities` (grouped, with code paths), `## Constraints and Non-Goals` (explicit out-of-scope items; label confirmed vs inferred), `## Candidate Next Slices` (evidence-based opportunities from TODOs/issues/tracker/docs — clearly candidates, not commitments), `## Open Questions` (unanswered user questions/assumptions), and `## Workflow Depth` (recommended depth Prototype/Alpha/Beta/GA with rationale).

5. **`README.md`**
   - Missing or stub: write a complete README — title, 1–2 paragraph product description, key features, quickstart with prerequisites and verified commands, configuration/env vars, architecture/docs links, project structure, testing, contributing and license/attribution (preserve existing LICENSE/NOTICE references).
   - Existing real README: preserve its content, voice, badges, and attribution; verify commands/links/versions; fill only missing critical sections and fix clear drift. If a user-authored claim conflicts with code, flag it in your report rather than silently rewriting their narrative.

6. **Tracker, Build Plan, Notice Board, and index**: never invent roadmap commitments or fake shipped items.
   - If the repository already has a top-level `context/` folder (e.g. `context/architecture.md`, `context/ui-tokens.md`, `context/build-plan.md`, `context/progress-tracker.md`), **adopt it in-place** instead of duplicating files into `.workflow/`. `forgeflow onboard` recognizes those equivalents automatically.
   - If `build-plan.md` is missing or still contains template placeholders, populate it with the current objective and step-by-step implementation sequence.
   - When `.workflow/tracker.jsonl` is empty (so the Notice Board would look blank after onboarding), **seed it from verified repository evidence**:
     - Add real shipped milestones with `--phase done --milestone "<Phase Name>"` backed by actual git tags, releases, merged PRs, `progress-tracker.md` phases, or CHANGELOG entries (include the tag/PR/commit ref in `--notes`).
     - Add real open/candidate next slices with `--phase scope` (or `--phase architect`) and `--milestone` sourced directly from `## Candidate Next Slices` and `## Open Questions` in `.workflow/scope/scope.md`, clearly labeled as inferred/open decisions when unconfirmed.
   - Ensure `.workflow/scope/scope.md` stays consistent with `.workflow/tracker.jsonl`.
   - Run `forgeflow track sync` so `.workflow/ACTIVE.md`, `progress-tracker.md` (non-destructively inside managed markers), `board-data.js`, and the global registry reflect the seeded board, and run `forgeflow index` when the indexer is enabled.

## Step 4 — Self-Review Gate (must pass before reporting)
- [ ] `forgeflow onboard --check` exits zero with `onboarding.complete: true` and `5/5` ready; `forgeflow doctor` reports onboarding complete.
- [ ] `AGENTS.md` is ≤170 lines, contains the untouched managed block, and has no starter comment or `TBD`.
- [ ] Leftover scan is clean across all five files: search for `TBD`, `TODO<`/placeholder markers, `forgeflow:onboarding-starter`, `forgeflow:design-template`, `None recorded yet`, `Clean, high-contrast, minimal`, and "run /onboard" placeholder instructions. Legitimate mention of the `/onboard` skill in project docs is fine; leftover template instructions are not.
- [ ] Every documented command exists in manifests/CI/Makefile; every cited path exists; versions match manifests/lockfiles.
- [ ] All five files are present, substantive, and project-specific; design and scope have their required sections; architecture has components, data, flows, interfaces, and tests.
- [ ] Unanswered user questions are recorded as explicit assumptions/open questions and summarized in the final report. No secrets or env values were copied.
- [ ] `forgeflow context list` lists the new context files (scope, architecture, design, README, AGENTS).
- [ ] If `.workflow/tracker.jsonl` was empty, it is now seeded with verified shipped milestones (`--phase done`) and real open/candidate items (`--phase scope`/`architect`), synced via `forgeflow track sync` so the Notice Board immediately reflects where the project is and what is next.

## Step 5 — Report
Summarize: files written/updated; the strongest inferred facts; questions asked and answers (or assumptions/open questions); verification results; and the next phase (`/scope` to plan the next slice, or `/architect` if scope already exists). For monorepos where packages have different stacks or commands, optionally add nested `AGENTS.md` files per package after the root context passes.

## Partial / Edge Cases
- **Nearly empty scaffold**: infer verified scaffold facts and state honestly what exists; put product intent in Open Questions/assumptions — do not fabricate features to make sections look full. The five files must still be substantive and placeholder-free.
- **Huge repository**: use `forgeflow onboard --json` plus targeted directory reads; do not read vendored/generated/build output. Prioritize entrypoints, manifests, routes, schema, config, tests, and styles. Mention bounded evidence in Architecture if some subsystems were not inspected.
- **Existing docs already excellent**: verify, fill gaps, and update stale facts; do not destroy good prose just to restyle it.
