import { readFileSync } from "node:fs";
import path from "node:path";
import { expect, test, type Page } from "@playwright/test";

const fixture = readFileSync(path.resolve(
  __dirname, "../../../../hycad-dwg/tests/fixtures/dimassoc-perpendicular.dwg",
));
const dxf = path.resolve(__dirname, "../../../../hycad-parser/test_files/color_test.dxf");
const drawingName = "dimassoc-perpendicular.DWG";
const drawing = { name: drawingName, mimeType: "application/octet-stream", buffer: fixture };
const workerUrl = "**/workspace/parse_worker.js";

async function openWorkspace(page: Page) {
  await page.route("**/workspace/index.html*", async (route) => {
    const response = await route.fetch();
    const html = await response.text();
    const marker = "app = create_cloud_app();";
    expect(html).toContain(marker);
    await route.fulfill({ response, body: html.replace(marker, `${marker}
      window.dwgOpenTest = {
        entities: () => normalizeWasmValue(app.execute_command("drawing.inspect", {})).result.entities,
        lines: () => normalizeWasmValue(app.get_render_stats()).batch.lines,
        prompt: () => app.get_command_state().prompt,
      };`) });
  });
  await page.goto("/");
  await expect(page.locator("#loading-overlay")).toBeHidden({ timeout: 25_000 });
  await expect(page.locator("#open-file-btn")).toBeEnabled({ timeout: 25_000 });
}

async function enter(page: Page, ...values: string[]) {
  const input = page.locator("#command-input");
  for (const value of values) {
    await input.fill(value);
    await input.press("Enter");
  }
}

test("opens an AutoCAD DWG through the real chooser, renders, edits and downloads a DXF copy", async ({ page }) => {
  const requests: { path: string; method: string; body: string | null }[] = [];
  page.context().on("request", (request) => {
    requests.push({ path: new URL(request.url()).pathname, method: request.method(), body: request.postData() });
  });
  await openWorkspace(page);
  await page.locator("#file-input").setInputFiles(dxf);
  await expect(page.locator("#status-text")).toContainText("color_test.dxf loaded:");
  expect(requests.some(({ path }) => path.includes("/engine/dwg/"))).toBe(false);
  requests.length = 0;

  const chooser = page.waitForEvent("filechooser");
  await page.locator("#open-file-btn").click();
  await expect(page.locator("#file-input")).toHaveAttribute("accept", /\.dwg/);
  await (await chooser).setFiles(drawing);
  await expect(page.locator("#status-text")).toContainText("DWG AC1027", { timeout: 20_000 });
  await expect(page.locator("#loading-overlay")).toBeHidden();
  await expect.poll(() => page.evaluate(() => (window as any).dwgOpenTest.lines())).toBeGreaterThan(0);
  expect(requests.some(({ path }) => path.endsWith("/hycad_dwg_bg.wasm"))).toBe(true);
  expect(requests.some(({ path }) => path.includes("hycad_app_cloud_bg.wasm"))).toBe(false);
  expect(requests.every(({ method, body }) => (method === "GET" || method === "HEAD") && body === null)).toBe(true);

  const entities = () => page.evaluate(() => (window as any).dwgOpenTest.entities());
  expect(await entities()).toEqual(expect.arrayContaining([
    expect.objectContaining({ type: "Line", geometry: expect.objectContaining({ b: expect.objectContaining({ x: 100, y: 80 }) }) }),
    expect.objectContaining({ type: "Dimension" }),
  ]));
  await page.locator("#drawing-open-report-button").click();
  await expect(page.getByRole("dialog")).toContainText(`${drawingName} · AC1027`);
  await expect(page.locator("#drawing-open-report-details li").first()).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();

  const count = (await entities()).length;
  await enter(page, "LINE", "10,10", "25,25", "");
  expect(await entities()).toHaveLength(count + 1);
  await page.evaluate(() => Object.defineProperty(window, "showSaveFilePicker", { value: undefined }));
  const download = page.waitForEvent("download");
  await page.locator("#save-btn").click();
  expect((await download).suggestedFilename()).toBe("dimassoc-perpendicular.dxf");
});

test("bad and cancelled DWG opens preserve the drawing and active command, then allow retry by drop", async ({ page, context }) => {
  await openWorkspace(page);
  const input = page.locator("#file-input");
  await input.setInputFiles(dxf);
  await expect(page.locator("#status-text")).toContainText("color_test.dxf loaded:");
  await enter(page, "LINE");
  await expect(page.locator("#command-prompt")).toContainText("Specify first point");

  await input.setInputFiles({ ...drawing, name: "truncated.dwg", buffer: fixture.subarray(0, 64) });
  await expect(page.locator("#status-text")).toContainText("Failed to open truncated.dwg:");
  await expect(page.locator("#command-prompt")).toContainText("Specify first point");
  await expect(page.locator("#layer-list")).toContainText("RED_LAYER");

  let markWorkerStarted: () => void = () => {};
  const workerStarted = new Promise<void>((resolve) => { markWorkerStarted = resolve; });
  await context.route(workerUrl, async (route) => {
    await route.fulfill({ contentType: "text/javascript", body: "self.onmessage = () => {};" });
    markWorkerStarted();
  });
  await input.setInputFiles(drawing);
  await workerStarted;
  await expect(page.locator("#cancel-file-open")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator("#status-text")).toContainText("cancelled");
  await expect(page.locator("#command-prompt")).toContainText("Specify first point");
  await expect(page.locator("#save-btn")).toBeEnabled();
  await context.unroute(workerUrl);

  await page.evaluate(({ bytes, name }) => {
    const dataTransfer = new DataTransfer();
    dataTransfer.items.add(new File([new Uint8Array(bytes)], name));
    window.dispatchEvent(new DragEvent("drop", { dataTransfer, cancelable: true }));
  }, { bytes: [...fixture], name: drawingName });
  await expect(page.locator("#status-text")).toContainText("DWG AC1027", { timeout: 20_000 });
});

test("uses the Tauri picker contract and shared DWG worker", async ({ page }) => {
  await page.addInitScript(({ bytes, name }) => {
    const calls: { command: string; args: unknown }[] = [];
    (window as any).dwgIpcCalls = calls;
    (window as any).__TAURI_INTERNALS__ = {
      async invoke(command: string, args: unknown, options?: { headers: { "x-dxf-ticket": string } }) {
        if (command === "choose_dxf") return [7, "副本.dxf"];
        if (command === "release_dxf") return;
        if (command === "write_dxf") {
          (window as any).savedDxf = [options!.headers["x-dxf-ticket"], new TextDecoder().decode(args as Uint8Array).includes("DIMENSION")];
          return;
        }
        calls.push({ command, args });
        if (command === "plugin:dialog|open") return `/drawings/${name}`;
        if (command === "plugin:fs|stat") return { size: bytes.length };
        if (command === "plugin:fs|read_file") return new Uint8Array(bytes);
        throw new Error(`Unexpected desktop command ${command}`);
      },
    };
  }, { bytes: [...fixture], name: drawingName });

  await openWorkspace(page);
  await page.locator("#open-file-btn").click();
  await expect(page.locator("#status-text")).toContainText("DWG AC1027", { timeout: 20_000 });
  expect(await page.evaluate(() => (window as any).dwgIpcCalls)).toEqual([
    { command: "plugin:dialog|open", args: { options: {
      multiple: true, directory: false, filters: [{ name: "CAD drawings", extensions: ["dwg", "dxf"] }],
    } } },
    { command: "plugin:fs|stat", args: { path: `/drawings/${drawingName}` } },
    { command: "plugin:fs|read_file", args: { path: `/drawings/${drawingName}` } },
  ]);
  await page.locator("#save-btn").click();
  await expect(page.locator("#status-text")).toContainText("Saved: 副本.dxf");
  expect(await page.evaluate(() => (window as any).savedDxf)).toEqual(["7", true]);
});
