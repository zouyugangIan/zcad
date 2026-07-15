import { expect, test } from "@playwright/test";
import path from "node:path";

test("cloud shell toolbar actions are clickable", async ({ page }) => {
  await page.goto("/");

  await page.locator("#fit-view-btn").click();
  await page.locator("#reset-view-btn").click();
  await page.locator("#lw-toggle-btn").click();

  await expect(page.locator("#status-text")).toBeVisible();
});

test("cloud shell loads DXF and starts line command", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveURL(
    /\/cloud-shell\/index\.html\?compat=1&source=unified-shell&window=v2026\.2-v2026\.3/,
  );

  const fixtureDxf = path.resolve(
    __dirname,
    "../../../../hycad-parser/test_files/color_test.dxf",
  );

  await expect(page.locator("#loading-overlay")).toBeHidden({
    timeout: 20_000,
  });
  const fileInput = page.locator("#file-input");
  await expect(fileInput).toHaveAttribute(
    "accept",
    ".dxf,.DXF,application/dxf,application/x-dxf",
  );
  await fileInput.setInputFiles(fixtureDxf);

  await expect(page.locator("#status-text")).toContainText(
    "color_test.dxf loaded",
    {
      timeout: 20_000,
    },
  );

  const commandInput = page.locator("#command-input");
  await commandInput.fill("L");
  await commandInput.press("Enter");

  await expect(page.locator("#command-prompt")).toContainText(
    "LINE: Specify first point:",
  );
});
