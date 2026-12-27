#!/usr/bin/env node
const fs = require("node:fs");
const path = require("node:path");
const crypto = require("node:crypto");
const { gunzipSync } = require("node:zlib");
const { execFileSync } = require("node:child_process");

const frontend = path.resolve(__dirname, "..");
const root = path.resolve(frontend, "../..");
const output = path.join(frontend, "out");
const manifestName = ".cloudflare-build.json";
const manifestPath = path.join(output, manifestName);
const limit = 25 * 1024 * 1024;
const engineDownloadLimit = 8 * 1024 * 1024;
const profile = "llvm; opt-level=3; fat-lto; codegen-units=1; panic=abort; stripped; binaryen=132.0.0 -O3";
const sha256 = (value) => crypto.createHash("sha256").update(value).digest("hex");

function git(...args) {
  return execFileSync("git", args, { cwd: root, encoding: "utf8" });
}

function sourceHash() {
  // Include untracked source additions as well as modified tracked files.
  const names = git("ls-files", "--cached", "--others", "--exclude-standard", "-z", "--",
    "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "third-party",
    "hycad-core", "hycad-core-types", "hycad-parser", "hycad-runtime",
    "hycad-app-cloud", "hycad-dwg", "hycad-plugin-api", "apps/hycad-web-ui", "wrangler.jsonc",
    "scripts/build-workers-ci.sh", "scripts/package-cloudflare.sh", "scripts/deploy-cloudflare.sh", "scripts/wrangler.sh")
    .split("\0").filter(Boolean);
  const hash = crypto.createHash("sha256");
  for (const name of [...new Set(names)].sort()) {
    hash.update(name + "\0");
    const absolute = path.join(root, name);
    hash.update(fs.existsSync(absolute) ? sha256(fs.readFileSync(absolute)) : "deleted");
    hash.update("\0");
  }
  return hash.digest("hex");
}

function outputFiles(directory = output, prefix = "") {
  const files = {};
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    const relative = prefix + entry.name;
    const absolute = path.join(directory, entry.name);
    if (relative === manifestName) continue;
    if (entry.isDirectory()) {
      Object.assign(files, outputFiles(absolute, relative + "/"));
    } else if (entry.isFile()) {
      const data = fs.readFileSync(absolute);
      if (data.length > limit) throw new Error(`${relative} exceeds Cloudflare's 25 MiB limit (${data.length} bytes)`);
      if (/\.map$|\.test\.[cm]?js$/.test(relative)) throw new Error(`development asset in release: ${relative}`);
      files[relative] = { bytes: data.length, sha256: sha256(data) };
    } else {
      throw new Error(`unsupported output entry: ${relative}`);
    }
  }
  return Object.fromEntries(Object.entries(files).sort(([a], [b]) => a.localeCompare(b)));
}

function verifyCadFonts(files) {
  const manifest = JSON.parse(fs.readFileSync(path.join(output, "engine/pkg/cad_fonts.json"), "utf8"));
  const profile = JSON.parse(fs.readFileSync(path.join(root, "hycad-core/assets/fonts/CAD_Compat_2026.json"), "utf8"));
  const expected = profile.bundle.filter((font) => font.web_deferred);
  if (manifest.version !== 1 || !Array.isArray(manifest.fonts) || manifest.fonts.length !== expected.length) {
    throw new Error("invalid deferred CAD font manifest");
  }
  for (const [index, expectedFont] of expected.entries()) {
    const font = manifest.fonts[index];
    const url = `fonts/${expectedFont.sha256}/${expectedFont.file}`;
    const releaseAsset = files[`engine/pkg/${url}`];
    const license = files[`engine/pkg/font-licenses/${profile.licenses[expectedFont.license]}`];
    if (font.family !== expectedFont.family || font.url !== url || font.sha256 !== expectedFont.sha256 ||
        releaseAsset?.sha256 !== font.sha256 || releaseAsset.bytes !== font.bytes || !license) {
      throw new Error(`invalid deferred CAD font: ${expectedFont.file}`);
    }
  }
}

function main() {
  const revision = git("rev-parse", "HEAD").trim();
  const versionPath = path.join(output, "version.json");
  const write = process.argv.includes("--write");
  if (write) {
    // Publish only the revision and build time. The full manifest stays private.
    const version = { revision, built_at: new Date().toISOString() };
    fs.writeFileSync(versionPath, JSON.stringify(version, null, 2) + "\n");
  }
  const version = JSON.parse(fs.readFileSync(versionPath, "utf8"));
  const files = outputFiles();
  if (Object.keys(files).length > 20000) throw new Error("release exceeds the free-plan asset count limit");
  for (const name of ["index.html", "workspace/index.html", "workspace/web/modules/engine_loader.js", "engine/pkg/hycad_app_cloud.js", "engine/pkg/hycad_app_cloud_bg.wasm", "engine/pkg/hycad_app_cloud_bg.wasm.manifest.json", "engine/dwg/hycad_dwg.js", "engine/dwg/hycad_dwg_bg.wasm", "engine/dwg/LICENSE", "engine/dwg/NOTICE", "_headers", "_redirects", ".assetsignore"]) {
    if (!files[name]) throw new Error(`missing release asset: ${name}`);
  }
  const wasm = fs.readFileSync(path.join(output, "engine/pkg/hycad_app_cloud_bg.wasm"));
  if (!wasm.subarray(0, 8).equals(Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]))) {
    throw new Error("invalid WASM engine");
  }
  const decoder = fs.readFileSync(path.join(output, "engine/dwg/hycad_dwg_bg.wasm"));
  if (!WebAssembly.validate(decoder)) throw new Error("invalid WASM DWG decoder");
  verifyCadFonts(files);
  const download = JSON.parse(fs.readFileSync(path.join(output, "engine/pkg/hycad_app_cloud_bg.wasm.manifest.json"), "utf8"));
  if (download.version !== 1 || download.compression !== "gzip" || download.bytes !== wasm.length || download.sha256 !== sha256(wasm) || !download.chunks?.length) {
    throw new Error("invalid engine download manifest");
  }
  let offset = 0;
  let transferBytes = 0;
  for (const chunk of download.chunks) {
    if (!new RegExp(`^chunks/${download.sha256}/\\d{4}\\.wasm\\.gz$`).test(chunk.url)) throw new Error("unsafe engine chunk URL");
    const recoveryUrl = `chunks/${download.sha256}/recovery/${path.basename(chunk.url)}`;
    if (chunk.recovery_url !== recoveryUrl) throw new Error("invalid engine recovery chunk URL");
    const compressed = fs.readFileSync(path.join(output, "engine/pkg", chunk.url));
    const recovery = fs.readFileSync(path.join(output, "engine/pkg", recoveryUrl));
    const raw = gunzipSync(compressed);
    if (!recovery.equals(compressed) || compressed.length !== chunk.encoded_bytes || raw.length !== chunk.bytes || sha256(raw) !== chunk.sha256 || !raw.equals(wasm.subarray(offset, offset + raw.length))) {
      throw new Error(`invalid engine chunk: ${chunk.url}`);
    }
    offset += raw.length;
    transferBytes += compressed.length;
  }
  if (offset !== wasm.length) throw new Error("incomplete engine chunks");
  if (transferBytes > engineDownloadLimit) throw new Error(`startup engine exceeds the 8 MiB download budget (${transferBytes} bytes)`);
  if (write) {
    const manifest = {
      version: 1,
      built_at: version.built_at,
      revision,
      source_sha256: sourceHash(),
      profile,
      toolchain: {
        rustc: execFileSync("rustc", ["--version"], { cwd: root, encoding: "utf8" }).trim(),
        bun: execFileSync("bun", ["--version"], { encoding: "utf8" }).trim(),
        wasm_pack: execFileSync("wasm-pack", ["--version"], { encoding: "utf8" }).trim(),
      },
      files,
    };
    fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + "\n");
  }
  const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  if (manifest.version !== 1 || manifest.profile !== profile) throw new Error("unsupported release manifest");
  if (manifest.revision !== revision || manifest.source_sha256 !== sourceHash()) {
    throw new Error("source changed since packaging; run scripts/package-cloudflare.sh again");
  }
  if (version.revision !== revision || version.built_at !== manifest.built_at) {
    throw new Error("public version does not match the release manifest");
  }
  if (JSON.stringify(manifest.files) !== JSON.stringify(files)) {
    throw new Error("release assets changed since packaging; rebuild before deploying");
  }
  const total = Object.values(files).reduce((sum, file) => sum + file.bytes, 0);
  console.log(`[cloudflare] verified ${Object.keys(files).length} assets, ${(total / 1048576).toFixed(2)} MiB total; engine ${(wasm.length / 1048576).toFixed(2)} MiB (${(transferBytes / 1048576).toFixed(2)} MiB download), DWG decoder ${(decoder.length / 1048576).toFixed(2)} MiB`);
}

try { main(); } catch (error) {
  console.error(`[cloudflare] ${error.message}`);
  process.exitCode = 1;
}
