// Run with native Node after prepare:workspace. Optional arguments are the
// number of fresh pages and a second public/ from a previous build for A/B.
const { strict: assert } = require('node:assert');
const { createRequire } = require('node:module');
const { createHash } = require('node:crypto');
const { existsSync } = require('node:fs');
const path = require('node:path');
const web = path.resolve(__dirname, '../apps/hycad-web-ui');
const fromWeb = createRequire(path.join(web, 'package.json'));
const { chromium } = fromWeb('playwright');
const pages = Number(process.argv[2] || 30);
const roots = { current: path.join(web, 'public') };
if (process.argv[3]) roots.previous = path.resolve(process.argv[3]);
const lines = 64000;
const source = '0\nSECTION\n2\nENTITIES\n' + Array.from({ length: lines }, (_, i) =>
  `0\nLINE\n8\n0\n10\n0\n20\n${i}\n11\n100\n21\n${i}\n`).join('') + '0\nENDSEC\n0\nEOF\n';

async function sample(browser, baseURL) {
  const page = await browser.newPage({ baseURL, viewport: { width: 1280, height: 850 }, deviceScaleFactor: 1 });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  try {
    // Expose the live workspace only in the intercepted test response.
    await page.route('**/workspace/index.html*', async route => {
      const response = await route.fetch();
      const marker = 'app = create_cloud_app();';
      const html = await response.text();
      assert.ok(html.includes(marker));
      await route.fulfill({ response, body: html.replace(marker, marker + `
        window.probe = { app, loadSelectedDrawing, normalizeWasmValue };
        const info = console.info;
        console.info = (...args) => {
          if (args[0] === '[OPEN]') window.probe.metrics = args[1];
          info.apply(console, args);
        };`) });
    });
    await page.goto('/workspace/index.html?backend=gl');
    await page.locator('#loading-overlay').waitFor({ state: 'hidden' });
    const samples = await page.evaluate(async ({ source, lines }) => {
      const { app, loadSelectedDrawing, normalizeWasmValue: norm } = window.probe;
      const samples = [];
      for (const file of ['first.dxf', 'second.dxf']) {
        const bytes = new TextEncoder().encode(source);
        const start = performance.now();
        const result = await loadSelectedDrawing(file, () => bytes);
        if (result !== 'opened') throw Error('Failed to open ' + file + ' ' + document.querySelector('#error-message')?.textContent);
        await new Promise(requestAnimationFrame);
        const frame = performance.now();
        const pick = norm(app.pick_entity_at_point(50, 1234, 0.001));
        const hit = performance.now();
        const command = norm(app.start_command('line'));
        const end = performance.now();
        if (!pick.found || pick.entity.bounds.min.y !== 1234 || !command.active || !command.success ||
            norm(app.get_geometry_info()).entity_count !== lines) throw Error('Drawing not editable or incorrect line picked');
        app.cancel_command();
        samples.push({ file, ...window.probe.metrics, frame: frame - start, pick: hit - frame, editable: end - start });
      }
      return samples;
    }, { source, lines });
    assert.deepEqual(errors, []);
    return samples;
  } finally { await page.close(); }
}
async function main() {
  assert.ok(Number.isSafeInteger(pages) && pages > 0);
  const { createServer } = await import(fromWeb.resolve('vite'));
  const servers = {};
  const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH ||
    ['/usr/bin/google-chrome', '/usr/bin/microsoft-edge'].find(existsSync) });
  try {
    console.log(JSON.stringify({ browser: browser.version(), pages, lines, bytes: source.length,
      sha256: createHash('sha256').update(source).digest('hex') }));
    for (const [key, publicDir] of Object.entries(roots)) {
      servers[key] = await createServer({ configFile: false, root: web, publicDir, logLevel: 'error',
        server: { host: '127.0.0.1', port: 0, hmr: false, watch: null }, optimizeDeps: { noDiscovery: true } });
      await servers[key].listen();
    }
    const times = {};
    for (let round = 0; round < pages; round++) {
      const keys = Object.keys(servers);
      for (const key of round % 2 ? keys.reverse() : keys) {
        for (const metrics of await sample(browser, servers[key].resolvedUrls.local[0])) {
          console.log(JSON.stringify({ key, round, ...metrics }));
          (times[key + '/' + metrics.file] ??= []).push(metrics.editable);
        }
      }
    }
    for (const [key, values] of Object.entries(times)) {
      values.sort((a,b) => a-b);
      const percentile = p => Math.round(values[Math.ceil(values.length * p) - 1]);
      console.log(JSON.stringify({ key, p50: percentile(.5), p95: percentile(.95) }));
    }
  } finally {
    await browser.close();
    await Promise.all(Object.values(servers).map(server => server.close()));
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
