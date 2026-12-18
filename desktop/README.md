# ForgeFlow Desktop (`anomalyco/rune`)

Optional native GPU-rendered multi-project dashboard for ForgeFlow, kept separate from the core CLI so `forgeflow` stays lightweight and SSH-friendly.

## Features
- **Multi-Project Sidebar**: Automatically discovers every repo registered in `~/.config/forgeflow/projects.json`.
- **Kanban Notice Board**: View tasks across `Scope`, `Architect`, `Develop`, `Verify`, and `Done`.
- **Context Inspector**: Inspect `.workflow/ACTIVE.md` and `AGENTS.md` line budgets per project.
- **Agent-Verifiable Headless Mode**: Powered by `anomalyco/rune`, coding agents can render frames to PNG and inspect the element tree headlessly.

## Running Locally
```bash
cd desktop
cargo run
```
