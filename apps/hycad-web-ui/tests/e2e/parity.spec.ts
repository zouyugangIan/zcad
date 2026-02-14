import { expect, test } from "@playwright/test";

test("legacy core panels are visible inside unified shell", async ({ page }) => {
  await page.goto("/");

  const frame = page.frameLocator('[data-testid="legacy-ui-frame"]');
  await expect(frame.locator("#layer-list")).toBeVisible();
  await expect(frame.locator("#command-line-container")).toBeVisible();
  await expect(frame.locator("#performance-info")).toBeVisible();
});
