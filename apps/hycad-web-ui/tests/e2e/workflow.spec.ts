import { expect, test } from "@playwright/test";

test("open/layer/select/edit/save/export workflow", async ({ page }) => {
  await page.goto("/");

  await page.getByTestId("btn-open-mock").click();
  await expect(page.getByTestId("file-name")).toContainText("sample.dxf");

  await page.getByTestId("btn-layer-toggle").click();
  await expect(page.getByTestId("visible-layer-count")).toContainText("2");

  await page.getByTestId("btn-select-101").click();
  await expect(page.getByTestId("selection-count")).toContainText("1");

  await page.getByTestId("btn-edit-move").click();
  await expect(page.getByTestId("edit-log")).toContainText("move(");

  await page.getByTestId("btn-save-dxf").click();
  await expect(page.getByTestId("export-log")).toContainText("saved");

  await page.getByTestId("btn-export-svg").click();
  await expect(page.getByTestId("export-log")).toContainText("exported svg");
});
