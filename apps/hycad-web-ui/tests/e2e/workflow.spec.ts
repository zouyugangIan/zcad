import path from "node:path";
import { expect, test } from "@playwright/test";
import { waitForEngineReady } from "./testDrawing";

test("render diagnostics toolbar and theme actions are usable", async ({
  page,
}) => {
  await page.goto("/?surface=render-test");
  await waitForEngineReady(page);

  await page.getByRole("button", { name: "全图" }).click();
  await page.getByRole("button", { name: "重置" }).click();
  await page.getByRole("button", { name: "切换浅色主题" }).click();

  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await expect(page.getByTestId("engine-status")).not.toHaveClass(
    /status-error/,
  );
});

test("render diagnostics opens a DXF through the runtime boundary", async ({
  page,
}) => {
  await page.goto("/?surface=render-test");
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

test("canonical command workflow accepts CAD commands", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveURL(
    /\/workspace\/index\.html\?source=canonical-workspace/,
  );
  await expect(page.locator("#loading-overlay")).toBeHidden({
    timeout: 20_000,
  });

  const commandInput = page.locator("#command-input");
  await commandInput.fill("L");
  await commandInput.press("Enter");
  await expect(page.locator("#command-prompt")).toContainText(
    "LINE: Specify first point:",
  );
});

test("WASM snapshot edits and history keep scene geometry consistent", async ({ page }) => {
  await page.route("**/delta-regression", (route) => route.fulfill({
    contentType: "text/html", body: "<!doctype html><title>Delta regression</title>",
  }));
  await page.goto("/delta-regression");
  const result = await page.evaluate(async () => {
    const modulePath = "/engine/pkg/hycad_app_cloud.js";
    const wasm = await import(modulePath);
    await wasm.default();
    const app = wasm.create_cloud_app();
    const field = (value: any, key: string) => value instanceof Map ? value.get(key) : value[key];
    type Entry = { id: string; min_x: number; min_y: number; max_x: number; max_y: number };
    const entries = (): Entry[] => field(app.get_selection_preview_snapshot(), "entities")
      .map((entry: any) => entry instanceof Map ? Object.fromEntries(entry) : entry);
    try {
      const dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n0\nENDSEC\n0\nEOF\n";
      const snapshot = wasm.parse_dxf_bytes_rkyv(new TextEncoder().encode(dxf));
      app.load_geometry_rkyv(snapshot.bytes, "history.dxf");
      const original = entries()[0];
      const states = [app.get_geometry_info_contract()];
      const points = (x: number) => JSON.stringify([
        { x, y: 0 }, { x: x + 4, y: 0 }, { x: x + 4, y: 4 }, { x, y: 4 },
      ]);
      for (const draw of [
        () => app.execute_line_command(20, 0, 30, 0),
        () => app.execute_circle_command(40, 0, 2),
        () => app.execute_arc_command(50, 0, 2, 0, Math.PI / 2),
        () => app.execute_rectangle_command(60, 0, 64, 4),
        () => app.execute_polyline_command(points(70), false),
        () => app.execute_point_command(80, 0),
        () => app.execute_hatch_command(points(90), "SOLID", true),
      ]) {
        draw();
        states.push(app.get_geometry_info_contract());
      }
      const selected = field(app.select_entity_at_point(5, 0, "replace", 0.1), "entity");
      const movedOk = field(app.move_selection(5, 7), "success");
      const line = () => entries().find((entry) => entry.id === original.id);
      const history = [line()];
      const undone = app.undo(); history.push(line());
      const redone = app.redo(); history.push(line());
      const deletedOk = field(app.delete_selection(), "success");
      const afterDelete = { count: app.get_geometry_info_contract().entity_count, line: line() };
      const restored = app.undo(); history.push(line());
      return { states, original, selectedId: field(selected, "id"), movedOk, deletedOk,
        undone, redone, restored, history, afterDelete, finalCount: app.get_geometry_info_contract().entity_count };
    } finally {
      app.free();
    }
  });
  expect(result.states.map((state) => state.entity_count)).toEqual([1, 2, 3, 4, 5, 6, 7, 8]);
  expect(result.states.map((state) => state.bounds.max.x)).toEqual([10, 30, 42, 52, 64, 74, 80, 94]);
  expect(result.states.at(-1).bounds).toEqual({ min: { x: 0, y: -2 }, max: { x: 94, y: 4 } });
  expect(result.selectedId).toBe(result.original.id);
  expect([result.movedOk, result.undone, result.redone, result.deletedOk, result.restored]).toEqual([true, true, true, true, true]);
  const moved = { id: result.original.id, min_x: 5, min_y: 7, max_x: 15, max_y: 7 };
  expect(result.history).toEqual([moved, result.original, moved, moved]);
  expect(result.afterDelete).toEqual({ count: 7, line: undefined });
  expect(result.finalCount).toBe(8);
});
