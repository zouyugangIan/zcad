import { expect, test } from "@playwright/test";

test("toolbar and panel baseline", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveScreenshot("home-baseline.png", {
    fullPage: true
  });
});
