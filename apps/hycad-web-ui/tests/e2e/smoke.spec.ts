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
