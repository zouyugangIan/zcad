import path from "node:path";
import { expect, test } from "@playwright/test";
import { waitForEngineReady } from "./testDrawing";

test("React workspace toolbar and theme actions are usable", async ({ page }) => {
  await page.goto("/");
  await waitForEngineReady(page);

  await page.getByRole("button", { name: "全图" }).click();
  await page.getByRole("button", { name: "重置" }).click();
  await page.getByRole("button", { name: "切换浅色主题" }).click();

  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await expect(page.getByTestId("engine-status")).not.toHaveClass(/status-error/);
});

test("React workspace opens a DXF through the runtime boundary", async ({ page }) => {
  await page.goto("/");
  await waitForEngineReady(page);

  const fixtureDxf = path.resolve(
    __dirname,
    "../../../../hycad-parser/test_files/color_test.dxf",
  );
  const chooserPromise = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "打开 DXF" }).click();
  await (await chooserPromise).setFiles(fixtureDxf);

  await expect(page.getByTestId("engine-status")).toContainText(
    "color_test.dxf 已加载",
    { timeout: 20_000 },
  );
  await expect(page.locator(".viewport-hud")).toContainText("color_test.dxf");
});

test("legacy command workflow remains available in compatibility shell", async ({
  page,
}) => {
  await page.goto("/cloud-shell/index.html?compat=1&source=e2e");
  await expect(page.locator("#loading-overlay")).toBeHidden({ timeout: 20_000 });

  const commandInput = page.locator("#command-input");
  await commandInput.fill("L");
  await commandInput.press("Enter");
  await expect(page.locator("#command-prompt")).toContainText(
    "LINE: Specify first point:",
  );
});
