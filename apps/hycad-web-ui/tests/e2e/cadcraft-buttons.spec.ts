import { readFileSync } from "node:fs";
import path from "node:path";
import { expect, test, type Page } from "@playwright/test";

const cases = JSON.parse(readFileSync(path.join(__dirname, "../fixtures/cadcraft-buttons.json"), "utf8"));
const emptyDxf = "0\nSECTION\n2\nENTITIES\n0\nENDSEC\n0\nEOF\n";
let page: Page;

async function input(value: string) {
  await page.locator("#command-input").fill(value);
  await page.locator("#command-input").press("Enter");
}

async function start(button: string) {
  await page.locator(`.ribbon-btn[data-cmd="${button}"]`).click();
}

async function run(button: string, inputs: string[]) {
  await start(button);
  for (const value of inputs) await input(value);
}

async function inspect() {
  return page.evaluate(() => {
    const audit = (window as any).__hycadAudit;
    return audit.normalize(audit.app.execute_command("drawing.inspect", {})).result;
  });
}

async function loadDxf(bytes = emptyDxf, filename = "button-audit.dxf") {
  await page.keyboard.press("Escape");
  await page.locator("#file-input").setInputFiles({ name: filename, mimeType: "application/dxf", buffer: Buffer.from(bytes) });
  await page.waitForFunction((name) => {
    const file = document.querySelector<HTMLInputElement>("#file-input")!;
    return file.value === "" && document.querySelector("#status-text")!.textContent!.includes(`${name} loaded:`);
  }, filename);
  await expect(page.locator("#loading-overlay")).toBeHidden();
}

async function prepareLine() {
  await run("L", ["0,0", "100,0", ""]);
  if (!(await page.locator("#layers-panel").getAttribute("class"))?.includes("collapsed")) {
    await page.locator("#collapse-panel-btn").click();
  }
  await page.locator("#fit-view-btn").click();
  // Leave genuine canvas space around both endpoints for a Window/Crossing
  // gesture; Extents' small margin otherwise puts the pointer outside canvas.
  await run("Z", ["0.5x"]);
}

async function cssPoint(x: number, y: number) {
  return page.evaluate(({ x, y }) => {
    const audit = (window as any).__hycadAudit;
    const canvas = document.querySelector<HTMLCanvasElement>("#cad-canvas")!;
    const rect = canvas.getBoundingClientRect();
    const point = audit.screen(x, y);
    return { x: rect.left + point.x * rect.width / canvas.width, y: rect.top + point.y * rect.height / canvas.height };
  }, { x, y });
}

async function drag(a: [number, number], b: [number, number]) {
  const from = await cssPoint(...a), to = await cssPoint(...b);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 6 });
  await page.mouse.up();
}

async function selectionCount() {
  return page.evaluate(() => {
    const audit = (window as any).__hycadAudit;
    return audit.normalize(audit.app.get_selection()).count;
  });
}

test.beforeAll(async ({ browser }, info) => {
  const deviceScaleFactor = Number(info.project.use.deviceScaleFactor ?? 1);
  page = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor });
  expect(await page.evaluate(() => window.devicePixelRatio)).toBe(deviceScaleFactor);
  page.on("pageerror", (error) => console.error("Workspace error:", error.message));
  await page.route("**/workspace/index.html*", async (route) => {
    const response = await route.fetch();
    const source = await response.text();
    const marker = "app = create_cloud_app();";
    expect(source).toContain(marker);
    // Test-only observation: preserve the real app, renderer, handlers and
    // command results. No product debug API or synthetic command dispatcher.
    const hook = `${marker}
      window.__hycadAudit = { app, normalize: normalizeWasmValue, outcomes: [], isSnapEnabled: () => is_snap_enabled(app),
        screen: (x, y) => normalizeWasmValue(world_to_screen(app, x, y)),
        world: (x, y) => normalizeWasmValue(screen_to_world(app, x, y)) };
      for (const method of ["start_command", "parse_command", "command_point", "command_window"]) {
        const original = app[method].bind(app);
        app[method] = (...args) => {
          const result = original(...args);
          window.__hycadAudit.outcomes.push({ method, args, ...normalizeWasmValue(result) });
          return result;
        };
      }`;
    await route.fulfill({ status: 200, contentType: "text/html", body: source.replace(marker, hook) });
  });
  await page.goto("/");
  await expect(page.locator("#loading-overlay")).toBeHidden({ timeout: 30_000 });
});

test.afterAll(async () => { await page?.close(); });
test.beforeEach(async () => {
  await loadDxf();
  if ((await page.locator("#layers-panel").getAttribute("class"))?.includes("collapsed")) {
    await page.locator("#toggle-panel-btn").click();
  }
});
test.afterEach(async ({}, info) => {
  if (info.status !== info.expectedStatus && page && !page.isClosed()) {
    await page.screenshot({ path: info.outputPath("failure.png") });
  }
});

for (const scenario of cases) {
  test(`CADCraft button: ${scenario.label}`, async () => {
    for (const [button, inputs] of scenario.setup) await run(button, inputs);
    await page.evaluate(() => { (window as any).__hycadAudit.outcomes = []; });
    await start(scenario.button);
    const initial = await page.evaluate(() => (window as any).__hycadAudit.outcomes[0]);
    expect(initial.success).toBe(true);
    expect(initial.command).toBe(scenario.expected_command);
    for (const value of scenario.inputs) await input(value);
    const state = await page.evaluate(() => (window as any).__hycadAudit.app.get_command_state());
    expect(state.active, state.prompt).toBe(false);
    const outcomes = await page.evaluate(() => (window as any).__hycadAudit.outcomes);
    expect(outcomes.every((outcome: any) => outcome.success !== false)).toBe(true);
    const drawing = await inspect();
    const expected = scenario.expected;
    expect(drawing.entityCount).toBe(expected.count);
    if (expected.type) expect(drawing.entities.some((entity: any) => entity.type === expected.type)).toBe(true);
    const sameLine = (entity: any, points: number[][]) => entity.type === "Line" &&
      Math.abs(entity.geometry.a.x - points[0][0]) < 1e-6 && Math.abs(entity.geometry.a.y - points[0][1]) < 1e-6 &&
      Math.abs(entity.geometry.b.x - points[1][0]) < 1e-6 && Math.abs(entity.geometry.b.y - points[1][1]) < 1e-6;
    if (expected.line) expect(sameLine(drawing.entities[0], expected.line)).toBe(true);
    if (expected.someLine) expect(drawing.entities.some((entity: any) => sameLine(entity, expected.someLine))).toBe(true);
    if (expected.measurement !== undefined) {
      expect(drawing.entities.some((entity: any) => entity.type === "Dimension" &&
        Math.abs(entity.geometry.measurement - expected.measurement) < 1e-6)).toBe(true);
    }
    if (expected.log) expect(outcomes.flatMap((outcome: any) => outcome.logs || []).join("\n")).toMatch(new RegExp(expected.log));
  });
}

test("MOVE accepts a real selection drag after the button is started", async () => {
  await prepareLine();
  await start("M");
  await drag([-5, 10], [105, -10]);
  expect(await selectionCount()).toBe(1);
  await input("");
  for (const point of [[0, 0], [20, 30]]) {
    const position = await cssPoint(point[0], point[1]);
    await page.mouse.click(position.x, position.y);
  }
  const drawing = await inspect();
  const tolerance = await page.evaluate(() => {
    const audit = (window as any).__hycadAudit;
    const canvas = document.querySelector<HTMLCanvasElement>("#cad-canvas")!;
    const rect = canvas.getBoundingClientRect();
    const scale = audit.normalize(audit.app.get_app_state()).view_transform.scale;
    return Math.max(canvas.width / rect.width, canvas.height / rect.height) / scale;
  });
  // Browser mouse coordinates are quantized to CSS pixels. Typed-coordinate
  // MOVE above is exact; real clicks are checked within one CSS pixel.
  for (const [actual, expected] of [[drawing.entities[0].geometry.a, { x: 20, y: 30 }], [drawing.entities[0].geometry.b, { x: 120, y: 30 }]]) {
    expect(Math.abs(actual.x - expected.x)).toBeLessThanOrEqual(tolerance);
    expect(Math.abs(actual.y - expected.y)).toBeLessThanOrEqual(tolerance);
  }
});

test("all-layer visibility, locking and search operate on the authoritative layers", async () => {
  await page.locator('button[title="Lock/Unlock All Layers"]').click();
  await expect.poll(async () => (await inspect()).layers.every((layer: any) => layer.locked)).toBe(true);
  await page.locator("#undo-btn").click();
  await expect.poll(async () => (await inspect()).layers.every((layer: any) => !layer.locked)).toBe(true);
  await page.locator("#redo-btn").click();
  await expect.poll(async () => (await inspect()).layers.every((layer: any) => layer.locked)).toBe(true);
  await page.locator('button[title="Lock/Unlock All Layers"]').click();
  await expect.poll(async () => (await inspect()).layers.every((layer: any) => !layer.locked)).toBe(true);
  await page.locator('button[title="Show/Hide All Layers"]').click();
  await expect.poll(async () => (await inspect()).layers.every((layer: any) => !layer.on || layer.frozen)).toBe(true);
  await page.locator('button[title="Show/Hide All Layers"]').click();
  await expect.poll(async () => (await inspect()).layers.every((layer: any) => layer.on && !layer.frozen)).toBe(true);
  await page.locator("#layer-search").fill("Defpoints");
  await expect(page.locator('.layer-item[data-layer-name="0"]')).toBeHidden();
  await expect(page.locator('.layer-item[data-layer-name="Defpoints"]')).toBeVisible();
  await page.locator("#filtered-locked").click();
  expect((await inspect()).layers.filter((layer: any) => layer.locked).map((l: any) => l.name)).toEqual(["Defpoints"]);
  await page.locator("#layer-search").fill("");
  await expect(page.locator('.layer-item[data-layer-name="0"]')).toBeVisible();
});

test("choosing a layer color updates the document, display and undo state", async () => {
  const getColor = () => page.evaluate(() => {
    const audit = (window as any).__hycadAudit;
    return audit.normalize(audit.app.get_layers()).find((layer: any) => layer.name === "0").color;
  });
  const originalColor = await getColor();
  await page.evaluate(() => {
    const original = HTMLInputElement.prototype.click;
    (window as any).__hycadAudit.restoreColorPicker = () => { HTMLInputElement.prototype.click = original; };
    HTMLInputElement.prototype.click = function () {
      if (this.type === "color") {
        this.value = "#12ab34";
        this.dispatchEvent(new Event("change", { bubbles: true }));
      } else original.call(this);
    };
  });
  try {
    await page.locator('.layer-item[data-layer-name="0"] .layer-color-swatch').click();
    await expect.poll(getColor).toMatch(/12ab34/i);
    await expect(page.locator('.layer-item[data-layer-name="0"] .layer-color-swatch')).toHaveCSS("background-color", "rgb(18, 171, 52)");
    await page.locator("#undo-btn").click();
    await expect.poll(getColor).toBe(originalColor);
  } finally { await page.evaluate(() => (window as any).__hycadAudit.restoreColorPicker()); }
});

test("long status messages leave Ribbon, ESC and input usable on narrow screens", async () => {
  try {
    for (const width of [1600, 640, 360]) {
      await page.setViewportSize({ width, height: 1000 });
      await loadDxf(emptyDxf, `${"long-filename-".repeat(15)}.dxf`);
      await page.locator('.ribbon-btn[data-cmd="LIST"]').click();
      await page.locator('.shortcut-btn[data-cmd="ESC"]').click();
      await page.locator("#command-input").click();
      expect(await page.evaluate(() => document.activeElement?.id)).toBe("command-input");
      const bounds = await page.evaluate(() => {
        const footer = document.querySelector(".status-bar")!.getBoundingClientRect();
        const command = document.querySelector(".command-line-container")!.getBoundingClientRect();
        const ribbon = document.querySelector(".ribbon-toolbar")!.getBoundingClientRect();
        const layers = document.querySelector(".layers-panel")!.getBoundingClientRect();
        const status = document.querySelector<HTMLElement>("#status-text")!;
        return { footerHeight: footer.height, footerTop: footer.top, commandBottom: command.bottom, ribbonBottom: ribbon.bottom, layersTop: layers.top, fullTitle: status.title === status.textContent };
      });
      expect(bounds.footerHeight).toBe(28);
      expect(bounds.commandBottom).toBeLessThanOrEqual(bounds.footerTop);
      expect(bounds.layersTop).toBeGreaterThanOrEqual(bounds.ribbonBottom);
      expect(bounds.fullTitle).toBe(true);
    }
  } finally { await page.setViewportSize({ width: 1600, height: 1000 }); }
});

test("STRETCH crossing drag retains the region and moves only the enclosed endpoint", async () => {
  await prepareLine();
  await start("S");
  await drag([110, 10], [90, -10]);
  await input("");
  await input("0,0");
  await input("20,30");
  const drawing = await inspect();
  expect(drawing.entityCount).toBe(1);
  expect(drawing.entities[0].geometry.a).toMatchObject({ x: 0, y: 0 });
  expect(drawing.entities[0].geometry.b).toMatchObject({ x: 120, y: 30 });
});

test("Window and Crossing use geometry rather than only entity bounds", async () => {
  await run("L", ["0,0", "100,100", ""]);
  await page.locator("#fit-view-btn").click();
  await drag([10, 90], [20, 80]);
  expect(await selectionCount()).toBe(0);
  await drag([20, 90], [10, 80]);
  expect(await selectionCount()).toBe(0);
  await drag([45, 55], [55, 45]);
  expect(await selectionCount()).toBe(0);
  await drag([55, 55], [45, 45]);
  expect(await selectionCount()).toBe(1);
});

test("a complete drag in one event-loop turn uses the final mouseup coordinates", async () => {
  await prepareLine();
  const from = await cssPoint(-5, 10), to = await cssPoint(105, -10);
  await page.evaluate(({ from, to }) => {
    const overlay = document.querySelector("#event-overlay")!;
    for (const [type, position, buttons] of [["mousedown", from, 1], ["mousemove", to, 1], ["mouseup", to, 0]] as const) {
      overlay.dispatchEvent(new MouseEvent(type, { bubbles: true, button: 0, buttons, clientX: position.x, clientY: position.y }));
    }
  }, { from, to });
  expect(await selectionCount()).toBe(1);
});

test("releasing a selection outside the overlay does not swallow the next base point", async () => {
  await prepareLine();
  await start("M");
  const from = await cssPoint(-5, 10);
  const outside = await page.locator(".status-bar").boundingBox();
  expect(outside).toBeTruthy();
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(outside!.x + outside!.width - 2, outside!.y + 10, { steps: 6 });
  await page.mouse.up();
  expect(await selectionCount()).toBe(1);
  await input("");
  const point = await cssPoint(0, 0);
  await page.mouse.click(point.x, point.y);
  const state = await page.evaluate(() => (window as any).__hycadAudit.app.get_command_state());
  expect(state.prompt).toMatch(/second point/i);
});

test("Realtime Zoom uses the core drag behavior and one Previous view", async () => {
  await prepareLine();
  const view = () => page.evaluate(() => (window as any).__hycadAudit.normalize((window as any).__hycadAudit.app.get_app_state()).view_transform);
  const before = await view();
  await start("Z");
  await input("");
  expect(await page.evaluate(() => (window as any).__hycadAudit.app.get_command_state().realtime_zoom)).toBe(true);
  const rect = await page.locator("#event-overlay").boundingBox();
  await page.mouse.move(rect!.x + rect!.width / 2, rect!.y + rect!.height / 2);
  await page.mouse.down();
  await page.mouse.move(rect!.x + rect!.width / 2, rect!.y + rect!.height / 4, { steps: 8 });
  await page.mouse.up();
  expect((await view()).scale / before.scale).toBeCloseTo(Math.SQRT2, 2);
  await input("");
  expect(await page.evaluate(() => (window as any).__hycadAudit.app.get_command_state().active)).toBe(false);
  await start("ZP");
  expect((await view()).scale).toBeCloseTo(before.scale);
  expect((await view()).translation).toEqual(before.translation);
});

test("expiring a notification cannot move or resize the drawing canvas", async () => {
  await prepareLine();
  const before = await page.locator("#cad-canvas").boundingBox();
  await expect(page.locator("#success-message")).toBeVisible();
  await expect(page.locator("#success-message")).toHaveCSS("pointer-events", "none");
  await expect(page.locator("#success-message")).toBeHidden({ timeout: 5_000 });
  expect(await page.locator("#cad-canvas").boundingBox()).toEqual(before);
});

test("layer edits refresh undo and preserve zero lineweight", async () => {
  const row = page.locator('.layer-item[data-layer-name="0"]');
  await expect(page.locator("#undo-btn")).toBeDisabled();
  await row.locator('button[title="Unlocked"]').click();
  await expect(page.locator("#undo-btn")).toBeEnabled();
  await page.locator("#undo-btn").click();
  await expect(row.locator('button[title="Unlocked"]')).toBeVisible();
  await row.locator("select").selectOption("0");
  await expect(row.locator("select")).toHaveValue("0");
  await page.locator("#undo-btn").click();
  await expect(row.locator("select")).toHaveValue("-3");
});

test("showing a frozen layer updates the real document and supports undo", async () => {
  const dxf = "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n1\n0\nLAYER\n2\nFrozen\n70\n1\n62\n1\n6\nCONTINUOUS\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nFrozen\n10\n0\n20\n0\n11\n100\n21\n0\n0\nENDSEC\n0\nEOF\n";
  await loadDxf(dxf);
  const row = page.locator('.layer-item[data-layer-name="Frozen"]');
  await row.locator('button[title="Click to show"]').click();
  await expect(row.locator('button[title="Click to hide"]')).toBeVisible();
  await page.locator("#undo-btn").click();
  await expect(row.locator('button[title="Click to show"]')).toBeVisible();
  await row.locator('button[title="Set as current layer"]').click();
  await expect(row).toHaveClass(/current-layer/);
  await expect(row.locator('button[title="Click to hide"]')).toBeVisible();
  expect((await inspect()).currentLayer).toBe("Frozen");
});

test("top-level Redo ends pending drawing input without fabricating a history entry", async () => {
  await run("C", ["0,0", "50"]);
  await page.locator("#undo-btn").click();
  await run("L", ["0,0"]);
  await page.locator("#redo-btn").click();
  const state = await page.evaluate(() => (window as any).__hycadAudit.app.get_command_state());
  expect(state.active).toBe(false);
  const drawing = await inspect();
  expect(drawing.counts.Circle).toBe(1);
  expect(drawing.undo.at(-1).toLowerCase()).toContain("circle");
});

test("all view buttons change the real view and Previous restores it", async () => {
  await prepareLine();
  await page.locator("#fit-view-btn").click();
  const view = () => page.evaluate(() => (window as any).__hycadAudit.normalize((window as any).__hycadAudit.app.get_app_state()).view_transform);
  const initial = await view();
  await run("Z", ["2x"]);
  const zoomed = await view();
  expect(zoomed.scale).toBeGreaterThan(initial.scale);
  await start("ZP");
  expect((await view()).scale).toBeCloseTo(initial.scale);
  await run("ZW", ["0,-10", "50,10"]);
  expect((await view()).scale).toBeGreaterThan(initial.scale);
  await run("P", ["0,0", "20,20"]);
  const panned = await view();
  await start("ZE");
  expect((await view()).translation).not.toEqual(panned.translation);
  await run("P", ["0,0", "20,20"]);
  await page.locator("#reset-view-btn").click();
  expect((await view()).scale).toBeCloseTo(initial.scale);
});

test("Save and Export download the edited authoritative DXF and reopen it", async () => {
  await run("L", ["0,0", "100,0", ""]);
  await run("M", ["ALL", "", "0,0", "20,30"]);
  await page.evaluate(() => Object.defineProperty(window, "showSaveFilePicker", { configurable: true, value: undefined }));
  for (const id of ["save-btn", "export-btn"]) {
    const pending = page.waitForEvent("download");
    await page.locator(`#${id}`).click();
    const download = await pending;
    expect(download.suggestedFilename()).toMatch(/\.dxf$/i);
    const stream = await download.createReadStream();
    expect(stream).toBeTruthy();
    const chunks: Buffer[] = [];
    for await (const chunk of stream!) chunks.push(Buffer.from(chunk));
    const dxf = Buffer.concat(chunks).toString("utf8");
    expect(dxf).toContain("LINE");
    await loadDxf(dxf, `${id}.dxf`);
    const drawing = await inspect();
    expect(drawing.entityCount).toBe(1);
    expect(drawing.entities[0].geometry.a).toMatchObject({ x: 20, y: 30 });
    expect(drawing.entities[0].geometry.b).toMatchObject({ x: 120, y: 30 });
  }
});

test("display, snap, layer-panel and metric controls update their actual state", async () => {
  const originalTheme = await page.locator("html").getAttribute("data-theme");
  await page.locator("#theme-toggle").click();
  const theme = await page.locator("html").getAttribute("data-theme");
  expect(theme).not.toBe(originalTheme);
  expect(await page.evaluate(() => (window as any).__hycadAudit.app.get_render_theme())).toBe(theme);
  await page.locator("#theme-toggle").click();
  const enabled = await page.evaluate(() => (window as any).__hycadAudit.app.is_lineweight_display_enabled());
  await page.locator("#lw-toggle-btn").click();
  expect(await page.evaluate(() => (window as any).__hycadAudit.app.is_lineweight_display_enabled())).toBe(!enabled);
  const scale = await page.evaluate(() => (window as any).__hycadAudit.app.get_lineweight_scale());
  await page.locator("#lw-scale-slider").focus();
  await page.keyboard.press("ArrowRight");
  expect(await page.evaluate(() => (window as any).__hycadAudit.app.get_lineweight_scale())).toBeGreaterThan(scale);
  const snap = await page.evaluate(() => (window as any).__hycadAudit.isSnapEnabled());
  await page.locator("#snap-toggle-btn").click();
  expect(await page.evaluate(() => (window as any).__hycadAudit.isSnapEnabled())).toBe(!snap);
  await page.locator("#snap-toggle-btn").click();
  await page.locator("#toggle-panel-btn").click();
  const collapsed = (await page.locator("#layers-panel").getAttribute("class"))!.includes("collapsed");
  await page.locator("#toggle-panel-btn").click();
  expect((await page.locator("#layers-panel").getAttribute("class"))!.includes("collapsed")).toBe(!collapsed);
  for (const metric of ["fps", "cpu", "gpu", "mem", "text", "geo", "health"]) {
    const button = page.locator(`.perf-toggle[data-metric="${metric}"]`);
    const active = (await button.getAttribute("class"))!.includes("active");
    await button.click();
    expect((await button.getAttribute("class"))!.includes("active")).toBe(!active);
    await button.click();
  }
});

test("bottom shortcuts execute commands and cancel without being obscured", async () => {
  for (const button of ["L", "C", "A", "REC", "PL", "M", "CO", "E", "TR", "O", "DI"]) {
    await loadDxf();
    const scenario = cases.find((entry: any) => entry.button === button);
    for (const [seed, inputs] of scenario.setup) await run(seed, inputs);
    await page.locator(`.shortcut-btn[data-cmd="${button}"]`).click();
    for (const value of scenario.inputs) await input(value);
    expect((await inspect()).entityCount, button).toBe(scenario.expected.count);
  }
  await loadDxf();
  await run("C", ["0,0", "10"]);
  await page.locator('.shortcut-btn[data-cmd="U"]').click();
  expect((await inspect()).entityCount).toBe(0);
  await page.locator('.shortcut-btn[data-cmd="REDO"]').click();
  expect((await inspect()).entityCount).toBe(1);
  for (const [button, inputs] of [["Z", ["2x"]], ["P", ["0,0", "20,20"]], ["RE", []]] as const) {
    await page.locator(`.shortcut-btn[data-cmd="${button}"]`).click();
    for (const value of inputs) await input(value);
    expect(await page.evaluate(() => (window as any).__hycadAudit.app.get_command_state().active)).toBe(false);
  }
  await start("L");
  await page.locator('.shortcut-btn[data-cmd="ESC"]').click();
  expect(await page.evaluate(() => (window as any).__hycadAudit.app.get_command_state().active)).toBe(false);
});

test("REGEN reuploads the display while REDRAW preserves its buffers", async () => {
  const renderStats = () => page.evaluate(() => {
    const audit = (window as any).__hycadAudit;
    return audit.normalize(audit.app.get_render_stats());
  });
  await prepareLine();
  await run("C", ["0,0", "10"]);
  await page.locator("#undo-btn").click();
  await drag([-5, 10], [105, -10]);
  const before = await inspect();
  const selected = await selectionCount();
  const initial = await renderStats();

  await input("REDRAW");
  expect((await renderStats()).buffer_generation).toBe(initial.buffer_generation);
  await start("RE");
  const after = await inspect();
  const stats = await renderStats();
  expect(stats.buffer_generation).toBeGreaterThan(initial.buffer_generation);
  expect(stats.spatial.entries).toBeGreaterThan(0);
  expect(stats.batch.lines).toBeGreaterThan(0);
  await page.locator("#command-input").blur();
  await page.keyboard.type("re");
  await page.keyboard.press("Enter");
  expect((await renderStats()).buffer_generation).toBeGreaterThan(stats.buffer_generation);
  await expect(page.locator("#status-text")).toContainText("Drawing regenerated");
  expect(after.entities).toEqual(before.entities);
  expect(await selectionCount()).toBe(selected);
  await expect(page.locator("#redo-btn")).toBeEnabled();
});

test("wheel bursts and a middle drag each keep one Previous view", async () => {
  await prepareLine();
  const location = await cssPoint(30, 0);
  const cursor = { x: Math.round(location.x), y: Math.round(location.y) };
  const anchor = await page.evaluate(({ x, y }) => {
    const canvas = document.querySelector<HTMLCanvasElement>("#cad-canvas")!;
    const rect = canvas.getBoundingClientRect();
    return (window as any).__hycadAudit.world(
      (x - rect.left) * canvas.width / rect.width, (y - rect.top) * canvas.height / rect.height,
    );
  }, cursor);
  const geometryAnchor = [anchor.x, anchor.y] as const;
  const before = await cssPoint(...geometryAnchor);
  const oldSpan = (await cssPoint(60, 0)).x - before.x;
  await page.mouse.move(cursor.x, cursor.y);
  for (let i = 0; i < 3; i++) await page.mouse.wheel(0, -120);
  await expect.poll(async () => (await cssPoint(60, 0)).x - before.x).toBeGreaterThan(oldSpan * 3.0);
  const anchored = await cssPoint(...geometryAnchor);
  expect(Math.hypot(anchored.x - before.x, anchored.y - before.y)).toBeLessThan(0.1);
  await start("ZP");
  expect(await cssPoint(...geometryAnchor)).toEqual(before);

  await page.mouse.move(cursor.x, cursor.y);
  await page.mouse.down({ button: "middle" });
  await page.mouse.move(cursor.x + 36, cursor.y + 18, { steps: 6 });
  await page.mouse.up({ button: "middle" });
  await expect.poll(async () => (await cssPoint(...geometryAnchor)).x).toBeCloseTo(before.x + 36, 1);
  expect((await cssPoint(...geometryAnchor)).y).toBeCloseTo(before.y + 18, 1);
  await start("ZP");
  expect(await cssPoint(...geometryAnchor)).toEqual(before);
});

test("multiple drawings keep independent edits, views and save destinations", async () => {
  await run("L", ["0,0", "100,0", ""]);
  await run("Z", ["3x"]);
  const initial = await cssPoint(0, 0);
  const active = page.locator('[role=tab][aria-selected=true]');
  const index = await page.getByRole("tab").count() - 1;
  const files = ["first.dxf", "second.dxf"].map(name => ({
    name, mimeType: "application/dxf", buffer: Buffer.from(emptyDxf),
  }));
  await page.locator("#file-input").setInputFiles(files);
  await expect(active).toHaveText("second.dxf");
  await run("C", ["0,0", "20"]);
  await page.getByRole("tab", { name: "first.dxf" }).click();
  await expect(page.locator("#undo-btn")).toBeDisabled();
  await page.getByRole("tab").nth(index).click();
  expect(await cssPoint(0, 0)).toEqual(initial);
  await page.locator("#undo-btn").click();
  expect((await inspect()).entityCount).toBe(0);
  await page.getByRole("tab", { name: "second.dxf" }).click();
  expect((await inspect()).counts.Circle).toBe(1);
  await page.evaluate(() => {
    const w = window as any;
    w.calls = [];
    Object.defineProperty(window, "showSaveFilePicker", { configurable: true,
      value: async ({ suggestedName }: { suggestedName: string }) => {
        w.calls.push(suggestedName);
        if (w.calls.length === 1) throw new DOMException("Cancelled", "AbortError");
        return { name: "copy.dxf", createWritable: async () => ({
          write: (bytes: Uint8Array) => w.calls.push(new TextDecoder().decode(bytes).includes("CIRCLE")),
          close: () => w.calls.push("closed"),
        }) };
      },
    });
  });
  await page.keyboard.press("Control+s");
  await expect(page.locator("#status-text")).toHaveText("Save cancelled");
  await page.getByRole("button", { name: "Close second.dxf" }).click();
  await page.getByRole("button", { name: "Save DXF" }).click();
  await expect(active).toHaveText("first.dxf");
  expect(await page.evaluate(() => (window as any).calls)).toEqual(["second.dxf", "second.dxf", true, "closed"]);
});

test("layout editing and plot preview preserve drawing history", async () => {
  await page.locator("#drawing-space").selectOption("Layout1");
  await run("L", ["30,30", "100,30", ""]);
  await expect(page.locator("#plot-pdf")).toBeVisible();
  await page.locator("#plot-pdf").click();
  const dialog = page.locator("#plot-preview");
  await dialog.locator('[name=sheet]').selectOption("A4");
  await expect(dialog.locator("img")).toBeVisible();
  const download = page.waitForEvent("download");
  await dialog.getByText("Download PDF").click();
  const pdf = readFileSync(await (await download).path()).toString();
  expect(pdf).toContain("%PDF-1.4");
  expect(pdf).toContain("841.889764 595.275591");
  expect(await page.evaluate(() => (window as any).__hycadAudit.app.drawing_dirty())).toBe(true);
  await page.locator("#drawing-space").selectOption("Model");
  await page.locator("#undo-btn").click();
  await expect(page.locator("#drawing-space")).toHaveValue("Layout1");
  await page.locator("#redo-btn").click();
  await expect(page.locator("#drawing-space")).toHaveValue("Layout1");
});

test("block save defaults to continuing and requires a second confirmation", async () => {
  await page.evaluate(() => {
    const w = window as any;
    const { app, normalize } = w.__hycadAudit;
    const line = normalize(app.execute_command("line",{ points: [[0,0],[10,0]] }));
    app.execute_command("block",{name:"B",base:[0,0],handles:line.result.handles});
    app.execute_command("bedit",{name:"B"});
    w.picks = 0;
    Object.defineProperty(window,"showSaveFilePicker",{configurable:true,value:async () => {w.picks++;return null;}});
  });
  await page.locator("#save-btn").click();
  const dialog = page.locator("#save-block");
  await expect(dialog.locator("strong")).toHaveText("B");
  await expect(dialog.getByText("Continue editing")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await page.locator("#export-btn").click();
  page.once("dialog", prompt => prompt.dismiss());
  await dialog.getByText("Commit block").click();
  await expect(dialog).toBeHidden();
  expect(await page.evaluate(() => (window as any).picks)).toBe(0);
  expect(await page.evaluate(() => (window as any).__hycadAudit.app.drawing_dirty())).toBe(true);
});
