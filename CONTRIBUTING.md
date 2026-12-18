# Contributing to ForgeFlow

Thanks for helping improve ForgeFlow! This guide covers local setup, quality gates, and how releases work.

By participating, you agree to follow our [Code of Conduct](CODE_OF_CONDUCT.md). For security issues, **do not open a public issue** — follow [SECURITY.md](SECURITY.md).

ForgeFlow is licensed under the [Apache License, Version 2.0](LICENSE). By submitting a contribution (code, docs, skills, or other material), you agree to license it under Apache-2.0 and confirm you have the right to do so. Third-party material must keep its original license and be recorded in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Maintainers may ask for a sign-off or CLA for larger contributions.

## Ways to contribute

- Report bugs or request features with the [issue templates](https://github.com/GNTI-X/forgeflow/issues/new/choose).
- Improve docs, skills (`assets/skills/*/SKILL.md`), templates, or installers.
- Add or fix agent integrations in `crates/core/src/agents.rs` and `crates/core/src/mcp_config.rs`.
- Submit focused pull requests with tests where practical.

## Development setup

Requirements:

- Rust **1.88+** (stable; `rust-toolchain.toml` pins the channel and components)
- Node.js 18+ (only if touching `npm/` or verifying packaging)
- Git

```bash
git clone https://github.com/GNTI-X/forgeflow.git
cd forgeflow

cargo build --package forgeflow
cargo test --workspace
```

Run the local binary directly:

```bash
./target/debug/forgeflow --help
./target/debug/forgeflow init          # run inside a scratch project or temp dir
./target/debug/forgeflow connect       # wire/re-wire MCP agent configs
./target/debug/forgeflow doctor
```

Optional EmbeddingGemma 2 ONNX build (heavier compile; downloads the model at runtime only):

```bash
cargo check -p forgeflow --features onnx
cargo build --release -p forgeflow --features onnx
```

## Before opening a pull request

Run the same gates as CI:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
sh scripts/check-versions.sh
(cd npm && npm pack --dry-run)
```

For security-sensitive changes, run `/security-audit` (diff-review mode) before opening the PR. Keep all reports and baselines under `.workflow/security/`; they are gitignored and must never be committed.

If you changed installer scripts, also check their syntax:

```bash
sh -n scripts/install.sh
sh -n scripts/check-versions.sh
sh -n scripts/bump-version.sh
```

### Guidelines

- Keep each PR focused on one change; include a short summary, testing evidence, and linked issues.
- Add or update tests for behavior changes (e.g. `crates/core/src/mcp_config.rs` tests cover config merging and idempotency).
- Preserve ForgeFlow's design invariants:
  - Never overwrite user-authored content outside managed ForgeFlow blocks/markers.
  - Never clobber config files that cannot be parsed; warn and leave them untouched.
  - Keep `AGENTS.md` ≤170 lines and `.workflow/ACTIVE.md` ≤120 lines.
  - Keep `desktop/` decoupled from the core CLI.
- Update `README.md` and `CHANGELOG.md` (`[Unreleased]` section) for user-visible changes.
- Do not commit secrets, API keys, or build artifacts.
- Never commit `.workflow/security/` or `.workflow/reviews/`; security findings, baselines, SARIF/JSON artifacts, and sensitive review notes stay local.
- The bundled `security-audit` skill is vendored from Cloudflare under MIT. Keep `assets/skills/security-audit/LICENSE` and `THIRD_PARTY_NOTICES.md` in sync if you update it.
- Forks and derivative works must give visible credit to ForgeFlow and retain [`NOTICE`](NOTICE); see [License, attribution & monetization](README.md#license-attribution--monetization).
- Use clear commit messages; Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`) are appreciated.

## Adding or changing an agent integration

1. Add detection markers and skill directories in `crates/core/src/agents.rs`.
2. Add MCP config wiring in `crates/core/src/mcp_config.rs` (project scope first; user scope when safe and documented).
3. Add tests for merge, preservation of user keys, and idempotency.
4. Update the agent table and MCP examples in `README.md`.
5. Update the managed block in `assets/templates/AGENTS.managed-block.md` if agents need new commands or bootstrap rules.

## Versioning & releases

ForgeFlow uses [Semantic Versioning](https://semver.org/):

- `MAJOR` for breaking CLI/config/state compatibility changes
- `MINOR` for backwards-compatible features
- `PATCH` for backwards-compatible fixes
- Pre-releases use `-alpha.N`, `-beta.N`, or `-rc.N` (published as GitHub pre-releases)

The version lives in **two places** that must stay aligned:

- `Cargo.toml` → `[workspace.package].version`
- `npm/package.json` → `version`

Use the helper script (updates both + refreshes `Cargo.lock`):

```bash
sh scripts/bump-version.sh 0.2.0
```

Then update `CHANGELOG.md`, run the checks above, and merge to `main`.

### Cutting a release

Releases are fully automated by [`.github/workflows/release.yml`](.github/workflows/release.yml). Pushing a tag that matches the project version triggers it:

```bash
git tag -a v0.2.0 -m "ForgeFlow v0.2.0"
git push origin v0.2.0
```

The workflow:

1. **Verify** — fails if the tag doesn't match `Cargo.toml` / `npm/package.json`, then runs fmt, clippy, tests, and an npm pack dry-run.
2. **Build** — builds release binaries for:
   - Linux x86_64 (`x86_64-unknown-linux-gnu`)
   - Linux ARM64 (`aarch64-unknown-linux-gnu`)
   - macOS ARM64 (`aarch64-apple-darwin`)
   - macOS x86_64 (`x86_64-apple-darwin`)
   - Windows x86_64 (`x86_64-pc-windows-msvc.exe`)
3. **Publish** — creates the GitHub Release with auto-generated notes, the binaries, and `SHA256SUMS`.
4. **Packages** — publishes `@gnti-x/forgeflow` to GitHub Packages automatically (via `.github/workflows/publish-github-package.yml`), and also to npmjs if the repository secret `NPM_TOKEN` is configured (otherwise npmjs skips with a notice). Already-published versions are skipped safely.

See [docs/RELEASING.md](docs/RELEASING.md) for the maintainer checklist and required secrets.
