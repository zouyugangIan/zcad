const { spawnSync } = require("node:child_process");
const path = require("node:path");

const REQUIRED_WASM_PACK_VERSION = "0.15.0";

function run(command, args, options = {}) {
  const result = spawnSync(command, args, {
    encoding: "utf8",
    ...options,
  });
  if (result.error) {
    console.error(`[wasm-build] failed to start ${command}: ${result.error.message}`);
    process.exit(1);
  }
  return result;
}

const versionResult = run("wasm-pack", ["--version"]);
const versionOutput = `${versionResult.stdout || ""}${versionResult.stderr || ""}`;
const versionMatch = versionOutput.match(/wasm-pack\s+([0-9]+\.[0-9]+\.[0-9]+)/);
if (
  versionResult.status !== 0 ||
  !versionMatch ||
  versionMatch[1] !== REQUIRED_WASM_PACK_VERSION
) {
  console.error(
    `[wasm-build] wasm-pack ${REQUIRED_WASM_PACK_VERSION} is required; received: ${versionOutput.trim() || "unavailable"}`,
  );
  process.exit(1);
}

for (const crate of ["hycad-app-cloud", "hycad-dwg"]) {
  const crateRoot = path.resolve(__dirname, "../../..", crate);
  const features = crate === "hycad-app-cloud" ? ["--features", "hycad-core/defer-web-fonts"] : [];
  const result = run(
    "wasm-pack",
    ["build", crateRoot, "--target", "web", "--out-dir", "pkg", "--release", "--locked", ...features],
    { stdio: "inherit", encoding: undefined },
  );
  if (result.status !== 0) process.exit(result.status ?? 1);
}
