import { expect, test } from "@playwright/test";

test("open unified frontend shell", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByText("HyCAD Unified Frontend 2026")).toBeVisible();
  await expect(page.getByText("Next 16 + Tauri v2")).toBeVisible();
});

test("command input updates stage", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("command-input").fill("line");
  await page.getByTestId("btn-command-run").click();
  await expect(page.getByTestId("command-stage")).toContainText("collect");
});
