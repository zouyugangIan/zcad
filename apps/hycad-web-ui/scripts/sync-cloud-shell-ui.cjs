#!/usr/bin/env node

const fs = require("node:fs");
const path = require("node:path");

const projectRoot = path.resolve(__dirname, "..");
const repoRoot = path.resolve(projectRoot, "..", "..");
const cloudShellRoot = path.join(repoRoot, "hycad-app-cloud");
const targetRoot = path.join(projectRoot, "public", "cloud-shell");

const fileEntries = [
  "index.html",
  "manifest.json",
  "sw.js",
  "parse_worker.js",
  "selection_worker.js",
  "hycad_app_cloud.js",
  "hycad_app_cloud_bg.wasm",
];

const dirEntries = ["web", "pkg"];

const requiredCloudShellMarkers = [
  "__HYCAD_COMPAT_WINDOW__",
  "[compat-shell]",
  'data-testid="compat-shell-banner"',
];

function ensureExists(inputPath, label) {
  if (!fs.existsSync(inputPath)) {
    throw new Error(`missing ${label}: ${inputPath}`);
  }
}

function copyFileRelative(relativePath) {
  const src = path.join(cloudShellRoot, relativePath);
  const dst = path.join(targetRoot, relativePath);
  ensureExists(src, `cloud shell file ${relativePath}`);
  fs.mkdirSync(path.dirname(dst), { recursive: true });
  fs.copyFileSync(src, dst);
}

function copyDirRelative(relativePath) {
  const src = path.join(cloudShellRoot, relativePath);
  const dst = path.join(targetRoot, relativePath);
  ensureExists(src, `cloud shell dir ${relativePath}`);
  fs.cpSync(src, dst, { recursive: true, force: true });
}

function validateCloudShellMarkers() {
  const cloudShellIndex = path.join(cloudShellRoot, "index.html");
  ensureExists(cloudShellIndex, "cloud shell index.html");
  const indexText = fs.readFileSync(cloudShellIndex, "utf8");
  const missing = requiredCloudShellMarkers.filter(
    (token) => !indexText.includes(token),
  );
  if (missing.length > 0) {
    throw new Error(
      `cloud shell markers missing in index.html: ${missing.join(", ")}`,
    );
  }
}

function main() {
  ensureExists(cloudShellRoot, "cloud shell root hycad-app-cloud");
  validateCloudShellMarkers();

  fs.rmSync(targetRoot, { recursive: true, force: true });
  fs.mkdirSync(targetRoot, { recursive: true });

  for (const file of fileEntries) {
    copyFileRelative(file);
  }

  for (const dir of dirEntries) {
    copyDirRelative(dir);
  }

  console.log(`[sync-cloud-shell] copied cloud shell ui to ${targetRoot}`);
}

try {
  main();
} catch (error) {
  console.error(
    "[sync-cloud-shell] failed:",
    error instanceof Error ? error.message : String(error),
  );
  process.exit(1);
}
