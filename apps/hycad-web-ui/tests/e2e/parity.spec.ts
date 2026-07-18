import { expect, test } from "@playwright/test";
import { waitForEngineReady } from "./testDrawing";

test("render diagnostics remains an explicit test surface", async ({
  page,
}) => {
  await page.goto("/?surface=render-test");
  await waitForEngineReady(page);

  await expect(page.getByTestId("render-test-shell")).toBeVisible();
  const workspaceLink = page.getByRole("link", {
    name: "命令工作区",
    exact: true,
  });
  await expect(workspaceLink).toHaveAttribute(
    "href",
    /workspace\/index\.html\?source=render-test-return/,
  );

  await workspaceLink.click();
  await expect(page).toHaveURL(
    /\/workspace\/index\.html\?source=render-test-return/,
  );
  await expect(page.locator("#loading-overlay")).toBeHidden({
    timeout: 20_000,
  });
  await expect(page.locator("#layer-list")).toBeVisible();
  await expect(page.locator("#command-line-container")).toBeVisible();
  await expect(page.locator("#performance-info")).toBeVisible();
});
