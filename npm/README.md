# @gnti-x/forgeflow (npx launcher)

Thin zero-dependency Node.js launcher that downloads the matching prebuilt native Rust binary for **ForgeFlow** from GitHub Releases, verifies its `SHA256SUMS` entry, and runs it seamlessly.

## Usage

```bash
npx @gnti-x/forgeflow init
npx @gnti-x/forgeflow connect
npx @gnti-x/forgeflow doctor

# ONNX-enabled CLI (EmbeddingGemma 2 statically linked in)
FORGEFLOW_ONNX=1 npx @gnti-x/forgeflow init

# Desktop Mission Control
npx --package @gnti-x/forgeflow forgeflow-desktop
```

Installing globally (`npm install -g @gnti-x/forgeflow`) exposes both `forgeflow` and `forgeflow-desktop`.

## Prebuilt assets

| Platform | Default CLI | ONNX CLI | Desktop |
| --- | --- | --- | --- |
| Linux x64 | `forgeflow-x86_64-unknown-linux-gnu` | `forgeflow-onnx-x86_64-unknown-linux-gnu` | `forgeflow-desktop-x86_64-unknown-linux-gnu` |
| Linux arm64 | `forgeflow-aarch64-unknown-linux-gnu` | `forgeflow-onnx-aarch64-unknown-linux-gnu` | — (build from source) |
| macOS arm64 | `forgeflow-aarch64-apple-darwin` | `forgeflow-onnx-aarch64-apple-darwin` | `forgeflow-desktop-aarch64-apple-darwin` |
| macOS x64 | `forgeflow-x86_64-apple-darwin` | — (no upstream ONNX build) | `forgeflow-desktop-x86_64-apple-darwin` |
| Windows x64 | `forgeflow-x86_64-pc-windows-msvc.exe` | `forgeflow-onnx-x86_64-pc-windows-msvc.exe` (+ `DirectML.dll` from `forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll`) | `forgeflow-desktop-x86_64-pc-windows-msvc.exe` |

Binaries are cached under `~/.cache/forgeflow/v<version>/` (CLI) and `~/.cache/forgeflow/desktop-v<version>/` (desktop). Set `FORGEFLOW_ONNX=1` (or `FORGEFLOW_VARIANT=onnx`) to select the ONNX CLI asset, and `FORGEFLOW_REPO` to download from a fork. On Windows the ONNX launcher also caches the verified `DirectML.dll` beside the binary. If `SHA256SUMS` is missing or the hash does not match, the launcher refuses to run the binary.

### Install from GitHub Packages

Every release publishes `@gnti-x/forgeflow` to GitHub Packages (`https://npm.pkg.github.com`). GitHub's npm registry requires authentication, so add an `.npmrc` with a token that has `read:packages` (in GitHub Actions, `GITHUB_TOKEN` works):

```ini
@gnti-x:registry=https://npm.pkg.github.com
//npm.pkg.github.com/:_authToken=${GITHUB_TOKEN}
```

Then install or run:

```bash
npm install -g @gnti-x/forgeflow
npx @gnti-x/forgeflow init
```

The package is also published to the public npm registry via npm trusted publishing from the release workflow, so it needs no auth:

```bash
npx @gnti-x/forgeflow init
```

Source, docs, and security policy live at <https://github.com/GNTI-X/forgeflow>. Upstream feedback: use `/feedback` or `forgeflow feedback`; report security vulnerabilities privately at <https://github.com/GNTI-X/forgeflow/security/advisories/new>.

## License

Apache License 2.0 — see `LICENSE` and `NOTICE`. Forks and derivative works must give visible credit to ForgeFlow (GNTI-X/forgeflow) and retain `NOTICE`.
