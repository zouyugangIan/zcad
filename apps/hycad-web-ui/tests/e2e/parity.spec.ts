import { expect, test } from "@playwright/test";

test("legacy core panels are visible inside unified shell", async ({
  page,
}) => {
  await page.goto("/");

  const shellFrame = page.locator('[data-testid="legacy-ui-frame"]');
  await expect(shellFrame).toHaveAttribute(
    "src",
    /\/legacy\/index\.html\?compat=1&source=unified-shell&window=v2026\.2-v2026\.3/,
  );

  const frame = page.frameLocator('[data-testid="legacy-ui-frame"]');
  await expect(
    frame.locator('[data-testid="legacy-compat-banner"]'),
  ).toBeVisible();
  await expect(frame.locator("#layer-list")).toBeVisible();
  await expect(frame.locator("#command-line-container")).toBeVisible();
  await expect(frame.locator("#performance-info")).toBeVisible();
});
