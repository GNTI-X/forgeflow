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

function resolveDesktopTarget() {
  const platform = os.platform();
  const arch = os.arch();
  if (platform === "linux" && arch === "x64") return "x86_64-unknown-linux-gnu";
  if (platform === "darwin" && arch === "arm64") return "aarch64-apple-darwin";
  if (platform === "darwin" && arch === "x64") return "x86_64-apple-darwin";
  if (platform === "win32" && arch === "x64") return "x86_64-pc-windows-msvc";
  throw new Error(
    `No prebuilt ForgeFlow Desktop asset for ${platform}/${arch}. Build from source: cd desktop && cargo build --release`,
  );
}

function downloadBuffer(url, redirects = 5) {
  return new Promise((resolve, reject) => {
    const req = https.get(
      url,
      { headers: { "User-Agent": "forgeflow-desktop-npx" } },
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
    req.setTimeout(300000, () => req.destroy(new Error(`Download timed out: ${url}`)));
  });
}

async function downloadVerified(asset, dest, cacheDir) {
  const base = `https://github.com/${REPO}/releases/download/${VERSION}`;
  const url = `${base}/${asset}`;
  console.error(`[forgeflow-desktop] Downloading ${asset} (${VERSION})...`);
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
  const target = resolveDesktopTarget();
  const asset = `forgeflow-desktop-${target}${isWin ? ".exe" : ""}`;
  const binName = isWin ? "forgeflow-desktop.exe" : "forgeflow-desktop";
  const cacheDir = path.join(os.homedir(), ".cache", "forgeflow", `desktop-${VERSION}`);
  const binPath = path.join(cacheDir, binName);

  if (!fs.existsSync(binPath)) {
    await downloadVerified(asset, binPath, cacheDir);
  }

  const result = spawnSync(binPath, process.argv.slice(2), { stdio: "inherit" });
  process.exit(result.status ?? 1);
}

main().catch((err) => {
  console.error(`[forgeflow-desktop] ${err.message}`);
  console.error(
    "Tip: install with `curl -fsSL https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.sh | sh -s -- --desktop`, " +
      "on Windows with `$env:FORGEFLOW_DESKTOP = \"1\"; irm https://raw.githubusercontent.com/GNTI-X/forgeflow/main/scripts/install.ps1 | iex`, " +
      "or build from source with `cd desktop && cargo build --release`.",
  );
  process.exit(1);
});
