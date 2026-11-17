#!/usr/bin/env node
const fs = require("node:fs");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

const requiredVersion = "132.0.0";
const installedVersion = require("binaryen/package.json").version;
if (installedVersion !== requiredVersion) {
  throw new Error(`Binaryen ${requiredVersion} is required; received ${installedVersion}`);
}
const source = path.resolve(__dirname, "../../../hycad-app-cloud/pkg/hycad_app_cloud_bg.wasm");
const destination = source + ".optimized";
const before = fs.readFileSync(source);
const signature = (bytes) => {
  const module = new WebAssembly.Module(bytes);
  return JSON.stringify({
    imports: WebAssembly.Module.imports(module),
    exports: WebAssembly.Module.exports(module),
  });
};

try {
  const result = spawnSync("node", [
    require.resolve("binaryen/bin/wasm-opt"), source, "-O3",
    "--enable-bulk-memory", "--enable-multivalue", "--enable-mutable-globals",
    "--enable-nontrapping-float-to-int", "--enable-reference-types", "--enable-sign-ext",
    "-o", destination,
  ], { stdio: "inherit", env: { ...process.env, BINARYEN_CORES: "1" } });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`wasm-opt failed: ${result.status ?? result.signal}`);
  const after = fs.readFileSync(destination);
  if (signature(before) !== signature(after)) throw new Error("wasm-opt changed the JavaScript binding contract");
  fs.renameSync(destination, source);
  console.log(`[wasm-opt] Binaryen ${requiredVersion} -O3: ${before.length} -> ${after.length} bytes`);
} finally {
  fs.rmSync(destination, { force: true });
}
