// Run after prepare:workspace. See report.md for inputs, metrics and --check.
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const assert = require('node:assert/strict');
const { createRequire } = require('node:module');
const { createHash } = require('node:crypto');
const { pathToFileURL } = require('node:url');
const root = path.resolve(__dirname, '../../..');
const web = path.join(root, 'apps/hycad-web-ui');
const fromWeb = createRequire(path.join(web, 'package.json'));
const { chromium } = fromWeb('playwright');
const output =
  process.argv.slice(2).find((arg) => arg !== '--check') ||
  fs.mkdtempSync(path.join(os.tmpdir(), 'hycad-drawing-'));
const annotated =
  process.env.HYCAD_ANNOTATIVE_DWG ||
  fs.globSync(
    path.join(
      process.env.CARGO_HOME || path.join(os.homedir(), '.cargo'),
      'registry/src/*/acadrust-0.6.8/tests/fixtures/issue177/annotative_2018.dwg',
    ),
  )[0];
const sha = (data) => createHash('sha256').update(data).digest('hex');
const results = { inputs: {}, captures: {}, checks: {} };

// Keep repeated DXF groups in order. Inspect just the relevant records in this fixture.
function inspect(source) {
  const rows = source.split(/\r?\n/);
  const records = [];
  for (let i = 0; i + 1 < rows.length; i += 2) {
    const code = Number(rows[i]);
    if (code === 0) records.push({});
    if (records.length) (records.at(-1)[code] ??= []).push(rows[i + 1].trim());
  }
  const byHandle = (handle) => records.find((r) => r[5]?.[0] === handle);
  const hatch = byHandle('2E8');
  const dim = byHandle('2D7');
  return {
    sha256: sha(Buffer.from(source, 'latin1')),
    alignedContexts: records
      .filter((r) => r[0][0] === 'ACDB_ALDIMOBJECTCONTEXTDATA_CLASS')
      .map((r) => ({ id: r[5][0], scale: r[340]?.[0], block: r[2]?.[0] })),
    dimension: { block: dim?.[2], dictionary: dim?.[360], xdata: dim?.[1001] },
    hatch: {
      flags: hatch?.[92],
      count: hatch?.[93],
      edgesOrBulgeFlag: hatch?.[72],
      endAngle: hatch?.[51],
      x: hatch?.[10],
      y: hatch?.[20],
    },
  };
}

// Diagnostic controls only. Neither the source DWG nor the workspace is patched.
async function makeControls(buffer) {
  const pkg = path.join(root, 'hycad-dwg/pkg/hycad_dwg');
  const { default: init, convert_dwg } = await import(pathToFileURL(pkg + '.js'));
  await init({ module_or_path: fs.readFileSync(pkg + '_bg.wasm') });
  const conversion = convert_dwg(buffer);
  results.conversion = conversion.report;
  const source = Buffer.from(conversion.dxf).toString('latin1');
  results.intermediate = inspect(source);
  function change(handle, code, old, value) {
    const rows = source.split('\n');
    let active = false;
    for (let i = 0; i + 1 < rows.length; i += 2) {
      const key = rows[i].trim(),
        v = rows[i + 1].trim();
      if (key === '0') active = false;
      if (key === '5' && v === handle) active = true;
      if (active && key === code && old(v)) {
        rows[i + 1] = rows[i + 1].replace(v, value);
        return Buffer.from(rows.join('\n'), 'latin1');
      }
    }
    throw new Error('Missing fixture record ' + handle + '/' + code);
  }
  return {
    dim: change('2D7', '2', (v) => v === '*D2', '*D3'),
    ellipse: change(
      '2E8',
      '51',
      (v) => Math.abs(Number(v) - 45) < 1e-8,
      String((Math.atan2(1, 0.5) * 180) / Math.PI),
    ),
  };
}
// prettier-ignore
const dxf = (entities, blocks = []) => Buffer.from([
  0,'SECTION',2,'HEADER',9,'$ACADVER',1,'AC1027',0,'ENDSEC',
  ...(blocks.length ? [0,'SECTION',2,'BLOCKS',...blocks,0,'ENDSEC'] : []),
  0,'SECTION',2,'ENTITIES',...entities,0,'ENDSEC',0,'EOF',''
].join('\n'));
const line = (x, y, a, b) => [0, 'LINE', 8, 0, 62, 3, 10, x, 20, y, 11, a, 21, b];
const insert = (name, x, y) => [0, 'INSERT', 8, 0, 2, name, 10, x, 20, y];
const block = (name, ...body) => [0, 'BLOCK', 8, 0, 2, name, 70, 0, 10, 0, 20, 0, ...body, 0, 'ENDBLK'];
const nested = dxf(
  [...insert('PARENT', 0, 0), ...insert('CHILD', -20, 0)],
  [
    ...block('CHILD', ...line(0, -6, 0, 6)),
    ...block('PARENT', ...line(-7, 0, 7, 0), ...insert('CHILD', 0, 0)),
  ],
);
const solid = dxf([0, 'SOLID', 8, 0, 62, 3, 10, 0, 20, 0, 11, 40, 21, 0, 12, 0, 22, 20, 13, 40, 23, 20]);
// prettier-ignore
const pattern = side => dxf([0,'HATCH',8,0,62,3,10,0,20,0,30,0,2,'TEST',70,0,71,0,91,1,
  92,3,72,0,73,1,93,4,10,0,20,0,10,side,20,0,10,side,20,side,10,0,20,side,97,0,
  75,0,76,0,52,0,41,1,77,0,78,1,53,0,43,0,44,0,45,0,46,0.5,79,2,49,1,49,-1,98,0]);
async function run(page) {
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.route('**/workspace/index.html*', async (route) => {
    const response = await route.fetch();
    const html = await response.text();
    const marker = 'app = create_cloud_app();';
    assert.ok(html.includes(marker));
    await route.fulfill({
      response,
      body: html.replace(
        marker,
        marker +
          `
      window.audit = {app, exec:(c,p)=>normalizeWasmValue(app.execute_command(c,p)),
        stats:()=>normalizeWasmValue(app.get_render_stats()),
        screen:(x,y)=>normalizeWasmValue(world_to_screen(app,x,y))};`,
      ),
    });
  });
  await page.goto('/workspace/index.html?backend=gl');
  await page.locator('#loading-overlay').waitFor({ state: 'hidden' });
  await page.locator('#text-display-mode').selectOption('original');
  await page.locator('#collapse-panel-btn').click();
  await page.mouse.move(1, 1);
  await page.addStyleTag({
    content: '#success-message,#error-message,#render-health-board { visibility:hidden }',
  });
  const canvas = page.locator('#cad-canvas');
  const exec = async (c, p = {}) => {
    const result = await page.evaluate(([c, p]) => window.audit.exec(c, p), [c, p]);
    assert.ok(result.success, c + ' ' + JSON.stringify(result).slice(0, 500));
    return result.result;
  };
  let currentFile;
  const open = async (name, buffer) => {
    currentFile = name;
    results.inputs[name] = sha(buffer);
    if (name.endsWith('.dxf')) fs.writeFileSync(path.join(output, name), buffer);
    await page.locator('#file-input').setInputFiles({ name, mimeType: 'application/octet-stream', buffer });
    await page.getByRole('tab', { selected: true, name, exact: true }).waitFor({ timeout: 30000 });
    await page.locator('#loading-overlay').waitFor({ state: 'hidden' });
    console.log('OPEN', name, sha(buffer));
  };
  const capture = async (name, center, height, points = []) => {
    await exec('view.set', { center, height });
    await page.evaluate(async () => {
      const { app } = window.audit;
      app.render();
      for (let i = 0; i < 20; i++) {
        await new Promise(requestAnimationFrame);
        if (app.needs_render()) app.render();
      }
    });
    await page.waitForFunction(() => !window.audit.app.needs_render());
    const png = await canvas.screenshot({ path: path.join(output, name + '.png'), scale: 'device' });
    const result = await page.evaluate(
      async ({ img, points, name }) => {
        const raster = await createImageBitmap(
          new Blob([Uint8Array.from(atob(img), (c) => c.charCodeAt(0))]),
        );
        const ctx = new OffscreenCanvas(raster.width, raster.height).getContext('2d');
        ctx.drawImage(raster, 0, 0);
        const c = document.querySelector('#cad-canvas');
        const rgb = points.map(([x, y]) => {
          const p = window.audit.screen(x, y);
          const px = Math.round((p.x * raster.width) / c.width),
            py = Math.round((p.y * raster.height) / c.height);
          if (px < 3 || py < 3 || px >= raster.width - 3 || py >= raster.height - 3)
            throw new Error('offscreen ' + [x, y]);
          const data = ctx.getImageData(px - 2, py - 2, 5, 5).data;
          return [0, 1, 2].map((ch) => Math.max(...Array.from(data).filter((v, i) => i % 4 === ch)));
        });
        const extra = {};
        if (name.startsWith('dim-') || name.startsWith('solid-')) {
          const { width: w, height: h } = raster;
          const data = ctx.getImageData(0, 0, w, h).data;
          if (name.startsWith('dim-')) {
            // Only the label is white in this box, above the line at y=20.
            const bottom = Math.floor((window.audit.screen(50, 20.25).y * h) / c.height);
            let min = h,
              max = -1;
            for (let y = 0; y < bottom; y++)
              for (let x = Math.floor(w / 4); x < (3 * w) / 4; x++) {
                if (data[(y * w + x) * 4] > 128) {
                  min = Math.min(min, y);
                  max = Math.max(max, y);
                }
              }
            extra.textPx = Math.max(0, max - min + 1);
          } else {
            let ink = 0;
            for (let i = 0; i < data.length; i += 4)
              if (data[i + 1] > 128 && data[i + 1] > data[i] * 1.5) ink++;
            extra.coverage = ink / (40 * 20 * (h / 27) ** 2);
          }
        }
        const { batch } = window.audit.stats();
        return {
          ...extra,
          rgb,
          lines: batch.lines,
          triangles: batch.triangles,
          texts: batch.texts,
          size: [raster.width, raster.height],
          backend: window.audit.app.get_renderer_backend(),
        };
      },
      { img: png.toString('base64'), points, name },
    );
    assert.equal(result.backend, 'Gl');
    results.captures[name] = { input: currentFile, ...result, center, height, points, sha256: sha(png) };
    console.log(name, JSON.stringify(result), sha(png));
    return result;
  };
  await open(
    'dimassoc-perpendicular.dwg',
    fs.readFileSync(path.join(root, 'hycad-dwg/tests/fixtures/dimassoc-perpendicular.dwg')),
  );
  await capture('control', [80, 40], 110, [
    [50, 0],
    [50, 65],
    [150, 40],
    [110, 77.52],
  ]);
  const dwg = fs.readFileSync(annotated);
  const controls = await makeControls(dwg);
  await open('annotative_2018.dwg', dwg);
  const copy = Buffer.from(await page.evaluate(() => Array.from(window.audit.app.dxf_bytes())));
  results.exported = inspect(copy.toString('latin1'));
  const ellipseView = [
    [5.78, 4],
    1.4,
    [
      [5.75, 3.8],
      [5.75, 4.055],
      [5.75, 4.4],
    ],
  ];
  await capture('ellipse', ...ellipseView);
  for (const value of ['1:1', '1:2']) {
    await exec('setvar', { name: 'CANNOSCALE', value });
    assert.equal((await exec('scalelistedit')).current, value);
    await capture('dim-' + value.at(-1), [50, 21.5], 13, [
      [50, 20],
      [50, 24],
    ]);
  }
  await exec('setvar', { name: 'CANNOSCALE', value: '1:1' });
  await capture('dim-return', [50, 21.5], 13, [[50, 20]]);
  await open('forced-block.dxf', controls.dim);
  await capture('dim-forced', [50, 21.5], 13, [
    [50, 20],
    [50, 24],
  ]);
  await open('forced-angle.dxf', controls.ellipse);
  await capture('ellipse-forced', ...ellipseView);
  await open('copy.dxf', copy);
  await capture('ellipse-copy', ...ellipseView);
  await exec('setvar', { name: 'CANNOSCALE', value: '1:2' });
  assert.equal((await exec('scalelistedit')).current, '1:2');
  await capture('dim-copy', [50, 21.5], 13, [
    [50, 20],
    [50, 24],
  ]);
  await exec('setvar', { name: 'CANNOSCALE', value: '1:1' });
  await capture('dim-copy-return', [50, 21.5], 13, [[50, 20]]);
  const blockView = [
    [-6, 0],
    18,
    [
      [-20, 4],
      [0, 4],
      [5, 0],
    ],
  ];
  const hatchView = [
    [20, 20],
    8,
    [
      [18.5, 20],
      [19.5, 20],
      [18.5, 20.25],
    ],
  ];
  await open('flat.dxf', dxf([...line(-7, 0, 7, 0), ...line(0, -6, 0, 6), ...line(-20, -6, -20, 6)]));
  await capture('flat', ...blockView);
  const formats = ['dwg', 'dxf'];
  for (const ext of formats) {
    const fixture = (name, source) =>
      open(
        name + '.' + ext,
        ext === 'dxf' ? source : fs.readFileSync(path.join(__dirname, 'fixtures', name + '.dwg')),
      );
    await fixture('solid', solid);
    await capture('solid-' + ext, [20, 10], 27, [
      [4, 10],
      [20, 10],
      [36, 10],
    ]);
    await fixture('nested', nested);
    await capture('nested-' + ext, ...blockView);
    for (const side of ext === 'dwg' ? [40, 800] : [40, 90, 92, 800]) {
      await fixture('pattern-' + side, pattern(side));
      await capture('pattern-' + side + '-' + ext, ...hatchView);
      if (side === 800) {
        await exec('regen');
        await capture('pattern-regen-' + ext, ...hatchView);
      }
    }
  }
  assert.deepEqual(errors, []);
  const shots = results.captures;
  const lit = (name, i) => shots[name].rgb[i][1] > 110;
  const label = (name) => shots[name].textPx / shots[name].size[1];
  assert.ok(shots.control.rgb.every((rgb) => rgb[1] > 110));
  assert.ok(lit('ellipse', 0) && !lit('ellipse', 2));
  assert.ok(label('dim-1') > 0);
  assert.ok(lit('flat', 1));
  const patterned = (name) => lit(name, 0) && !lit(name, 1) && !lit(name, 2);
  for (const ext of formats) {
    assert.ok(lit('nested-' + ext, 0) && lit('nested-' + ext, 2));
    assert.ok(lit('solid-' + ext, 2));
    assert.ok(patterned('pattern-40-' + ext));
  }
  // Keep the two interchange checks separate from the five visual tests.
  results.roundTrip = {
    ellipticEdge: results.exported.hatch.edgesOrBulgeFlag?.includes('3') ?? false,
    twoContexts: results.exported.alignedContexts.length === 2 &&
      results.exported.dimension.dictionary?.length === 1 &&
      results.exported.dimension.xdata?.includes('AcadAnnotative') === true,
  };
  results.checks = {
    ellipse: lit('ellipse', 1) && lit('ellipse-copy', 0) && lit('ellipse-copy', 1) && !lit('ellipse-copy', 2),
    dimension: ['dim-2', 'dim-copy'].every((name) => Math.abs(label(name) / label('dim-1') - 2) < 0.06)
      && ['dim-return', 'dim-copy-return'].every((name) => Math.abs(label(name) / label('dim-1') - 1) < 0.03),
    solid: formats.every(
      (ext) => lit('solid-' + ext, 0) && Math.abs(shots['solid-' + ext].coverage - 1) < 0.01,
    ),
    nested: formats.every((ext) => lit('nested-' + ext, 1)),
    pattern:
      formats.every((ext) => patterned('pattern-800-' + ext) && patterned('pattern-regen-' + ext)) &&
      patterned('pattern-90-dxf') &&
      patterned('pattern-92-dxf'),
  };
  console.table(results.checks);
  console.table(results.roundTrip);
  fs.writeFileSync(path.join(output, 'results.json'), JSON.stringify(results, null, 2) + '\n');
  if (
    process.argv.includes('--check') &&
    !Object.values({ ...results.checks, ...results.roundTrip }).every(Boolean)
  )
    process.exitCode = 1;
}
async function main() {
  assert.ok(annotated, 'HYCAD_ANNOTATIVE_DWG must point to acadrust 0.6.8 issue177 fixture');
  fs.mkdirSync(output, { recursive: true });
  console.log('evidence', output);
  const { createServer } = await import(fromWeb.resolve('vite'));
  const server = await createServer({
    root: web,
    server: { host: '127.0.0.1', port: 0, open: false },
    logLevel: 'error',
  });
  let browser;
  try {
    await server.listen();
    const executablePath =
      process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH ||
      (fs.existsSync('/usr/bin/microsoft-edge') ? '/usr/bin/microsoft-edge' : undefined);
    browser = await chromium.launch({ executablePath, headless: true });
    results.browser = browser.version();
    console.log('browser', browser.version());
    const page = await browser.newPage({
      baseURL: server.resolvedUrls.local[0],
      viewport: { width: 1280, height: 850 },
      deviceScaleFactor: 1,
    });
    await run(page);
  } finally {
    await browser?.close();
    await server.close();
  }
}
main().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
