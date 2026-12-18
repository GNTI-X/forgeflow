#!/usr/bin/env sh
# ForgeFlow post-commit hook: regenerates ACTIVE.md, board-data.js, and runs incremental BLAKE3 re-index.
if command -v forgeflow >/dev/null 2>&1; then
  forgeflow track sync --quiet 2>/dev/null || true
  forgeflow index --quiet --changed-only 2>/dev/null || true
fi
