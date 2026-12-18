#!/usr/bin/env node
"use strict";

const { spawnSync } = require("child_process");
const fs = require("fs");
const https = require("https");
const os = require("os");
const path = require("path");

const pkg = require("../package.json");
const REPO = process.env.FORGEFLOW_REPO || "GNTI-X/forgeflow";
const VERSION = `v${pkg.version}`;

function resolveTarget() {
  const platform = os.platform();
  const arch = os.arch();
  if (platform === "linux" && arch === "x64") return "x86_64-unknown-linux-gnu";
  if (platform === "linux" && arch === "arm64") return "aarch64-unknown-linux-gnu";
  if (platform === "darwin" && arch === "arm64") return "aarch64-apple-darwin";
  if (platform === "darwin" && arch === "x64") return "x86_64-apple-darwin";
  if (platform === "win32" && arch === "x64") return "x86_64-pc-windows-msvc";
  throw new Error(`Unsupported platform/arch: ${platform}/${arch}`);
}

function download(url, dest) {
  return new Promise((resolve, reject) => {
    const req = https.get(url, { headers: { "User-Agent": "forgeflow-npx" } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        return download(res.headers.location, dest).then(resolve).catch(reject);
      }
      if (res.statusCode !== 200) {
        return reject(new Error(`Download failed (${res.statusCode}): ${url}`));
      }
      const file = fs.createWriteStream(dest);
      res.pipe(file);
      file.on("finish", () => file.close(resolve));
    });
    req.on("error", reject);
  });
}

async function main() {
  const isWin = os.platform() === "win32";
  const binName = isWin ? "forgeflow.exe" : "forgeflow";
  const cacheDir = path.join(os.homedir(), ".cache", "forgeflow", VERSION);
  const binPath = path.join(cacheDir, binName);

  if (!fs.existsSync(binPath)) {
    fs.mkdirSync(cacheDir, { recursive: true });
    const target = resolveTarget();
    const asset = isWin ? `forgeflow-${target}.exe` : `forgeflow-${target}`;
    const url = `https://github.com/${REPO}/releases/download/${VERSION}/${asset}`;
    console.error(`[forgeflow] Downloading native binary ${VERSION} (${target})...`);
    await download(url, binPath);
    if (!isWin) fs.chmodSync(binPath, 0o755);
  }

  const result = spawnSync(binPath, process.argv.slice(2), { stdio: "inherit" });
  process.exit(result.status ?? 1);
}

main().catch((err) => {
  console.error(`[forgeflow] ${err.message}`);
  console.error("Tip: You can also install directly from source with `cargo install --path crates/cli`.");
  process.exit(1);
});
