---
name: feedback
description: Prepare, sanitize, and submit upstream ForgeFlow bug reports or feature requests. Ground the draft in repository evidence, search existing GitHub issues for duplicates, show the exact public title/body and get explicit user approval before submitting, and route security vulnerabilities to the private GitHub security advisory form instead of a public issue.
---
# /feedback — Upstream Bug Reports & Feature Requests

## Purpose
Turn a user's bug report or feature idea into a clean, repository-grounded issue for [`GNTI-X/forgeflow`](https://github.com/GNTI-X/forgeflow) without leaking secrets or private context. The helper validates the GitHub issue-form sections, auto-fills safe bug defaults, rejects obvious secrets, and builds a prefilled form URL or submits through `gh`.

## When to Use
- The user asks to report a ForgeFlow bug, request a feature, or send feedback upstream.
- You hit a ForgeFlow CLI, skill, MCP, installer, Notice Board, or desktop defect that the user wants fixed upstream.
- **Never** use this for security vulnerabilities — route those privately (see Security Routing below).

## Workflow Steps
1. **Ground the draft in evidence**: inspect the installed version (`forgeflow --version`), platform (`uname -a` or equivalent), install method (from the user or the install path), and the relevant repo evidence — command output, exit codes, logs, file paths, and small code references. Do not fabricate versions, OS details, or reproduction steps. Ask the user only for facts code cannot prove (what they expected, why the use case matters).
2. **Search existing issues first**: run
   `gh issue list --repo GNTI-X/forgeflow --state all --search "<keywords>" --limit 20`
   (or search the repository's Issues page). If a matching issue exists, show it to the user and ask whether to add a comment or open a new one instead.
3. **Draft the exact sections**: the body must use the same `###` headings as the repository issue form. The helper rejects unknown or missing required sections and requires `Area` / `How did you install ForgeFlow?` to match the form's choices.
   - **Feature** (`--kind feature`): `### Problem / use case`, `### Proposed solution`, `### Area`, plus optional `### Alternatives considered` and `### Additional context`. `Area` must be one of: `CLI / commands`, `Agent integrations (MCP configs, skills, hooks)`, `OpenCode (first-class)`, `Tracker / ACTIVE.md / workflow`, `Context indexer / search / ONNX`, `Notice Board / desktop dashboard`, `Installers / releases / packaging`, `Documentation`, `Other`.
   - **Bug** (`--kind bug`): `### What happened?`, `### Steps to reproduce`, `### How did you install ForgeFlow?` (`install.sh`, `install.ps1`, `npx @gnti-x/forgeflow`, `cargo install / built from source`, `GitHub Release download`, `Other`), plus optional `### Which coding agent(s) are involved?` (one or more of `OpenCode`, `Claude Code`, `Cursor`, `Codex`, `Gemini CLI`, `Antigravity`, `Windsurf / Devin Desktop`, `Cline`, `Other / not agent-specific`), `### Relevant output / logs`, and `### Additional context`. Version and OS/architecture are filled automatically when omitted.
4. **Sanitize the public draft**: remove or redact secrets (API keys, tokens, passwords, private keys, cookies), `.env` values, private repository names, customer data, internal hostnames, and unreleased code paths. Keep only the minimal public-safe logs and reproduction steps. The helper refuses obvious tokens/private keys but cannot catch everything — review it yourself.
5. **Validate without submitting**:
   ```bash
   forgeflow feedback --kind feature --title "Add ..." --body-file /tmp/feedback.md --print-url
   forgeflow feedback --kind bug --title "Crash on ..." --body-file - --json   # stdin
   ```
   Fix any validation error (missing section, bad choice, obvious secret) before continuing.
6. **Get explicit approval**: show the user the exact final title, labels, full body, and target repository (`GNTI-X/forgeflow`), and ask a direct yes/no question to submit. Do not submit until the user explicitly approves that exact draft.
7. **Submit only after approval** — choose one:
   - Browser form: `forgeflow feedback ... --open` (opens the prefilled GitHub issue form; the user still clicks Submit), or give them the `--print-url` link.
   - GitHub CLI: `forgeflow feedback ... --submit` (runs `gh issue create --repo GNTI-X/forgeflow`; requires `gh auth login`). Report the created issue URL back to the user.

## Security Routing
- If the draft describes or could expose a vulnerability (auth bypass, secret leakage, command injection, path traversal, privileged file write, supply-chain issue), **do not open a public issue** and do not submit it.
- Tell the user to report it privately at <https://github.com/GNTI-X/forgeflow/security/advisories/new> with the affected version, impact, and minimal reproduction, and keep details out of public issues, committed files, and release notes.

## Rules
- Never submit, open, or post feedback without the user's explicit approval of the exact final title and body.
- Never include secrets, `.env` values, tokens, private repo names, or customer data in a public issue draft.
- Search existing issues before drafting a new one; link duplicates instead of filing another.
- Public issue titles are prefixed (`feat:` or `bug:`) by the helper; do not bypass validation by pasting raw drafts into the browser.
- Keep findings and drafts with sensitive reproductions local and gitignored; never commit them to the repository.
