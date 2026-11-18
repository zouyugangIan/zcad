import { expect, test } from "@playwright/test";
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
