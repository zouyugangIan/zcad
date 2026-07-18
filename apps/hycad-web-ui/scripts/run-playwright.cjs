const { accessSync, constants, existsSync } = require("node:fs");
const { delimiter, extname, join, resolve } = require("node:path");
const { spawnSync } = require("node:child_process");

function executableCandidates() {
  const configured = process.env.PLAYWRIGHT_NODE_EXECUTABLE;
  const names = process.platform === "win32" ? ["node.exe", "node"] : ["node"];
  const fromPath = (process.env.PATH || "")
    .split(delimiter)
    .filter(Boolean)
    .flatMap((directory) => names.map((name) => join(directory, name)));

  return [configured, process.execPath, ...fromPath].filter(Boolean);
}

function isNativeNode(candidate) {
  try {
    accessSync(candidate, constants.X_OK);
  } catch {
    return false;
  }

  const probe = spawnSync(candidate, ["--version"], {
    encoding: "utf8",
    timeout: 5_000,
  });
  return probe.status === 0 && /^v\d+\.\d+\.\d+/.test(probe.stdout.trim());
}

const nodeExecutable = [
  ...new Set(executableCandidates().map((candidate) => resolve(candidate))),
].find(isNativeNode);

if (!nodeExecutable) {
  console.error(
    "Playwright requires a native Node.js runtime. Set PLAYWRIGHT_NODE_EXECUTABLE to its absolute path.",
  );
  process.exit(1);
}

const cli = resolve("node_modules/@playwright/test/cli.js");
if (!existsSync(cli) || extname(cli) !== ".js") {
  console.error(`Playwright CLI is unavailable at ${cli}`);
  process.exit(1);
}

const result = spawnSync(nodeExecutable, [cli, ...process.argv.slice(2)], {
  cwd: process.cwd(),
  env: process.env,
  stdio: "inherit",
});

if (result.error) {
  console.error(result.error.message);
  process.exit(1);
}

process.exit(result.status ?? 1);
