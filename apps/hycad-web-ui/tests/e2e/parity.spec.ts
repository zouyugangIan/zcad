import { expect, test } from "@playwright/test";

test("cloud shell core panels are visible inside unified shell", async ({
  page,
}) => {
  await page.goto("/");

  await expect(page).toHaveURL(
    /\/cloud-shell\/index\.html\?compat=1&source=unified-shell&window=v2026\.2-v2026\.3/,
  );

  await expect(
    page.locator('[data-testid="compat-shell-banner"]'),
  ).toBeVisible();
  await expect(page.locator("#layer-list")).toBeVisible();
  await expect(page.locator("#command-line-container")).toBeVisible();
  await expect(page.locator("#performance-info")).toBeVisible();
});
