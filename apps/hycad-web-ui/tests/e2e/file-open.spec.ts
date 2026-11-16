import path from "node:path";
import { expect, test } from "@playwright/test";

for (const fsPickerAvailable of [true, false]) {
  test(`canonical workspace opens and reopens DXF with File System Access ${fsPickerAvailable ? "available" : "unavailable"}`, async ({ page }) => {
    await page.addInitScript((available) => {
      Object.defineProperty(window, "showOpenFilePicker", {
        configurable: true,
        value: available
          ? async () => {
              // Chrome rejects files under /run/media as sensitive paths.
              throw new DOMException("Sensitive directory", "AbortError");
            }
          : undefined,
      });
    }, fsPickerAvailable);

    await page.goto("/");
    await expect(page.locator("#open-file-btn")).toBeEnabled();
    await expect(page.locator("#loading-overlay")).toBeHidden({ timeout: 20_000 });

    const fixtureDxf = path.resolve(
      __dirname,
      "../../../../hycad-parser/test_files/color_test.dxf",
    );
    for (let attempt = 0; attempt < 2; attempt += 1) {
      const chooserPromise = page.waitForEvent("filechooser", { timeout: 5_000 });
      await page.locator("#open-file-btn").click();
      const chooser = await chooserPromise;
      expect(chooser.isMultiple()).toBe(false);
      await expect(page.locator("#file-input")).toHaveAttribute("accept", /\.dxf/);
      await chooser.setFiles(fixtureDxf);

      await expect(page.locator("#status-text")).toContainText(
        "color_test.dxf loaded: 6 entities",
        { timeout: 20_000 },
      );
      await expect(page.locator("#loading-overlay")).toBeHidden();
      await expect(page.locator("#error-message")).toBeHidden();
      await expect(page.locator("#save-btn")).toBeEnabled();
      await expect(page.locator("#file-input")).toHaveValue("");
      await expect(page.locator("#layer-list")).toContainText("RED_LAYER");
    }
  });
}
