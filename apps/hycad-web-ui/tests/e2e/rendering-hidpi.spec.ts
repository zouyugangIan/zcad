import { expect, test, type Page } from "@playwright/test";
import {
  createDenseTextDxf,
  loadDxfFromMemory,
  parseTextRenderPair,
  waitForEngineReady,
} from "./testDrawing";

test("dense CAD text remains complete across HiDPI zoom round trips", async ({
  page,
}) => {
  const fatalEvents: string[] = [];
  page.on("pageerror", (error) => fatalEvents.push(error.message));
  page.on("console", (message) => {
    if (
      message.type() === "error" &&
      /device lost|uncaptured|panic|rendering frame failed/i.test(
        message.text(),
      )
    ) {
      fatalEvents.push(message.text());
    }
  });

  await page.goto("/?surface=render-test");
  await waitForEngineReady(page);
  await loadDxfFromMemory(page, "text-80.dxf", createDenseTextDxf());

  const canvas = page.locator("#cad-canvas");
  const pixelScale = await canvas.evaluate((element) => {
    const source = element as HTMLCanvasElement;
    const rect = source.getBoundingClientRect();
    return {
      x: source.width / rect.width,
      y: source.height / rect.height,
      devicePixelRatio,
    };
  });
  expect(pixelScale.devicePixelRatio).toBe(2);
  expect(pixelScale.x).toBeGreaterThan(1.5);
  expect(pixelScale.y).toBeGreaterThan(1.5);

  const readPair = async () =>
    parseTextRenderPair(await page.getByTestId("text-rendered").innerText());
  const expectCompleteFrame = async (minimumCandidates: number) => {
    await expect
      .poll(
        async () => {
          const pair = await readPair();
          return pair.candidates >= minimumCandidates &&
            pair.rendered === pair.candidates
            ? pair.candidates
            : -1;
        },
        { timeout: 8_000 },
      )
      .toBeGreaterThanOrEqual(minimumCandidates);
    await expect(page.getByTestId("text-health-status")).toHaveText("正常");
  };

  await expectCompleteFrame(80);
  const bounds = await canvas.boundingBox();
  if (!bounds) throw new Error("CAD canvas has no layout bounds");
  await page.mouse.move(
    bounds.x + bounds.width / 2,
    bounds.y + bounds.height / 2,
  );

  for (let index = 0; index < 8; index += 1) {
    await page.mouse.wheel(0, -75);
  }
  await expectCompleteFrame(1);

  for (let index = 0; index < 16; index += 1) {
    await page.mouse.wheel(0, 75);
  }
  await expectCompleteFrame(1);

  for (let index = 0; index < 8; index += 1) {
    await page.mouse.wheel(0, -75);
  }
  await expectCompleteFrame(80);

  await expect(page.getByTestId("text-atlas-rejected")).toHaveText("0");
  expect(fatalEvents).toEqual([]);
});

const mapOrigin = 1_000_000_000;

function displayDxf(): string {
  const x = (offset: number) => mapOrigin + offset;
  return [
    0, "SECTION", 2, "HEADER", 9, "$LTSCALE", 40, 2, 0, "ENDSEC",
    0, "SECTION", 2, "TABLES", 0, "TABLE", 2, "LTYPE", 70, 1,
    0, "LTYPE", 2, "TESTDASH", 70, 0, 72, 65, 73, 2, 40, 20, 49, 12, 74, 0, 49, -8, 74, 0,
    0, "ENDTAB", 0, "ENDSEC", 0, "SECTION", 2, "ENTITIES",
    0, "LINE", 8, "0", 6, "TESTDASH", 48, 0.5, 62, 1, 10, x(-45), 20, x(22), 11, x(35), 21, x(22),
    0, "CIRCLE", 8, "0", 62, 3, 10, x(-8), 20, x(-10), 40, 12,
    0, "ARC", 8, "0", 62, 4, 10, x(30), 20, x(-10), 40, 15, 50, 0, 51, 180,
    0, "TEXT", 8, "0", 62, 2, 10, x(-28), 20, x(-28), 40, 4, 1, "GRID",
    0, "ENDSEC", 0, "EOF", "",
  ].join("\n");
}

for (const backend of ["auto", "gl"]) {
  test(`CAD strokes and labels render at a large world origin on ${backend}`, async ({ page }) => {
    await page.setViewportSize({ width: 1400, height: 900 });
    const errors: string[] = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.route("**/workspace/index.html*", async (route) => {
      const response = await route.fetch();
      const marker = "app = create_cloud_app();";
      const source = await response.text();
      expect(source).toContain(marker);
      await route.fulfill({
        response,
        body: source.replace(marker, `${marker}
          window.__displayAudit = { app, stats: () => normalizeWasmValue(app.get_render_stats()),
            screen: (x, y) => normalizeWasmValue(world_to_screen(app, x, y)) };`),
      });
    });
    await page.goto(`/workspace/index.html?backend=${backend}`);
    await expect(page.locator("#loading-overlay")).toBeHidden({ timeout: 30_000 });
    await page.locator("#file-input").setInputFiles({
      name: "precision.dxf", mimeType: "application/dxf", buffer: Buffer.from(displayDxf()),
    });
    await expect(page.locator("#status-text")).toContainText("precision.dxf loaded:");
    await page.locator("#collapse-panel-btn").click();
    const stats = () => page.evaluate(() => (window as any).__displayAudit.stats());
    const settle = () => page.waitForFunction(() => !(window as any).__displayAudit.app.needs_render());
    const canvas = page.locator("#cad-canvas");
    // The test samples the presented canvas, with no diagnostic readback path in the app.
    async function sampleColors(points: number[][]): Promise<number[][]> {
      const png = await canvas.screenshot({
        scale: "device",
        style: "#success-message { visibility: hidden; }",
      });
      return page.evaluate(async ({ png, points, origin }) => {
        const bytes = Uint8Array.from(atob(png), char => char.charCodeAt(0));
        const raster = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
        const target = new OffscreenCanvas(raster.width, raster.height);
        const ctx = target.getContext("2d")!;
        ctx.drawImage(raster, 0, 0);
        const canvas = document.querySelector<HTMLCanvasElement>("#cad-canvas")!;
        const screen = (window as any).__displayAudit.screen;
        return points.map(([x, y]) => {
          const p = screen(origin + x, origin + y);
          const px = Math.round(p.x * raster.width / canvas.width);
          const py = Math.round(p.y * raster.height / canvas.height);
          const colors = ctx.getImageData(px - 2, py - 2, 5, 5).data;
          return [0, 1, 2].map(channel =>
            Math.max(...Array.from(colors).filter((_, index) => index % 4 === channel)));
        });
      }, { png: png.toString("base64"), points, origin: mapOrigin });
    }

    await settle();
    const initial = await stats();
    expect(initial.text.frame_rendered).toBe(1);
    if (backend === "gl") {
      const actual = await page.evaluate(() => (window as any).__displayAudit.app.get_renderer_backend());
      expect(actual).toBe("Gl");
    }
    const angle = 2 * Math.PI / 3;
    const points = [[-40, 22], [-29, 22], [4, -10], [30 + 15 * Math.cos(angle), -10 + 15 * Math.sin(angle)], [4.4, -10]];
    const [dash, gap, circle, arc, circleOutside] = await sampleColors(points);
    expect(dash[0]).toBeGreaterThan(100);
    expect(gap[0]).toBeLessThan(60);
    expect(circle[1]).toBeGreaterThan(100);
    expect(Math.min(arc[1], arc[2])).toBeGreaterThan(100);
    expect(circleOutside[1]).toBeLessThan(60);

    await page.evaluate((origin) => {
      const app = (window as any).__displayAudit.app;
      app.execute_command("view.set", { center: [origin + 12, origin - 3], height: 24 });
      app.render();
    }, mapOrigin);
    // Direct API commands share the product renderer. Flush its finite
    // refinement window even though this probe bypassed the UI scheduler.
    await page.evaluate(async () => {
      const app = (window as any).__displayAudit.app;
      for (let i = 0; i < 8 && app.needs_render(); i++) {
        await new Promise(requestAnimationFrame);
        app.render();
      }
    });
    await settle();
    const refined = await stats();
    expect(refined.batch.lines).toBeGreaterThan(initial.batch.lines);
    const [closeCircle, closeArc, closeCircleOutside] = await sampleColors(points.slice(2));
    expect(closeCircle[1]).toBeGreaterThan(100);
    expect(Math.min(closeArc[1], closeArc[2])).toBeGreaterThan(100);
    expect(closeCircleOutside[1]).toBeLessThan(60);
    expect(refined.recovery.uncaptured_error_events).toBe(0);
    expect(errors).toEqual([]);
  });
}

type Label = { x: number; y: number; height: number; text: string; factor?: number };

function labelDxf(labels: Label[]) {
  return [
    0, "SECTION", 2, "HEADER", 9, "$ACADVER", 1, "AC1021", 0, "ENDSEC",
    0, "SECTION", 2, "ENTITIES",
    ...labels.flatMap(({ x, y, height, text, factor }) => [
      0, "TEXT", 8, "0", 62, 6, 10, x, 20, y, 40, height, 41, factor ?? 1, 1, text,
    ]),
    0, "ENDSEC", 0, "EOF", "",
  ].join("\n");
}

async function openTextDrawing(page: Page, backend: string, source: string, fontsReady = true) {
  await page.setViewportSize({ width: 1500, height: 1020 });
  await page.route("**/workspace/index.html*", async route => {
    const response = await route.fetch();
    const source = await response.text();
    const marker = "app = create_cloud_app();";
    expect(source).toContain(marker);
    await route.fulfill({
      response,
      body: source.replace(marker, `${marker}
        const drawTextFrame = app.render.bind(app);
        window.__textProbe = {
          manual: false,
          screen: (x, y) => normalizeWasmValue(world_to_screen(app, x, y)),
          stats: () => normalizeWasmValue(app.get_render_stats()),
          draw: (x, y, height) => {
            app.execute_command("view.set", { center: [x, y], height });
            drawTextFrame();
          },
        };
        app.render = () => {
          if (!window.__textProbe.manual) drawTextFrame();
        };
      `),
    });
  });
  await page.goto(`/workspace/index.html?backend=${backend}`);
  await expect(page.locator("#loading-overlay")).toBeHidden({ timeout: 30_000 });
  if (fontsReady) {
    await page.waitForFunction(() => (window as any).__textProbe.stats().text_cache.font_probe.ready);
  }
  await page.locator("#collapse-panel-btn").click();
  await page.locator("#file-input").setInputFiles({
    name: "visibility.dxf", mimeType: "application/dxf", buffer: Buffer.from(source),
  });
  await expect(page.locator("#status-text")).toContainText("visibility.dxf loaded:");
  if (fontsReady) {
    await page.evaluate(() => { (window as any).__textProbe.manual = true; });
  }
}

async function drawTextFrame(page: Page, x: number, y: number, height: number) {
  return page.evaluate(([x, y, height]) => {
    const probe = (window as any).__textProbe;
    probe.draw(x, y, height);
    return probe.stats().text;
  }, [x, y, height]);
}

async function countLabelPixels(page: Page, labels: Label[], width: number, height: number) {
  const png = await page.locator("#cad-canvas").screenshot({
    scale: "device", style: "#success-message, #coords-display { visibility: hidden; }",
  });
  return page.evaluate(async ({ png, labels, width, height }) => {
    const bytes = Uint8Array.from(atob(png), ch => ch.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const canvas = document.querySelector<HTMLCanvasElement>("#cad-canvas")!;
    const ctx = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d")!;
    ctx.drawImage(bitmap, 0, 0);
    const pixels = ctx.getImageData(0, 0, bitmap.width, bitmap.height).data;
    const screen = (window as any).__textProbe.screen;
    return labels.filter(label => {
      const p = screen(label.x, label.y);
      const x = Math.round(p.x * bitmap.width / canvas.width);
      const y = Math.round(p.y * bitmap.height / canvas.height);
      for (let row = Math.max(0, y - height); row < Math.min(y + 3, bitmap.height); row++) {
        for (let col = Math.max(0, x - 1); col < Math.min(x + width, bitmap.width); col++) {
          const i = (row * bitmap.width + col) * 4;
          if (Math.min(pixels[i], pixels[i + 2]) - pixels[i + 1] > 25) return true;
        }
      }
      return false;
    }).length;
  }, { png: png.toString("base64"), labels, width, height });
}

for (const backend of ["auto", "gl"]) {
  test(`first zoom return frame retains every label on ${backend}`, async ({ page }) => {
    const labels = Array.from({ length: 80 }, (_, i) => ({
      x: i % 10 * 20 - 90, y: Math.floor(i / 10) * 16 - 56, height: 3, text: `T${100 + i}`,
    }));
    await openTextDrawing(page, backend, labelDxf(labels));
    await drawTextFrame(page, 0, 0, 155);
    expect(await countLabelPixels(page, labels, 110, 37)).toBe(80);
    expect((await drawTextFrame(page, -88, -55, 7)).frame_candidates).toBe(1);
    const returned = await drawTextFrame(page, 0, 0, 155);
    expect(returned.frame_rendered).toBe(80);
    expect(await countLabelPixels(page, labels, 110, 37)).toBe(80);
  });

  test(`dense text survives the layout cache bound on ${backend}`, async ({ page }) => {
    const labels = Array.from({ length: 10_300 }, (_, i) => ({
      x: i % 124 * 10 - 615, y: Math.floor(i / 124) * 10 - 415, height: 6.5, text: "H",
    }));
    await openTextDrawing(page, backend, labelDxf(labels));
    const frame = await drawTextFrame(page, 0, -25, 1100);
    expect(frame.frame_invalid).toBe(0);
    expect(frame.frame_rendered).toBe(10_300);
    expect(await countLabelPixels(page, labels, 14, 13)).toBe(10_300);
  });
}

for (const backend of ["auto", "gl"]) {
  test(`CAD width factors scale actual mixed-script ink at constant height on ${backend}`, async ({ page }) => {
    const factors = [0.68, 0.7, 0.75, 0.8, 0.82, 1];
    const labels = factors.map((factor, i) => ({
      x: -27, y: 18 - 8 * i, height: 4, text: "12cm厚C50钢纤维防水混凝土", factor,
    }));
    await openTextDrawing(page, backend, labelDxf(labels));
    const selector = page.locator("#text-display-mode");
    await expect(selector).toHaveValue("comfort");
    for (const mode of ["comfort", "original"]) {
      await selector.selectOption(mode);
      for (const height of [80, 58]) {
        const frame = await drawTextFrame(page, 0, 0, height);
        expect(frame.frame_rendered).toBe(labels.length);
        const png = await page.locator("#cad-canvas").screenshot({
          scale: "device", style: "#success-message, #coords-display { visibility: hidden; }",
        });
        const ink = await page.evaluate(async ({ png, labels }) => {
          const bytes = Uint8Array.from(atob(png), ch => ch.charCodeAt(0));
          const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
          const ctx = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d")!;
          ctx.drawImage(bitmap, 0, 0);
          const data = ctx.getImageData(0, 0, bitmap.width, bitmap.height).data;
          const canvas = document.querySelector<HTMLCanvasElement>("#cad-canvas")!;
          const screen = (window as any).__textProbe.screen;
          return labels.map(({ x, y, height }) => {
            const top = Math.floor(screen(x, y + height * 1.3).y * bitmap.height / canvas.height);
            const bottom = Math.ceil(screen(x, y - height * 0.4).y * bitmap.height / canvas.height);
            let left = bitmap.width, right = -1, first = bottom, last = top;
            for (let row = top; row <= bottom; row++) {
              for (let col = 0; col < bitmap.width; col++) {
                const i = (row * bitmap.width + col) * 4;
                // ACI 6 ink, independent of grid brightness and antialiasing.
                if (Math.min(data[i], data[i + 2]) - data[i + 1] < 75) continue;
                left = Math.min(left, col);
                right = Math.max(right, col);
                first = Math.min(first, row);
                last = Math.max(last, row);
              }
            }
            return { width: right - left + 1, height: last - first + 1 };
          });
        }, { png: png.toString("base64"), labels });
        const normal = ink[ink.length - 1];
        expect(normal.width).toBeGreaterThan(300);
        for (const [i, factor] of factors.entries()) {
          expect(Math.abs(ink[i].width - factor * normal.width)).toBeLessThanOrEqual(3);
          expect(Math.abs(ink[i].height - normal.height)).toBeLessThanOrEqual(2);
        }
      }
    }
    expect(await page.evaluate(() => localStorage.getItem("hycad.textDisplayMode"))).toBe("original");
  });
}

test("ink remains visible when wide text pans past the viewport edge", async ({ page }) => {
  const label = { x: -220, y: 0, height: 10, text: "W".repeat(20) };
  await openTextDrawing(page, "gl", labelDxf([label]));
  const sharedRegion = [{ ...label, x: -66 }];
  await drawTextFrame(page, -40, 0, 100);
  expect(await countLabelPixels(page, sharedRegion, 288, 126)).toBe(1);
  await drawTextFrame(page, 0, 0, 100);
  expect(await countLabelPixels(page, sharedRegion, 288, 126)).toBe(1);
});

for (const backend of ["auto", "gl"]) {
  test(`visible glyphs spill into more atlas pages on ${backend}`, async ({ page }) => {
    // Fractional heights produce distinct raster sizes while shaping the same face.
    const labels = Array.from({ length: 180 }, (_, i) => ({
      x: (i % 18) * 7 - 71, y: Math.floor(i / 18) * 7 - 35,
      height: 17 + i / 80, text: "H",
    }));
    await openTextDrawing(page, backend, labelDxf(labels));
    const frame = await drawTextFrame(page, 0, 0, 100);
    expect(frame.atlas_pages).toBeGreaterThan(1);
    expect(frame.atlas_texture_bytes).toBeLessThanOrEqual(160 * 1024 * 1024);
    expect(frame.frame_atlas_rejected).toBe(0);
    expect(frame.frame_raster_glyphs).toBe(180);
    expect(await countLabelPixels(page, [labels[0], labels[85], labels[179]], 180, 240)).toBe(3);
  });

  test(`an oversize glyph uses its outline beside regular text on ${backend}`, async ({ page }) => {
    const oversized = { x: -5, y: -6, height: 21, text: "H" };
    const regular = { x: 5.5, y: 2.5, height: 0.15, text: "T" };
    await openTextDrawing(page, backend, labelDxf([oversized, regular]));
    const frame = await drawTextFrame(page, 0, 0, 8);
    expect(frame.frame_outline_glyphs).toBe(1);
    expect(frame.frame_raster_glyphs).toBe(1);
    expect(frame.frame_atlas_rejected).toBe(0);
    expect(await countLabelPixels(page, [regular], 32, 34)).toBe(1);
    const leftStem = { ...oversized, x: -3, y: 0 };
    expect(await countLabelPixels(page, [leftStem], 400, 240)).toBe(1);
  });
}

test("font activation redraws Chinese labels while the workspace is idle", async ({ page }) => {
  let releaseFont!: () => void;
  const paused = new Promise<void>(resolve => { releaseFont = resolve; });
  await page.route("**/NotoSansSC-Regular.otf", async route => {
    await paused;
    await route.continue();
  });
  const label = { x: -20, y: 0, height: 5, text: "结构标注" };
  try {
    await openTextDrawing(page, "gl", labelDxf([label]), false);
    await drawTextFrame(page, 0, 0, 100);
    const fontReady = () => page.evaluate(() => (window as any).__textProbe.stats().text_cache.font_probe.ready);
    expect(await fontReady()).toBe(false);
    releaseFont();
    await expect.poll(fontReady).toBe(true);
    await expect.poll(() => page.evaluate(() => (window as any).__textProbe.stats().text.frame_raster_glyphs)).toBe(4);
    expect(await page.evaluate(() => (window as any).__textProbe.stats().text_cache.glyph_resolve_miss_count)).toBe(0);
    expect(await countLabelPixels(page, [label], 420, 110)).toBe(1);
  } finally {
    releaseFont();
  }
});

test("rotated MTEXT, block attributes and dimension labels share text visibility", async ({ page }) => {
  const source = [
    0, "SECTION", 2, "BLOCKS",
    0, "BLOCK", 2, "LABEL_BLOCK", 70, 2, 10, 0, 20, 0, 30, 0,
    0, "ATTDEF", 8, "0", 10, 0, 20, 0, 40, 4, 1, "template", 2, "LABEL", 70, 0,
    0, "ATTDEF", 8, "0", 62, 6, 10, 0, 20, -3, 40, 4, 1, "CONST", 2, "CONSTANT", 70, 2,
    0, "ENDBLK",
    0, "BLOCK", 2, "*D1", 70, 1, 10, 0, 20, 0, 30, 0,
    0, "TEXT", 8, "0", 62, 6, 10, 21, 20, -12, 40, 4, 1, "300",
    0, "ENDBLK",
    0, "ENDSEC",
    0, "SECTION", 2, "ENTITIES",
    0, "MTEXT", 8, "0", 62, 6, 10, -22, 20, 12, 40, 4, 41, 40, 50, 90, 71, 1, 1, "ROT",
    0, "INSERT", 8, "0", 62, 6, 2, "LABEL_BLOCK", 10, -52, 20, -18, 66, 1,
    0, "ATTRIB", 8, "0", 62, 6, 10, -44, 20, -10, 40, 4, 1, "ATTR", 2, "LABEL", 70, 0,
    0, "SEQEND", 8, "0",
    0, "DIMENSION", 8, "0", 2, "*D1", 10, 21, 20, -14, 11, 21, 21, -12, 70, 32,
    13, 20, 23, -18, 14, 35, 24, -18,
    0, "ENDSEC", 0, "EOF", "",
  ].join("\n");
  await openTextDrawing(page, "gl", source);
  const spots = [
    { x: -22, y: 12, height: 4, text: "ROT" },
    { x: -44, y: -10, height: 4, text: "ATTR" },
    { x: 21, y: -12, height: 4, text: "300" },
  ];
  const frame = await drawTextFrame(page, 0, 0, 100);
  expect(frame.frame_rendered).toBe(4);
  expect(await countLabelPixels(page, spots, 260, 250)).toBe(3);
  expect(await countLabelPixels(page, [{ x: -52, y: -21, height: 4, text: "CONST" }], 145, 75)).toBe(1);
});

test("rotated physical-pixel preview and released drag select the same source handle", async ({page}) => {
  await page.route("**/workspace/index.html*", async route => {
    const response = await route.fetch();
    const source = await response.text();
    const marker = "app = create_cloud_app();";
    await route.fulfill({response,body:source.replace(marker,marker+
      "window.selectionProbe = {app, normalize: normalizeWasmValue, world: (x,y) => normalizeWasmValue(screen_to_world(app,x,y))};")});
  });
  await page.goto("/workspace/index.html?backend=gl&ff_selection_worker=1");
  await expect(page.locator("#loading-overlay")).toBeHidden({timeout:30000});
  await page.locator("#collapse-panel-btn").click();
  const coords = await page.evaluate(() => {
    const {app, normalize:n,world} = (window as any).selectionProbe;
    const canvas=document.querySelector<HTMLCanvasElement>("#cad-canvas")!;
    const rect=canvas.getBoundingClientRect();
    const x=canvas.width/2, y=canvas.height/2;
    app.execute_command("line",{points:[[45,0],[50,0]]});
    app.execute_command("line",{points:[[0,95],[0,100]]});
    const result=n(app.execute_command("view.set",{center:[0,0],height:canvas.height,twist:45}));
    if (!result.success) throw Error(result.message);
    const a=world(x-60,y-100),b=world(x+60,y+100);
    const preview=n(app.preview_box_select(a.x,a.y,b.x,b.y,"window"));
    const inside=n(app.pick_entity_at_point(47,0,1)).entity.id;
    const css=(x:number,y:number)=>[rect.x+x*rect.width/canvas.width,rect.y+y*rect.height/canvas.height];
    return {a:css(x-60,y-100),b:css(x+60,y+100),inside,ids:preview.entities};
  });
  expect(coords.ids).toEqual([coords.inside]);
  await page.mouse.move(coords.a[0],coords.a[1]);
  await page.mouse.down();
  await page.mouse.move(coords.b[0],coords.b[1],{steps:3});
  await page.mouse.up();
  expect(await page.evaluate(()=>{
    const {app,normalize}=(window as any).selectionProbe;
    return normalize(app.get_selection()).entities;
  })).toEqual([coords.inside]);
});
