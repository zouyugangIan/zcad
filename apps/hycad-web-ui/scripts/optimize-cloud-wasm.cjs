#!/usr/bin/env node
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync, spawnSync } = require("node:child_process");

const requiredVersion = "132.0.0";
const installedVersion = require("binaryen/package.json").version;
if (installedVersion !== requiredVersion) {
  throw new Error(`Binaryen ${requiredVersion} is required; received ${installedVersion}`);
}
const native = process.env.HYCAD_WASM_OPT;
if (native) {
  const version = execFileSync(native, ["--version"], { encoding: "utf8" }).trim();
  const release = /^wasm-opt version (\d+)\b/.exec(version)?.[1];
  if (`${release}.0.0` !== requiredVersion) {
    throw new Error(`Expected Binaryen ${requiredVersion}; received ${version}`);
  }
}
const [command, ...args] = native ? [native] : [process.execPath, require.resolve("binaryen/bin/wasm-opt")];
const signature = (bytes) => {
  const module = new WebAssembly.Module(bytes);
  return JSON.stringify({
    imports: WebAssembly.Module.imports(module),
    exports: WebAssembly.Module.exports(module),
  });
};

for (const crate of ["hycad-app-cloud", "hycad-dwg"]) {
  const source = path.resolve(__dirname, "../../..", crate, "pkg", `${crate.replaceAll("-", "_")}_bg.wasm`);
  const destination = source + ".optimized";
  try {
    console.log(`[wasm-opt] Optimizing ${crate} with Binaryen ${requiredVersion} -O3. This can take several minutes.`);
    const result = spawnSync(command, [
      ...args, source, "-O3",
      "--enable-bulk-memory", "--enable-multivalue", "--enable-mutable-globals",
      "--enable-nontrapping-float-to-int", "--enable-reference-types", "--enable-sign-ext",
      "-o", destination,
    ], { stdio: "inherit", env: { ...process.env, BINARYEN_CORES: native ? "2" : "1" } });
    if (result.error) throw result.error;
    if (result.status !== 0) throw new Error(`wasm-opt failed: ${result.status ?? result.signal}`);
    const before = fs.readFileSync(source);
    const after = fs.readFileSync(destination);
    if (signature(before) !== signature(after)) throw new Error("wasm-opt changed the JavaScript binding contract");
    fs.renameSync(destination, source);
    console.log(`[wasm-opt] ${crate} Binaryen ${requiredVersion} -O3: ${before.length} -> ${after.length} bytes`);
  } finally {
    fs.rmSync(destination, { force: true });
  }
}
