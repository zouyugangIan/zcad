import { expect, test } from "@playwright/test";

test("legacy ui frame loads", async ({ page }) => {
  await page.goto("/");

  const frame = page.frameLocator('[data-testid="legacy-ui-frame"]');
  await expect(frame.locator("#open-file-btn")).toBeVisible();
  await expect(frame.locator("#file-input")).toHaveAttribute(
    "accept",
    ".dxf,.DXF,application/dxf,application/x-dxf"
  );
  await expect(frame.locator("#cad-canvas")).toBeVisible();
});

test("legacy command input is available", async ({ page }) => {
  await page.goto("/");

  const frame = page.frameLocator('[data-testid="legacy-ui-frame"]');
  await expect(frame.locator("#command-input")).toBeVisible();
  await expect(frame.locator("#status-text")).toBeVisible();
});
