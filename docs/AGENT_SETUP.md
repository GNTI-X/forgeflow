# Agent setup prompt

Copy the prompt below into your coding agent (OpenCode, Claude Code, Cursor, Codex, Gemini CLI, Antigravity, Windsurf, Cline, or any agent with shell access) from your project root. The agent installs ForgeFlow if needed, initializes the repository, follows the installed `/onboard` skill, and verifies completion before reporting back.

## Copy-paste prompt

```text
Set up ForgeFlow in this repository and onboard it end to end. ForgeFlow is the Apache-2.0 workflow CLI and skills suite at https://github.com/GNTI-X/forgeflow. Work autonomously, do not commit or push, and do not change application code.

1. Ensure the CLI is available. Run `forgeflow --version`. If it is missing:
   - macOS/Linux: `curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh`
   - Windows (PowerShell): `irm https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.ps1 | iex`
   - The installers put the binary in `~/.local/bin` (`%USERPROFILE%\.local\bin` on Windows); add that directory to PATH or call the binary by its full path. If installation fails, fall back to `cargo install --git https://github.com/GNTI-X/forgeflow --locked forgeflow`. If you cannot install it, stop and show me the exact error.
2. From the repository root, run `forgeflow init`. It is idempotent and non-destructive: it detects installed coding agents, installs ForgeFlow's skills (including `/onboard`), wires the ForgeFlow MCP server and hooks, adds only its managed block to `AGENTS.md`, and creates `.workflow/`. If it did not install skills for your harness, rerun `forgeflow init --all-agents`.
3. Now execute the installed `/onboard` skill in this session. Read the `onboard/SKILL.md` that `init` installed (for example `.claude/skills/onboard/SKILL.md`, `.opencode/skills/onboard/SKILL.md`, `.cursor/skills/onboard/SKILL.md`, or `.agents/skills/onboard/SKILL.md`) and follow it exactly. In summary:
   - Run `forgeflow onboard --json`, then inspect the repository yourself: manifests, lockfiles, source, routes/schema, config, CI, tests, styles/tokens, docs, and git history.
   - Infer everything the code proves and cite real paths and commands; never invent facts. Ask me at most 5 concise numbered questions for what the code cannot answer, each with your best default. If I do not answer, record explicit assumptions and open questions instead of waiting or guessing.
   - Populate `AGENTS.md` (≤170 lines; leave the `<!-- forgeflow:start -->` / `<!-- forgeflow:end -->` managed block untouched), `README.md` (keep existing voice, content, and attribution), `docs/ARCHITECTURE.md`, `.workflow/design.md`, and `.workflow/scope/scope.md` with detailed, project-specific content. Leave no `TBD`, template/starter text, or empty headings, and never copy `.env` values or secrets into any file.
4. Verify before finishing: `forgeflow onboard --check` must exit 0 (5/5 context files ready) and `forgeflow doctor` must report `Project onboarding complete`. Fix anything flagged and rerun until both pass.
5. Report what you installed, files written or updated, key facts you inferred, questions asked plus assumptions/open questions, and the verification output. End with the recommended next step (`/scope`) and remind me to reload or restart this harness so the newly installed skills and ForgeFlow MCP server load.
```

## One-line alternative

If your agent can fetch URLs, paste this instead:

```text
Read https://raw.githubusercontent.com/GNTI-X/forgeflow/main/docs/AGENT_SETUP.md and follow the "Copy-paste prompt" section to set up ForgeFlow in this repository end to end.
```

## What the agent does

1. **Installs ForgeFlow** when `forgeflow` is not already on `PATH`: macOS/Linux use [`scripts/install.sh`](https://github.com/GNTI-X/forgeflow/blob/main/scripts/install.sh), Windows uses [`scripts/install.ps1`](https://github.com/GNTI-X/forgeflow/blob/main/scripts/install.ps1), and `cargo install` works as a source fallback.
2. **Runs `forgeflow init`** — detects installed coding agents, installs all 12 skills (including `/onboard` and `/handoff`), wires the ForgeFlow MCP server and hooks, adds the managed block to `AGENTS.md`, and creates `.workflow/` (tracker, `ACTIVE.md`, design template, scope baseline, Notice Board).
3. **Follows `/onboard`** — runs `forgeflow onboard --json`, inspects manifests, source, config, CI, tests, styles, docs, and git history, asks at most five questions for non-inferable intent, then writes `AGENTS.md`, `README.md`, `docs/ARCHITECTURE.md`, `.workflow/design.md`, and `.workflow/scope/scope.md` with verified project-specific content and no placeholders.
4. **Verifies** — `forgeflow onboard --check` must exit 0 (5/5 context files ready) and `forgeflow doctor` must report `Project onboarding complete`.
5. **Reports** — what was installed, files written, inferred facts, questions/assumptions, verification output, the next step (`/scope`), and a reminder to reload the harness so the newly installed skills and MCP server load.

Nothing is committed or pushed, application code is not modified, and user-authored content outside the managed block in `AGENTS.md` and existing `README.md` content are preserved. Secrets and `.env` values are never copied into context files.

## What gets added to your repository

- Skill directories for the detected agents (for example `.claude/skills/`, `.opencode/skills/`, `.cursor/skills/`, `.agents/skills/`), each with all 12 skills.
- MCP config entries for the detected agents (`forgeflow` → `forgeflow mcp`) and supported lifecycle hooks, including the git post-commit hook.
- `.workflow/` with `config.json`, `ACTIVE.md`, `tracker.jsonl`, `design.md`, `scope/scope.md`, `board.html`, and a `.gitignore` for private/runtime state.
- The managed ForgeFlow block in `AGENTS.md` (appended or replaced in place; user content outside the block is never touched).
- Detailed project documentation: `README.md` (gap-filled, existing content preserved), `docs/ARCHITECTURE.md`, `.workflow/design.md`, and `.workflow/scope/scope.md`.

Tracked files can be reviewed with `git status` and `git diff` before you commit.

## Manual setup

Prefer to run the commands yourself?

```bash
# macOS / Linux
curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
forgeflow --version

forgeflow init
forgeflow onboard          # readiness check + repository recon
```

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.ps1 | iex
$env:Path = "$HOME\.local\bin;$env:Path"
forgeflow --version
forgeflow init
forgeflow onboard
```

Then open your coding agent in the repository and run `/onboard`. Verify with:

```bash
forgeflow onboard --check  # exits 0 when all 5 context files are ready
forgeflow doctor           # reports onboarding status, budgets, MCP wiring, private ignores
```

## Troubleshooting

- **`forgeflow: command not found` after install** — the installer writes to `~/.local/bin/forgeflow` (`%USERPROFILE%\.local\bin\forgeflow.exe` on Windows). Add that directory to `PATH` or invoke the binary by its full path for the current session.
- **Skills or MCP are not visible yet** — restart or reload your coding agent so it picks up the new skill directories and MCP server. In the meantime, the agent can read the installed skill file directly from `.claude/skills/onboard/SKILL.md`, `.opencode/skills/onboard/SKILL.md`, `.cursor/skills/onboard/SKILL.md`, or `.agents/skills/onboard/SKILL.md`.
- **Only `.agents/skills/` was installed** — your harness was not auto-detected. Rerun `forgeflow init --all-agents` (idempotent) or `forgeflow init --agents <list>`.
- **`npx @gnti-x/forgeflow` fails** — the npm launcher downloads the prebuilt binary for your platform from GitHub Releases. Check network access to GitHub and that your OS/architecture is supported; you can also use the install script, the [GitHub Packages registry](https://github.com/GNTI-X/forgeflow/pkgs/npm/forgeflow), or `cargo install --git https://github.com/GNTI-X/forgeflow --locked forgeflow`.
- **Offline or no install permissions** — download the binary for your platform from [GitHub Releases](https://github.com/GNTI-X/forgeflow/releases), `chmod +x` it, and put it on `PATH`; or build from a local checkout with `cargo install --path crates/cli`.
