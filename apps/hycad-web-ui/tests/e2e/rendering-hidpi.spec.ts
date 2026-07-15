import { expect, test, type Locator, type Page } from "@playwright/test";
import path from "node:path";

type CanvasSnapshot = {
  brightPixels: number;
};

async function snapshotVisibleCanvas(
  page: Page,
  canvas: Locator,
): Promise<CanvasSnapshot> {
  // A presentation canvas may return an empty readback after present. Sampling
  // the composited page verifies what the user can actually see.
  const bounds = await canvas.boundingBox();
  const viewport = page.viewportSize();
  if (!bounds || !viewport) {
    throw new Error("canvas is outside the browser viewport");
  }

  const clip = {
    x: Math.max(0, bounds.x),
    y: Math.max(0, bounds.y),
    width: Math.min(bounds.width, viewport.width - Math.max(0, bounds.x)),
    height: Math.min(bounds.height, viewport.height - Math.max(0, bounds.y)),
  };
  if (clip.width <= 0 || clip.height <= 0) {
    throw new Error("canvas has no visible presentation area");
  }
  const screenshot = await page.screenshot({ clip });
  return page.evaluate(async (base64Png) => {
    const response = await fetch(`data:image/png;base64,${base64Png}`);
    const bitmap = await createImageBitmap(await response.blob());
    const probe = document.createElement("canvas");
    probe.width = bitmap.width;
    probe.height = bitmap.height;
    const context = probe.getContext("2d", { willReadFrequently: true });
    if (!context) {
      bitmap.close();
      throw new Error("2D canvas context is unavailable");
    }

    context.drawImage(bitmap, 0, 0);
    bitmap.close();
    const data = context.getImageData(0, 0, probe.width, probe.height).data;
    const minimumDimension = Math.min(probe.width, probe.height);
    const step = Math.max(1, Math.floor(minimumDimension / 400));
    const margin = Math.max(step, Math.floor(minimumDimension * 0.02));
    let brightPixels = 0;

    for (let y = margin; y < probe.height - margin; y += step) {
      for (let x = margin; x < probe.width - margin; x += step) {
        const offset = (y * probe.width + x) * 4;
        const brightness = Math.max(
          data[offset],
          data[offset + 1],
          data[offset + 2],
        );
        if (brightness <= 96) {
          continue;
        }

        brightPixels += 1;
      }
    }

    return { brightPixels };
  }, screenshot.toString("base64"));
}

async function waitForAnimationFrames(page: Page, count: number): Promise<void> {
  await page.evaluate(
    (frameCount) =>
      new Promise<void>((resolve) => {
        let remaining = frameCount;
        const onFrame = () => {
          remaining -= 1;
          if (remaining <= 0) {
            resolve();
          } else {
            requestAnimationFrame(onFrame);
          }
        };
        requestAnimationFrame(onFrame);
      }),
    count,
  );
}

async function loadFixture(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator("#loading-overlay")).toBeHidden({
    timeout: 20_000,
  });
  const fixtureDxf = path.resolve(
    __dirname,
    "../../../../hycad-parser/test_files/color_test.dxf",
  );
  await page.locator("#file-input").setInputFiles(fixtureDxf);
  await expect(page.locator("#status-text")).toContainText(
    "color_test.dxf loaded",
    { timeout: 20_000 },
  );
}

test("wheel zoom in and out stays rendered without a pointer move", async ({
  page,
}) => {
  await loadFixture(page);

  // Fixed shell chrome visually overlaps the full-size canvas. Hide only that
  // chrome so screenshots sample the GPU presentation; the production event
  // overlay remains active for wheel input.
  await page.addStyleTag({
    content: `
      #layers-panel,
      #toggle-panel-btn,
      #command-line-container,
      .status-bar,
      #compat-shell-banner,
      #coord-display {
        visibility: hidden !important;
      }
      .canvas-container::before,
      .canvas-container::after {
        display: none !important;
      }
    `,
  });

  const canvas = page.locator("#cad-canvas");
  await page.evaluate(async () => {
    await document.fonts.ready;
  });
  await waitForAnimationFrames(page, 20);
  await expect
    .poll(async () => (await snapshotVisibleCanvas(page, canvas)).brightPixels, {
      timeout: 10_000,
      message: "the loaded drawing should reach the presentation canvas",
    })
    .toBeGreaterThan(20);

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

  const bounds = await canvas.boundingBox();
  if (!bounds) {
    throw new Error("canvas has no browser layout box");
  }
  await page.mouse.move(bounds.x + bounds.width / 2, bounds.y + bounds.height / 2);

  // No pointer movement after this point: this is the historical reproduction.
  const wheelDeltas = [
    ...Array<number>(6).fill(-120),
    ...Array<number>(6).fill(120 / 1.12),
  ];
  for (const [index, deltaY] of wheelDeltas.entries()) {
    await page.mouse.wheel(0, deltaY);
    await waitForAnimationFrames(page, 5);
    const frame = await snapshotVisibleCanvas(page, canvas);
    expect(
      frame.brightPixels,
      `zoom frame ${index + 1} should not remain blank`,
    ).toBeGreaterThan(4);
  }
});
