import { expect, test } from "@playwright/test";

test("toolbar and panel baseline", async ({ page }) => {
  await page.goto("/");

  await expect(page.locator("#cad-canvas")).toBeVisible();
  await expect(page.locator("#loading-overlay")).toBeHidden({
    timeout: 15_000,
  });

  await expect(page).toHaveScreenshot("home-baseline.png", {
    fullPage: true,
    maxDiffPixelRatio: 0.05,
    mask: [
      page.locator("#performance-info"),
      page.locator("#render-health-board"),
      page.locator("#coord-display"),
      page.locator("#state-debug-panel"),
    ],
  });
});
