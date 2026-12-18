# @gnti-x/forgeflow (npx launcher)

Thin zero-dependency Node.js launcher that downloads the matching prebuilt native Rust binary for **ForgeFlow** from GitHub Releases and runs it seamlessly via:

```bash
npx @gnti-x/forgeflow init
npx @gnti-x/forgeflow connect
npx @gnti-x/forgeflow doctor
```

Supported platforms resolve the matching release asset:

- Linux x64 → `forgeflow-x86_64-unknown-linux-gnu`
- Linux arm64 → `forgeflow-aarch64-unknown-linux-gnu`
- macOS arm64 → `forgeflow-aarch64-apple-darwin`
- macOS x64 → `forgeflow-x86_64-apple-darwin`
- Windows x64 → `forgeflow-x86_64-pc-windows-msvc.exe`

Binaries are cached under `~/.cache/forgeflow/v<version>/`. Set `FORGEFLOW_REPO` to download from a fork. Source, docs, and security policy live at <https://github.com/GNTI-X/forgeflow>.
