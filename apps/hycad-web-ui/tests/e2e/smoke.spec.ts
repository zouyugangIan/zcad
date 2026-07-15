import { expect, test } from "@playwright/test";

test("cloud shell ui loads", async ({ page }) => {
  await page.goto("/");

  await expect(page).toHaveURL(
    /\/cloud-shell\/index\.html\?compat=1&source=unified-shell&window=v2026\.2-v2026\.3/,
  );
  await expect(page.locator("#open-file-btn")).toBeVisible();
  await expect(page.locator("#file-input")).toHaveAttribute(
    "accept",
    ".dxf,.DXF,application/dxf,application/x-dxf",
  );
  await expect(page.locator("#cad-canvas")).toBeVisible();
});

test("cloud shell command input is available", async ({ page }) => {
  await page.goto("/");

  await expect(page.locator("#command-input")).toBeVisible();
  await expect(page.locator("#status-text")).toBeVisible();
});

test("cloud shell loads its variable UI font from the same origin", async ({ page }) => {
  const fontUrls: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("/ui-fonts/files/")) {
      fontUrls.push(request.url());
    }
  });
  await page.goto("/");
  await expect(page).toHaveURL(/\/cloud-shell\/index\.html\?compat=1/);
  await page.evaluate(async () => {
    await document.fonts.load('400 14px "Inter Variable"', "HyCAD");
    await document.fonts.load(
      '400 14px "Noto Sans SC Variable"',
      "字体方案",
    );
    await document.fonts.ready;
  });

  const fontState = await page.evaluate(() => {
    return {
      bodyFamily: getComputedStyle(document.body).fontFamily,
      interReady: document.fonts.check('400 14px "Inter Variable"', "HyCAD"),
      notoReady: document.fonts.check(
        '400 14px "Noto Sans SC Variable"',
        "字体方案",
      ),
      origin: window.location.origin,
    };
  });

  expect(fontState.bodyFamily).toContain("Inter Variable");
  expect(fontState.interReady).toBe(true);
  expect(fontState.notoReady).toBe(true);
  expect(fontUrls.length).toBeGreaterThan(0);
  expect(
    fontUrls.every((url) => new URL(url).origin === fontState.origin),
  ).toBe(true);
});
