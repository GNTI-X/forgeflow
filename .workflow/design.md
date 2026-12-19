# ForgeFlow Design System

## Visual Direction
ForgeFlow uses a warm charcoal workspace with high-contrast cream paper surfaces for reading long markdown documents and task cards. Primary source of truth is [assets/board.html](file:///home/nifsec/ForgeFlow/forgeflow/assets/board.html) (web Notice Board) and `desktop/src/theme.rs` (native Rune desktop dashboard).

## Color Tokens (`assets/board.html`)
| Token | Value | Purpose |
| :--- | :--- | :--- |
| `--bg` | `#0b0a0c` | Page backdrop |
| `--rail` | `#0d0c0f` | Left navigation rail |
| `--surface` | `#151417` | Primary dark cards and sidebars |
| `--surface-2` | `#1c1a1f` | Controls, inputs, switcher |
| `--surface-3` | `#262229` | Active chips, ID badges |
| `--line` / `--line-strong` | `rgba(255,255,255,0.07)` / `0.14` | Subtle borders |
| `--ink` / `--ink-soft` | `#f4efe6` / `#c9c2b6` | Primary and secondary dark-surface text |
| `--muted` / `--faint` | `#aba498` / `#948c82` | Metadata and labels |
| `--cream` / `--ink-on-cream` | `#f4eee2` / `#211a12` | High-contrast reading paper surface and ink |
| `--orange` / `--orange-deep` / `--orange-light` | `#ff9a3d` / `#ff7d1f` / `#ffc88b` | Focal accent (paired with dark `#231305` ink for contrast) |
| `--mint` / `--lilac` / `--sky` / `--pink` | `#8fe3d1` / `#b9a8ff` / `#8bc4ff` / `#ffb2d2` | Status, phase, and file-kind accents |
| `--red` / `--green` / `--yellow` | `#ff827a` / `#9fe08f` / `#ffd27a` | Error, success, and warning semantics |

## Typography
- **Body**: `"Manrope"` (embedded WOFF2, OFL 1.1, weights `400–800`), `14px`, line-height `1.5`.
- **Display**: `"Space Grotesk"`, fallback `"Manrope"`.
- **Mono**: `ui-monospace, "SFMono-Regular", "JetBrains Mono", Menlo, Consolas, monospace`.

## Spacing, Radii, and Motion
- **Radii**: `--radius-xl: 28px`, `--radius-lg: 22px`, `--radius-md: 16px`, pills `999px`.
- **Easing**: `--ease: cubic-bezier(0.22, 0.8, 0.28, 1)`.
- **Shadow**: `--shadow-card: 0 10px 30px -18px rgba(0, 0, 0, 0.8)`.
- **Motion safety**: Scroll and transitions respect `prefers-reduced-motion: reduce`.

## Layout & Responsive Breakpoints
- **Notice Board (`data-tab="board"`)**: Full `.hero` banner, 4-card `.stats` grid, phase filter pills, and kanban board columns.
- **Context & Agent Inbox (`data-tab="context"`)**:
  - `.hero` is hidden (`display: none`).
  - `.stats` collapses into a compact single-row strip of small horizontal cards (`min-height: 0; padding: 10px 14px`) so reading space dominates the viewport.
  - 3-column grid: `224px minmax(0, 1fr) 330px` (`208px minmax(0, 1fr) 300px` at `<= 1320px`).
  - Both sidebars (`.file-rail` on left and `.context-side` on right) are `position: sticky; top: 86px; max-height: calc(100vh - 104px); overflow-y: auto` on desktop so only the middle document pane scrolls.
  - Breakpoints: `<= 1160px` drops right sidebar below main column (`position: static`); `<= 900px` stacks all columns with horizontal scrolling file rail.
- **Topbar**: Sticky `min-height: 72px` with translucent dark blur, breadcrumb, optional `#project-switcher` dropdown when multiple registered projects exist, search bar, live/snapshot pill, refresh, and New task button.
- **Navigation aid**: Switching files calls `scrollToTop(true)` immediately; a floating high-contrast `#back-to-top` button appears after scrolling `>= 260px`.

## CLI Output Conventions
- Concise status prefixes using `colored 2.1`: green `✓` for success, yellow `!` for warnings/action-required, neutral `•` for informational lines.
- Machine-readable output available via `--json` on key commands (`status`, `onboard`, `update`, `context list`, `comments list`).

## Accessibility & Verification Rules
- Never place light text on bright backgrounds; orange focal surfaces always use dark `#231305` / `#211205` foreground ink.
- Maintain visible `:focus-visible` outlines (`2px solid`), `aria-current="page"` on active rail buttons, `aria-label` on icon-only buttons, and `role="progressbar"` on the `AGENTS.md` line budget meter.
- Verify UI changes with `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and optionally `forgeflow-desktop --snap <out.png> --scene <default|context|inbox|history|drawer|filtered|empty>`.
