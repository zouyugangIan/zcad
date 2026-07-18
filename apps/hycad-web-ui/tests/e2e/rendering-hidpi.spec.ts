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
    await page.mouse.wheel(0, -240);
  }
  await expectCompleteFrame(1);

  for (let index = 0; index < 16; index += 1) {
    await page.mouse.wheel(0, 240);
  }
  await expectCompleteFrame(1);

  for (let index = 0; index < 8; index += 1) {
    await page.mouse.wheel(0, -240);
  }
  await expectCompleteFrame(80);

  await expect(page.getByTestId("text-atlas-rejected")).toHaveText("0");
  expect(fatalEvents).toEqual([]);
});
