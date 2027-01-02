// Run with native Node after prepare:workspace. Example:
// node scripts/benchmark-workspace-scene.cjs 100000 30 /path/to/previous/public
// A local DXF path can replace the size for navigation on a real drawing.
// Output is JSONL. Durations cover the browser RAF interval, not GPU timestamps.
const assert = require("node:assert/strict");
const { createRequire } = require("node:module");
const { createHash } = require("node:crypto");
const { existsSync, readFileSync } = require("node:fs");
const path = require("node:path");
const web = path.resolve(__dirname, "../apps/hycad-web-ui");
const fromWeb = createRequire(path.join(web, "package.json"));
const { chromium } = fromWeb("playwright");
const input = process.argv[2] || "100000";
const count = /^\d+$/.test(input) ? Number(input) : 0;
const frames = Number(process.argv[3] || 30);
assert(Number.isSafeInteger(frames) && frames > 0);
const roots = { current: path.join(web, "public") };
if (process.argv[4]) roots.previous = path.resolve(process.argv[4]);
const backend = process.env.BACKEND || "gl";
const mode = process.env.CULLING || "chunks";
const source = () => {
  if (!count) return readFileSync(input);
  assert(count >= 4096 && count <= 1000000);
  const chunks = [Buffer.from("0\nSECTION\n2\nENTITIES\n")];
  for (let start = 0; start < count; start += 8192) {
    let chunk = "";
    for (let y = start; y < Math.min(count, start + 8192); y++) {
      chunk += `0\nLINE\n8\n0\n10\n0\n20\n${y}\n11\n100\n21\n${y}\n`;
    }
    chunks.push(Buffer.from(chunk));
  }
  chunks.push(Buffer.from("0\nENDSEC\n0\nEOF\n"));
  return Buffer.concat(chunks);
};
const bytes = source();

async function sample(browser, publicDir) {
  const { createServer } = await import(fromWeb.resolve("vite"));
  const server = await createServer({ configFile: false, root: web, publicDir, logLevel: "error",
    server: { host: "127.0.0.1", port: 0, hmr: false, watch: null }, optimizeDeps: { noDiscovery: true } });
  const page = await browser.newPage({ viewport: { width: 1280, height: 850 }, deviceScaleFactor: 1 });
  try {
    await server.listen();
    const errors = [];
    page.on("console", e => { if (e.type() === "error" && /RENDER|[vV]alidation|[wW]gpu/.test(e.text())) errors.push(e.text()); });
    page.on("pageerror", e => errors.push(e.message));
    await page.route("**/scene.dxf", route => route.fulfill({ body: bytes, contentType: "application/dxf" }));
    await page.route("**/workspace/index.html*", async route => {
      const response = await route.fetch();
      const marker = "app = create_cloud_app();";
      const html = await response.text();
      assert(html.includes(marker));
      await route.fulfill({ response, body: html.replace(marker, marker +
        "window.probe = {app, loadSelectedDrawing, norm: normalizeWasmValue, getRendererBackend, scheduleRenderFrame};") });
    });
    await page.goto(server.resolvedUrls.local[0] + "workspace/index.html?backend=" + backend + "&culling=" + mode);
    await page.locator("#loading-overlay").waitFor({ state: "hidden" });
    const result = await page.evaluate(async ({ frames, count }) => {
      const { app, loadSelectedDrawing, norm, getRendererBackend } = window.probe;
      const frame = () => new Promise(resolve => {
        window.probe.scheduleRenderFrame();
        requestAnimationFrame(() => resolve(performance.now()));
      });
      const data = new Uint8Array(await (await fetch("/scene.dxf")).arrayBuffer());
      const start = performance.now();
      if (await loadSelectedDrawing("scene.dxf", () => data) !== "opened") throw Error("Open failed");
      const open = (await frame()) - start;
      const info = norm(app.get_geometry_info());
      const y = Math.floor(count / 2);
      const check = (x, hit) => {
        const pick = norm(app.pick_entity_at_point(x, y, 0.001));
        if (!!pick.found !== hit || (hit && pick.entity.bounds.min.y !== y)) throw Error("Incorrect pick");
      };
      if (count) {
        if (info.entity_count !== count) throw Error("Incomplete drawing");
        if (!norm(app.execute_command("view.set", {center: [50, y], height: 96})).success) throw Error("View failed");
        check(50, true);
      }
      await frame();
      const measure = async action => {
        const t = performance.now();
        action();
        const host = performance.now() - t;
        const duration = (await frame()) - t;
        const stats = norm(app.get_render_stats());
        return { host, duration, ...stats.submission };
      };
      const nav = [], edits = [];
      app.set_navigating(true);
      for (let i = -3; i < frames; i++) {
        const values = await measure(() => {
          app.pan_gesture(0, i % 2 ? 11 : -11, 1);
          app.wheel_zoom([640, 300, i % 2 ? 20 : -20], 2);
        });
        if (i >= 0) nav.push(values);
      }
      app.set_navigating(false);
      await frame();
      if (count) {
        app.select_entity_at_point(50, y, "replace", 0.001);
        await frame();
        for (let i = 0; i < frames; i++) {
          const edit = await measure(() => {
            const result = norm(app.move_selection(10, 0));
            if (!result.success) throw Error(result.message);
          });
          check(5, false);
          check(105, true);
          const undo = await measure(() => app.undo());
          check(5, true);
          if (i === 0) {
            await measure(() => app.redo());
            check(105, true);
            await measure(() => app.undo());
          }
          edits.push({edit,undo});
        }
      }
      return {backend: getRendererBackend(app), dpr: devicePixelRatio, viewport: norm(app.get_render_stats()).viewport,
        count: info.entity_count, open, nav, edits};
    }, {frames, count});
    assert.deepEqual(errors, []);
    return result;
  } finally {
    await page.close();
    await server.close();
  }
}

async function main() {
  const browser = await chromium.launch({
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH ||
      ["/usr/bin/google-chrome", "/usr/bin/microsoft-edge"].find(existsSync),
    args: backend === "gl" ? [] : ["--enable-unsafe-webgpu", "--enable-gpu", "--use-angle=vulkan", "--enable-features=Vulkan"],
  });
  try {
    console.log(JSON.stringify({ browser: browser.version(), platform: process.platform, mode,
      bytes: bytes.length, sha256: createHash("sha256").update(bytes).digest("hex") }));
    for (const [key, dir] of Object.entries(roots)) {
      const result = await sample(browser, dir);
      console.log(JSON.stringify({ key, ...result }));
      const metrics = { nav: result.nav, edit: result.edits.map(x => x.edit), undo: result.edits.map(x => x.undo) };
      for (const [operation, samples] of Object.entries(metrics)) {
        if (!samples.length) continue;
        const times = samples.map(x => x.duration).sort((a,b) => a-b);
        const percentile = (values,p) => Math.round(values[Math.ceil(p * values.length) - 1] * 10) / 10;
        const host = samples.map(x => x.host).sort((a,b) => a-b);
        console.log(JSON.stringify({key,operation,backend: result.backend, openMs: Math.round(result.open),
          p50: percentile(times,.5), p95: percentile(times,.95), hostP95: percentile(host,.95), first: samples[0]}));
      }
    }
  } finally { await browser.close(); }
}
main().catch(e => { console.error(e); process.exitCode = 1; });
