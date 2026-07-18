import { expect, test } from "@playwright/test";

test("toolbar and panel baseline", async ({ page }) => {
  await page.goto("/?surface=render-test");

  await expect(page.locator("#cad-canvas")).toBeVisible();
  await expect(page.getByTestId("engine-status")).toContainText(
    "图形引擎已就绪",
    {
      timeout: 15_000,
    },
  );

  await expect(page).toHaveScreenshot("home-baseline.png", {
    fullPage: true,
    maxDiffPixelRatio: 0.05,
    mask: [
      page.locator(".backend-badge"),
      page.locator(".status-bar > span:last-child"),
    ],
  });
});
