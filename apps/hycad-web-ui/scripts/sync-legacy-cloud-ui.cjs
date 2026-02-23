#!/usr/bin/env node

const fs = require("node:fs");
const path = require("node:path");

const projectRoot = path.resolve(__dirname, "..");
const repoRoot = path.resolve(projectRoot, "..", "..");
const legacyRoot = path.join(repoRoot, "hycad-app-cloud");
const targetRoot = path.join(projectRoot, "public", "legacy");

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

const requiredLegacyIndexMarkers = [
  "__HYCAD_LEGACY_COMPAT_WINDOW__",
  "[legacy-compat]",
  'data-testid="legacy-compat-banner"',
];

function ensureExists(inputPath, label) {
  if (!fs.existsSync(inputPath)) {
    throw new Error(`missing ${label}: ${inputPath}`);
  }
}

function copyFileRelative(relativePath) {
  const src = path.join(legacyRoot, relativePath);
  const dst = path.join(targetRoot, relativePath);
  ensureExists(src, `legacy file ${relativePath}`);
  fs.mkdirSync(path.dirname(dst), { recursive: true });
  fs.copyFileSync(src, dst);
}

function copyDirRelative(relativePath) {
  const src = path.join(legacyRoot, relativePath);
  const dst = path.join(targetRoot, relativePath);
  ensureExists(src, `legacy dir ${relativePath}`);
  fs.cpSync(src, dst, { recursive: true, force: true });
}

function validateLegacyCompatibilityMarkers() {
  const legacyIndex = path.join(legacyRoot, "index.html");
  ensureExists(legacyIndex, "legacy index.html");
  const indexText = fs.readFileSync(legacyIndex, "utf8");
  const missing = requiredLegacyIndexMarkers.filter(
    (token) => !indexText.includes(token),
  );
  if (missing.length > 0) {
    throw new Error(
      `legacy compatibility markers missing in index.html: ${missing.join(", ")}`,
    );
  }
}

function main() {
  ensureExists(legacyRoot, "legacy root hycad-app-cloud");
  validateLegacyCompatibilityMarkers();

  fs.rmSync(targetRoot, { recursive: true, force: true });
  fs.mkdirSync(targetRoot, { recursive: true });

  for (const file of fileEntries) {
    copyFileRelative(file);
  }

  for (const dir of dirEntries) {
    copyDirRelative(dir);
  }

  console.log(`[sync-legacy] copied legacy cloud ui to ${targetRoot}`);
}

try {
  main();
} catch (error) {
  console.error(
    "[sync-legacy] failed:",
    error instanceof Error ? error.message : String(error),
  );
  process.exit(1);
}
