import { expect, test } from "@playwright/test";

test("legacy toolbar actions are clickable", async ({ page }) => {
  await page.goto("/");

  const frame = page.frameLocator('[data-testid="legacy-ui-frame"]');
  await frame.locator("#fit-view-btn").click();
  await frame.locator("#reset-view-btn").click();
  await frame.locator("#lw-toggle-btn").click();

  await expect(frame.locator("#status-text")).toBeVisible();
});
