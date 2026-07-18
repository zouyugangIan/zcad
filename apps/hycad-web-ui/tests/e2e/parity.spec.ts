import { expect, test } from "@playwright/test";
import { waitForEngineReady } from "./testDrawing";

test("compatibility shell remains reachable from the React workspace", async ({
  page,
}) => {
  await page.goto("/");
  await waitForEngineReady(page);

  const compatibilityLink = page.getByRole("link", { name: "兼容界面" });
  await expect(compatibilityLink).toHaveAttribute(
    "href",
    /cloud-shell\/index\.html\?compat=1/,
  );

  await page.goto("/cloud-shell/index.html?compat=1&source=e2e");
  await expect(page.getByTestId("compat-shell-banner")).toBeVisible();
  await expect(page.locator("#layer-list")).toBeVisible();
  await expect(page.locator("#command-line-container")).toBeVisible();
  await expect(page.locator("#performance-info")).toBeVisible();
});
