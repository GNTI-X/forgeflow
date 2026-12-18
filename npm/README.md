# @gnti-x/forgeflow (npx launcher)

Thin zero-dependency Node.js launcher that downloads the matching prebuilt native Rust binary for **ForgeFlow** from GitHub Releases and runs it seamlessly.

## Usage

```bash
npx @gnti-x/forgeflow init
npx @gnti-x/forgeflow connect
npx @gnti-x/forgeflow doctor
```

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

When the repository secret `NPM_TOKEN` is configured, the same package is also published to the public npm registry and needs no auth:

```bash
npx @gnti-x/forgeflow init
```

### Supported platforms

- Linux x64 → `forgeflow-x86_64-unknown-linux-gnu`
- Linux arm64 → `forgeflow-aarch64-unknown-linux-gnu`
- macOS arm64 → `forgeflow-aarch64-apple-darwin`
- macOS x64 → `forgeflow-x86_64-apple-darwin`
- Windows x64 → `forgeflow-x86_64-pc-windows-msvc.exe`

Binaries are cached under `~/.cache/forgeflow/v<version>/`. Set `FORGEFLOW_REPO` to download from a fork. Source, docs, and security policy live at <https://github.com/GNTI-X/forgeflow>.

## License

Apache License 2.0 — see `LICENSE` and `NOTICE`. Forks and derivative works must give visible credit to ForgeFlow (GNTI-X/forgeflow) and retain `NOTICE`.
