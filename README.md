# ForgeFlow

**Universal agentic engineering workflow CLI, scalable sharded project tracker, zero-build HTML Notice Board, and opt-in EmbeddingGemma 2 ONNX context indexer (zero Ollama) for every coding agent.**

Works seamlessly with **OpenCode, Antigravity, Claude Code, Cursor, Codex, Gemini CLI, Windsurf, and Cline**.

---

## Why ForgeFlow?
- **One command, every coding agent**: Auto-detects installed agents and installs all 9 canonical `SKILL.md` phase workflows (`/scope`, `/audit`, `/architect`, `/develop`, `/check`, `/test`, `/document`, `/sync`, `/debug`) plus lifecycle hooks.
- **Zero context rot**: Injects an idempotent managed block into `AGENTS.md` (with a 170-line rot guard) and supports both **greenfield** and **brownfield** repos.
- **Scales to 10,000+ tracker items**: Stores history in append-only `.workflow/tracker.jsonl` + sharded `.workflow/plans/NNN-feature.md`, while auto-generating a capped `.workflow/ACTIVE.md` (<=120 lines) that agents read by default.
- **Local HTML Notice Board**: Zero-build `.workflow/board.html` (or live `forgeflow board --serve`) gives humans a visual Kanban board and activity timeline without adding a single token to agent prompts.
- **Opt-In EmbeddingGemma 2 Indexer + MCP Server (No Ollama)**: In-process Rust ONNX runtime (`onnx-community/embeddinggemma-2-ONNX`) with **Text-only (`270M q4`, ~175 MB)** or **Multimodal (`440M` text + images)** modes, BLAKE3 incremental hashing (only changed files re-embed), bundled SQLite FTS5 + 256d MRL vector search, and a built-in stdio MCP server (`forgeflow mcp`).
- **Optional Native Multi-Project Dashboard (`desktop/`)**: Powered by [`anomalyco/rune`](https://github.com/anomalyco/rune), reading `~/.config/forgeflow/projects.json` so you can monitor all your projects, notice boards, and context files in one GPU-rendered Rust app.

---

## Quick Start

### 1. Install
```bash
# Via curl (Linux / macOS)
curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh

# Or via npx (downloads the prebuilt native Rust binary)
npx forgeflow init

# Or build from source with Cargo
cargo install --path crates/cli
# With in-process EmbeddingGemma 2 ONNX enabled:
cargo install --path crates/cli --features onnx
```

### 2. Initialize Any Project (Greenfield or Brownfield)
```bash
# Auto-detect installed agents, inject AGENTS.md, create .workflow/ + board.html
forgeflow init

# Install for ALL supported coding agents + enable text-only semantic indexer
forgeflow init --all-agents --depth beta --indexer text-only

# Enable multimodal indexer (text + UI mockups/screenshots/diagrams)
forgeflow init --all-agents --indexer multimodal
```

### 3. Daily Workflow
```bash
forgeflow status                         # Compact health & AGENTS.md line budget
forgeflow doctor                         # Verify 170-line budget & managed blocks
forgeflow track add "Billing idempotency" --phase architect --agent opencode
forgeflow track update F-001 --phase develop --status in_progress
forgeflow track sync                     # Refresh capped ACTIVE.md + board-data.js
forgeflow board --serve                  # Open live Notice Board at http://127.0.0.1:4321
forgeflow index                          # Sub-second BLAKE3 incremental re-index
forgeflow search "idempotency credits"   # Sub-second semantic + FTS5 recall
forgeflow projects                       # List all tracked repos on this machine
```

### 4. Connect MCP Server to Any Coding Agent
Point OpenCode, Claude Code, Antigravity, Cursor, or Codex to:
```json
{
  "mcpServers": {
    "forgeflow": {
      "command": "forgeflow",
      "args": ["mcp"]
    }
  }
}
```
Exposed MCP tools: `context_search`, `context_reindex`, `tracker_query`, `tracker_log`, and `project_status`.

### 5. Optional Multi-Project Desktop Dashboard (`anomalyco/rune`)
```bash
cd desktop
cargo run
```

---

## License

Apache License 2.0 — see [LICENSE](LICENSE) and [NOTICE](NOTICE).
