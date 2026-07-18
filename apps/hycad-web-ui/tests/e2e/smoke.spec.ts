import { expect, test } from "@playwright/test";
import { waitForEngineReady } from "./testDrawing";

test("canonical command workspace is the default entry", async ({ page }) => {
  const diagnosticRequests: string[] = [];
  page.on("request", (request) => {
    if (/render-test-main|RenderTestApp/.test(request.url())) {
      diagnosticRequests.push(request.url());
    }
  });
  await page.goto("/");
  await expect(page).toHaveURL(
    /\/workspace\/index\.html\?source=canonical-workspace/,
  );
  await expect(page.locator("#loading-overlay")).toBeHidden({
    timeout: 20_000,
  });

  await expect(page.locator("#ribbon-toolbar")).toBeVisible();
  await expect(page.locator("#command-line-container")).toBeVisible();
  await expect(page.locator("#cad-canvas")).toBeVisible();
  await expect(page.locator("#layer-list")).toBeVisible();
  expect(diagnosticRequests).toEqual([]);
});

test("render diagnostics surface initializes when explicitly requested", async ({
  page,
}) => {
  await page.goto("/?surface=render-test");
  await waitForEngineReady(page);

  await expect(page.getByTestId("render-test-shell")).toBeVisible();
  await expect(page.getByRole("button", { name: "打开 DXF" })).toBeEnabled();
  await expect(page.getByTestId("text-health-status")).toHaveText("正常");
});

test("workspace loads its variable UI fonts from the same origin", async ({
  page,
}) => {
  const fontUrls: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("/ui-fonts/files/")) {
      fontUrls.push(request.url());
    }
  });

  await page.goto("/");
  await expect(page).toHaveURL(
    /\/workspace\/index\.html\?source=canonical-workspace/,
  );
  await page.evaluate(async () => {
    await document.fonts.load('400 14px "Inter Variable"', "HyCAD");
    await document.fonts.load('400 14px "Noto Sans SC Variable"', "字体方案");
    await document.fonts.ready;
  });

  const fontState = await page.evaluate(() => ({
    bodyFamily: getComputedStyle(document.body).fontFamily,
    interReady: document.fonts.check('400 14px "Inter Variable"', "HyCAD"),
    notoReady: document.fonts.check(
      '400 14px "Noto Sans SC Variable"',
      "字体方案",
    ),
    origin: window.location.origin,
  }));

  expect(fontState.bodyFamily).toContain("Inter Variable");
  expect(fontState.interReady).toBe(true);
  expect(fontState.notoReady).toBe(true);
  expect(fontUrls.length).toBeGreaterThan(0);
  expect(
    fontUrls.every((url) => new URL(url).origin === fontState.origin),
  ).toBe(true);
});
