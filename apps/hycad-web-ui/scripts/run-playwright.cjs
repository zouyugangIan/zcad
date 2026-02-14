#!/usr/bin/env node

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

function resolveNodeCandidates() {
  if (!process.versions.bun) {
    return [process.execPath];
  }

  const configured = process.env.HYCAD_NODE_BIN;
  const candidates = [
    configured,
    "/usr/bin/node",
    "/usr/bin/nodejs",
    "nodejs",
    "node"
  ].filter(Boolean);

  return [...new Set(candidates)];
}

function spawnPlaywright(nodeBin, cliPath, cliArgs, cwd) {
  if (path.isAbsolute(nodeBin) && !fs.existsSync(nodeBin)) {
    return { error: new Error(`node binary not found: ${nodeBin}`) };
  }

  const childEnv = {
    ...process.env,
    HYCAD_NODE_BIN: nodeBin
  };
  delete childEnv.NO_COLOR;

  return spawnSync(nodeBin, [cliPath, ...cliArgs], {
    cwd,
    stdio: "inherit",
    env: childEnv
  });
}

const projectRoot = path.resolve(__dirname, "..");
const cliPath = path.join(projectRoot, "node_modules", "playwright", "cli.js");
if (!fs.existsSync(cliPath)) {
  console.error(`[run-playwright] missing playwright cli: ${cliPath}`);
  process.exit(1);
}

const cliArgs = process.argv.slice(2);
if (cliArgs.length === 0) {
  cliArgs.push("test");
}

let lastError = null;
for (const nodeBin of resolveNodeCandidates()) {
  const result = spawnPlaywright(nodeBin, cliPath, cliArgs, projectRoot);

  if (result.error) {
    lastError = result.error;
    continue;
  }

  process.exit(result.status ?? 1);
}

console.error("[run-playwright] unable to launch playwright with available node binaries");
if (lastError) {
  console.error(lastError.message);
}
process.exit(1);
