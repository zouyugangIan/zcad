import { expect, test } from "@playwright/test";

test("runtime parity markers are visible", async ({ page }) => {
  await page.goto("/");

  await expect(page.getByTestId("platform-value")).toBeVisible();
  await expect(page.getByTestId("parallel-mode")).toBeVisible();
  await expect(page.getByTestId("overlay-mode")).toBeVisible();

  await page.getByTestId("command-input").fill("line");
  await page.getByTestId("btn-command-run").click();
  await expect(page.getByTestId("command-stage")).toContainText("collect");
});
