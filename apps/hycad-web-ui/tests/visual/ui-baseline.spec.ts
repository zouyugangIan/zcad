import { expect, test } from "@playwright/test";

test("toolbar and panel baseline", async ({ page }) => {
  await page.goto("/");

  const frame = page.frameLocator('[data-testid="legacy-ui-frame"]');
  await expect(frame.locator("#cad-canvas")).toBeVisible();
  await expect(frame.locator("#loading-overlay")).toBeHidden({ timeout: 15_000 });

  await expect(page).toHaveScreenshot("home-baseline.png", {
    fullPage: true,
    maxDiffPixelRatio: 0.05,
    mask: [
      frame.locator("#performance-info"),
      frame.locator("#render-health-board"),
      frame.locator("#coord-display"),
      frame.locator("#state-debug-panel")
    ]
  });
});
