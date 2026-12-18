# Release Process

ForgeFlow releases are created by [`.github/workflows/release.yml`](../.github/workflows/release.yml) when a `v*` tag is pushed.

## Maintainer checklist

1. **Ensure `main` is green** (CI: fmt, clippy, tests, version/packaging), then run the pre-release security gate:
   - Run `/security-audit` in full-audit mode; fix or explicitly accept every confirmed finding before tagging.
   - Keep the report, findings, and baseline under `.workflow/security/` (gitignored). Never attach audit artifacts to the release or paste them into public release notes.
2. **Bump the version** (updates `Cargo.toml`, `npm/package.json`, and `Cargo.lock`):
   ```bash
   sh scripts/bump-version.sh 0.2.0
   ```
3. **Update `CHANGELOG.md`**: move `[Unreleased]` entries under `[0.2.0] - YYYY-MM-DD`.
4. **Verify locally**:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace --locked
   sh scripts/check-versions.sh 0.2.0
   (cd npm && npm pack --dry-run)
   ```
5. **Commit and push** the version bump + changelog to `main`.
6. **Tag and push**:
   ```bash
   git tag -a v0.2.0 -m "ForgeFlow v0.2.0"
   git push origin v0.2.0
   ```
7. **Watch the Release workflow**:
   ```bash
   gh run watch -R GNTI-X/forgeflow
   ```
8. **Verify release assets**:
   - `forgeflow-x86_64-unknown-linux-gnu`
   - `forgeflow-aarch64-unknown-linux-gnu`
   - `forgeflow-aarch64-apple-darwin`
   - `forgeflow-x86_64-apple-darwin`
   - `forgeflow-x86_64-pc-windows-msvc.exe`
   - `SHA256SUMS`
9. **Verify installation**:
   ```bash
   curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | FORGEFLOW_VERSION=0.2.0 sh
   forgeflow --version
   ```
10. **GitHub Package** (automatic):
    - The `github-package` job calls `.github/workflows/publish-github-package.yml` and publishes `@gnti-x/forgeflow` to GitHub Packages (`https://npm.pkg.github.com`) using the workflow's `packages: write` `GITHUB_TOKEN`.
    - Already-published versions are skipped safely.
    - To backfill or re-run a package for an existing tag:
      ```bash
      gh workflow run publish-github-package.yml -R GNTI-X/forgeflow -f tag=v0.1.0
      ```
11. **npmjs package** (automatic when `NPM_TOKEN` is configured):
    - The `npm` job publishes `@gnti-x/forgeflow` from `npm/` with `--access public --provenance`.
    - If `NPM_TOKEN` is not configured, the job exits with a notice and you can publish manually:
      ```bash
      cd npm
      npm publish --access public
      ```
    - The job skips safely if that version already exists on npm.
    - Alternatively, after the first manual publish, configure npm trusted publishing for `GNTI-X/forgeflow` and `.github/workflows/release.yml`; OIDC (`id-token: write`) is already granted to the job.

## Version rules

- Project version source of truth: `[workspace.package].version` in `Cargo.toml`.
- npm mirror: `npm/package.json` must match exactly; `scripts/check-versions.sh` enforces this and the tag match.
- Pre-release tags contain a hyphen (e.g. `v0.2.0-rc.1`) and are published as GitHub pre-releases (`prerelease: true`). npm publishes them under the same version string; use `npm publish --tag next` manually if you want a dist-tag.
- Never re-tag or reuse a published version; cut a new patch/pre-release instead.

## Required secrets / permissions

- `GITHUB_TOKEN` (automatic): `contents: write` for the Release, `packages: write` for GitHub Packages, and `id-token: write` for npm provenance.
- `NPM_TOKEN` (optional repository secret): npm automation/granular token with publish rights for `@gnti-x/forgeflow`. Without it, GitHub Releases and the GitHub Package still publish and npmjs publishing is skipped.

## Release targets

| Target | Runner | Asset |
| --- | --- | --- |
| `x86_64-unknown-linux-gnu` | `ubuntu-latest` | `forgeflow-x86_64-unknown-linux-gnu` |
| `aarch64-unknown-linux-gnu` | `ubuntu-latest` (cross linker) | `forgeflow-aarch64-unknown-linux-gnu` |
| `aarch64-apple-darwin` | `macos-latest` | `forgeflow-aarch64-apple-darwin` |
| `x86_64-apple-darwin` | `macos-latest` (cross-compiled) | `forgeflow-x86_64-apple-darwin` |
| `x86_64-pc-windows-msvc` | `windows-latest` | `forgeflow-x86_64-pc-windows-msvc.exe` |

All binaries are built with Cargo's release profile and are currently built without the optional `onnx` feature (default hash + FTS5 hybrid indexer). Users who want EmbeddingGemma 2 ONNX embeddings can build from source with `cargo install --path crates/cli --features onnx`.
