# Release Process

ForgeFlow releases are created by [`.github/workflows/release.yml`](../.github/workflows/release.yml) when a `v*` tag is pushed.

## Maintainer checklist

1. **Ensure `main` is green** (CI: fmt, clippy, tests, version/packaging), then run the pre-release security gate:
   - Run `/security-audit` in full-audit mode; fix or explicitly accept every confirmed finding before tagging.
   - Keep the report, findings, and baseline under `.workflow/security/` (gitignored). Never attach audit artifacts to the release or paste them into public release notes.
2. **Bump the version** (updates `Cargo.toml`, `desktop/Cargo.toml`, `npm/package.json`, and both lockfiles):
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
   Also verify the ONNX build and the desktop crate:
   ```bash
   cargo test --workspace --locked --features forgeflow/onnx
   cargo test --manifest-path desktop/Cargo.toml
   ```
5. **Commit and push** the version bump + changelog through a PR with green required CI checks (never bypass branch protection).
6. **Tag and push**:
   ```bash
   git tag -a v0.2.0 -m "ForgeFlow v0.2.0"
   git push origin v0.2.0
   ```
7. **Watch the Release workflow**:
   ```bash
   gh run watch -R GNTI-X/forgeflow
   ```
8. **Verify release assets** (all built by the `build`, `build-onnx`, and `build-desktop` jobs before `publish`):
   - Default CLI: `forgeflow-x86_64-unknown-linux-gnu`, `forgeflow-aarch64-unknown-linux-gnu`, `forgeflow-aarch64-apple-darwin`, `forgeflow-x86_64-apple-darwin`, `forgeflow-x86_64-pc-windows-msvc.exe`
   - ONNX CLI: `forgeflow-onnx-x86_64-unknown-linux-gnu`, `forgeflow-onnx-aarch64-unknown-linux-gnu`, `forgeflow-onnx-aarch64-apple-darwin`, `forgeflow-onnx-x86_64-pc-windows-msvc.exe` (no Intel macOS build: `ort-sys` 2.0.0-rc.13 publishes no `x86_64-apple-darwin` runtime)
   - Windows ONNX runtime: `forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll` (installed as `DirectML.dll` beside `forgeflow.exe` by `install.ps1`, `npx`, and `forgeflow update`)
   - Desktop: `forgeflow-desktop-x86_64-unknown-linux-gnu`, `forgeflow-desktop-aarch64-apple-darwin`, `forgeflow-desktop-x86_64-apple-darwin`, `forgeflow-desktop-x86_64-pc-windows-msvc.exe`
   - `SHA256SUMS` covering every `forgeflow-*` asset
9. **Verify installation**:
   ```bash
   curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | FORGEFLOW_VERSION=0.2.0 sh
   forgeflow --version
   curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | FORGEFLOW_VERSION=0.2.0 sh -s -- --onnx
   forgeflow --version
   curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | FORGEFLOW_VERSION=0.2.0 sh -s -- --desktop
   npx -y @gnti-x/forgeflow@0.2.0 --version
   ```
10. **GitHub Package** (automatic):
    - The `github-package` job calls `.github/workflows/publish-github-package.yml` and publishes `@gnti-x/forgeflow` to GitHub Packages (`https://npm.pkg.github.com`) using the workflow's `packages: write` `GITHUB_TOKEN`.
    - Already-published versions are skipped safely.
    - To backfill or re-run a package for an existing tag:
      ```bash
      gh workflow run publish-github-package.yml -R GNTI-X/forgeflow -f tag=v0.1.0
      ```
11. **npmjs package** (automatic via trusted publishing):
    - The `npm` job publishes `@gnti-x/forgeflow` from `npm/` with `--access public --provenance` using npm trusted publishing (GitHub Actions OIDC via `id-token: write`); no `NPM_TOKEN` secret or stored token is needed.
    - npmjs.com must have a Trusted Publisher connection for `GNTI-X/forgeflow`, workflow `release.yml`, with **Allow npm publish** enabled.
    - The job skips safely if that version already exists on npm.
    - If trusted publishing fails, publish manually from a machine with 2FA:
      ```bash
      cd npm
      npm publish --access public
      ```
      Or stage with `npm stage publish`, then approve on npmjs.com or with `npm stage approve <stage-id>`.

## Version rules

- Project version source of truth: `[workspace.package].version` in `Cargo.toml`.
- Mirrors: `desktop/Cargo.toml` and `npm/package.json` must match exactly; `scripts/check-versions.sh` enforces this and the tag match.
- Pre-release tags contain a hyphen (e.g. `v0.2.0-rc.1`) and are published as GitHub pre-releases (`prerelease: true`). npm publishes them under the same version string; use `npm publish --tag next` manually if you want a dist-tag.
- Never re-tag or reuse a published version; cut a new patch/pre-release instead.

## Required secrets / permissions

- `GITHUB_TOKEN` (automatic): `contents: write` for the Release, `packages: write` for GitHub Packages, and `id-token: write` for npm trusted publishing and provenance.
- npm trusted publisher (configured on npmjs.com, not stored in the repository): links `@gnti-x/forgeflow` to the `GNTI-X/forgeflow` GitHub Actions workflow `release.yml`.

## Release targets

| Target | Runner | Release assets |
| --- | --- | --- |
| `x86_64-unknown-linux-gnu` | `ubuntu-latest` | `forgeflow-…`, `forgeflow-onnx-…`, `forgeflow-desktop-…` |
| `aarch64-unknown-linux-gnu` | `ubuntu-latest` (cross linker) | `forgeflow-…`, `forgeflow-onnx-…` |
| `aarch64-apple-darwin` | `macos-latest` | `forgeflow-…`, `forgeflow-onnx-…`, `forgeflow-desktop-…` |
| `x86_64-apple-darwin` | `macos-latest` (cross-compiled) | `forgeflow-…`, `forgeflow-desktop-…` |
| `x86_64-pc-windows-msvc` | `windows-latest` | `forgeflow-….exe`, `forgeflow-onnx-….exe`, `forgeflow-onnx-…-directml.dll`, `forgeflow-desktop-….exe` |

All binaries are built with Cargo's release profile. `build-onnx` builds the CLI with `--features onnx` (EmbeddingGemma 2 ONNX Runtime statically linked via `ort-sys`; no external `onnxruntime` library is required — CPU-only on Linux, CoreML on macOS arm64, DirectML on Windows x64). On Windows the DirectML build imports `DirectML.dll`, so the runtime archive's DLL is published as `forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll` and installed beside `forgeflow.exe` by `install.ps1`, `npx`, and `forgeflow update`. `build` builds the default hash + FTS5 CLI, and `build-desktop` builds the `anomalyco/rune` desktop app from `desktop/` (Linux runners install `libxkbcommon-dev`, `libwayland-dev`, and `libvulkan-dev`). `forgeflow update` selects `forgeflow-onnx-<target>` for ONNX builds and `forgeflow-<target>` otherwise, verifying the `SHA256SUMS` entry before atomically replacing the running executable (and updating the companion DLL on Windows).
