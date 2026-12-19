#!/usr/bin/env node
"use strict";

const { spawnSync } = require("child_process");
const crypto = require("crypto");
const fs = require("fs");
const https = require("https");
const os = require("os");
const path = require("path");

const pkg = require("../package.json");
const REPO = process.env.FORGEFLOW_REPO || "GNTI-X/forgeflow";
const VERSION = `v${pkg.version}`;

function isTruthy(value) {
  return ["1", "true", "yes", "on"].includes(String(value || "").toLowerCase());
}

function onnxRequested() {
  if (isTruthy(process.env.FORGEFLOW_ONNX)) return true;
  return String(process.env.FORGEFLOW_VARIANT || "").toLowerCase() === "onnx";
}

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

function downloadBuffer(url, redirects = 5) {
  return new Promise((resolve, reject) => {
    const req = https.get(
      url,
      { headers: { "User-Agent": "forgeflow-npx" } },
      (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
          res.resume();
          if (redirects <= 0) {
            return reject(new Error(`Too many redirects while downloading ${url}`));
          }
          const next = new URL(res.headers.location, url).toString();
          return downloadBuffer(next, redirects - 1).then(resolve, reject);
        }
        if (res.statusCode !== 200) {
          res.resume();
          return reject(new Error(`Download failed (${res.statusCode}): ${url}`));
        }
        const chunks = [];
        res.on("data", (chunk) => chunks.push(chunk));
        res.on("end", () => resolve(Buffer.concat(chunks)));
        res.on("error", reject);
      },
    );
    req.on("error", reject);
    req.setTimeout(120000, () => req.destroy(new Error(`Download timed out: ${url}`)));
  });
}

async function downloadVerified(asset, dest, cacheDir) {
  const base = `https://github.com/${REPO}/releases/download/${VERSION}`;
  const url = `${base}/${asset}`;
  console.error(`[forgeflow] Downloading ${asset} (${VERSION})...`);
  const data = await downloadBuffer(url);
  let sums;
  try {
    sums = (await downloadBuffer(`${base}/SHA256SUMS`)).toString("utf8");
  } catch (err) {
    throw new Error(`Unable to fetch SHA256SUMS for ${VERSION}: ${err.message}`);
  }
  const line = sums.split(/\r?\n/).find((row) => {
    const parts = row.trim().split(/\s+/);
    return parts.length >= 2 && parts[1].replace(/^\*/, "") === asset;
  });
  if (!line) {
    throw new Error(`SHA256SUMS has no entry for ${asset}`);
  }
  const expected = line.trim().split(/\s+/)[0].toLowerCase();
  const actual = crypto.createHash("sha256").update(data).digest("hex");
  if (actual !== expected) {
    throw new Error(`Checksum mismatch for ${asset} (expected ${expected}, got ${actual})`);
  }
  fs.mkdirSync(cacheDir, { recursive: true });
  const tmp = `${dest}.${process.pid}.download`;
  fs.writeFileSync(tmp, data, { mode: 0o755 });
  if (os.platform() !== "win32") fs.chmodSync(tmp, 0o755);
  fs.renameSync(tmp, dest);
}

async function main() {
  const isWin = os.platform() === "win32";
  const onnx = onnxRequested();
  const target = resolveTarget();
  if (onnx && target === "x86_64-apple-darwin") {
    throw new Error(
      "No prebuilt ONNX-enabled ForgeFlow binary for Intel macOS (upstream ort-sys 2.0.0-rc.13 has no x86_64-apple-darwin ONNX Runtime). Unset FORGEFLOW_ONNX/FORGEFLOW_VARIANT for the default CLI, or build from source: cargo install --path crates/cli --features onnx",
    );
  }
  const ext = isWin ? ".exe" : "";
  const asset = onnx ? `forgeflow-onnx-${target}${ext}` : `forgeflow-${target}${ext}`;
  const localName = onnx ? `forgeflow-onnx${ext}` : `forgeflow${ext}`;
  const cacheDir = path.join(os.homedir(), ".cache", "forgeflow", VERSION);
  const binPath = path.join(cacheDir, localName);

  if (!fs.existsSync(binPath)) {
    await downloadVerified(asset, binPath, cacheDir);
  }

  if (isWin && onnx) {
    // The ONNX build imports DirectML.dll at load time; Windows finds it next to the exe.
    const dllAsset = "forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll";
    const dllPath = path.join(cacheDir, "DirectML.dll");
    if (!fs.existsSync(dllPath)) {
      await downloadVerified(dllAsset, dllPath, cacheDir);
    }
  }

  const result = spawnSync(binPath, process.argv.slice(2), { stdio: "inherit" });
  process.exit(result.status ?? 1);
}

main().catch((err) => {
  console.error(`[forgeflow] ${err.message}`);
  console.error(
    "Tip: install with scripts/install.sh (or scripts/install.ps1 on Windows), or build from source with `cargo install --path crates/cli --features onnx`.",
  );
  process.exit(1);
});
