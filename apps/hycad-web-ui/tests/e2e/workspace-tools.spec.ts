import { expect, test, type Page } from "@playwright/test";

// Observe the real engine and screen transform without a product debug API.
test.beforeEach(async ({ page }) => {
  await page.route("**/workspace/index.html*", async route => {
    const response = await route.fetch();
    const marker = "app = create_cloud_app();";
    const html = await response.text();
    expect(html).toContain(marker);
    await route.fulfill({ response, body: html.replace(marker, marker + `
      window.toolsAudit = { app, norm: normalizeWasmValue,
        screen: (x, y) => normalizeWasmValue(world_to_screen(app, x, y)),
        inspect: () => normalizeWasmValue(app.execute_command("drawing.inspect", {})).result
      };`) });
  });
  await page.goto("/workspace/index.html?backend=gl");
  await expect(page.locator("#loading-overlay")).toBeHidden({timeout: 30000});
  await page.locator("#collapse-panel-btn").click();
});

async function command(page: Page, ...values: string[]) {
  const input = page.locator("#command-input");
  for (const value of values) {
    await input.fill(value);
    await input.press("Enter");
  }
}

async function openDxf(page: Page, filename: string, contents: string) {
  await page.locator("#file-input").setInputFiles({
    name: filename, mimeType: "application/dxf", buffer: Buffer.from(contents),
  });
  await expect(page.locator("#loading-overlay")).toBeHidden();
  await expect(page.locator("#status-text")).toContainText(filename + " loaded:", { timeout: 15000 });
}

async function screen(page: Page, x: number, y: number) {
  return page.evaluate(([x, y]) => {
    const c = document.querySelector<HTMLCanvasElement>("#cad-canvas")!;
    const r = c.getBoundingClientRect();
    const p = (window as any).toolsAudit.screen(x, y);
    return { x: r.left + p.x * r.width / c.width, y: r.top + p.y * r.height / c.height };
  }, [x,y]);
}

async function click(page: Page, x: number, y: number, count = 1) {
  const p = await screen(page,x,y);
  await page.mouse.click(p.x,p.y,{clickCount: count});
}

async function ink(page: Page, points: number[][]) {
  await page.mouse.move(1, 1);
  await page.waitForFunction(() => !(window as any).toolsAudit.app.needs_render());
  const png = await page.locator("#cad-canvas").screenshot({ animations: "disabled" });
  return page.evaluate(async ({ points, data }) => {
    const bytes = Uint8Array.from(atob(data), ch => ch.charCodeAt(0));
    const raster = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const canvas = document.querySelector<HTMLCanvasElement>("#cad-canvas")!;
    const ctx = new OffscreenCanvas(raster.width, raster.height).getContext("2d")!;
    ctx.drawImage(raster, 0, 0);
    return points.map(([x,y]) => {
      const p = (window as any).toolsAudit.screen(x,y);
      const rgba = ctx.getImageData(Math.round(p.x * raster.width / canvas.width)-2,
        Math.round(p.y * raster.height / canvas.height)-2, 5, 5).data;
      return [0, 1, 2].map(k => Math.max(...rgba.filter((_, i) => i % 4 === k)));
    });
  }, { data: png.toString("base64"), points });
}

test("WebGL line stream preserves first, second batch and partial final row across tabs", async ({page}) => {
  const drawing = (offset: number) => {
    const lines = Array.from({length: 9241}, (_, i) => {
      const y = offset + (i === 0 ? 10 : i === 8192 ? 30 : i === 9240 ? 50 : 1000 + i);
      return `0\nLINE\n8\n0\n62\n3\n10\n0\n20\n${y}\n11\n100\n21\n${y}\n`;
    });
    return "0\nSECTION\n2\nENTITIES\n" + lines.join("") + "0\nENDSEC\n0\nEOF\n";
  };
  for (const offset of [0, 5]) {
    await openDxf(page, `stream-${offset}.dxf`, drawing(offset));
    await page.evaluate(() => (window as any).toolsAudit.app.execute_command("view.set", {center:[50,30],height:70}));
    const points = [10, 30, 50].map(y => [35, y + offset]);
    const samples = await ink(page, [...points, [35, 25], [35, offset === 0 ? 15 : 10]]);
    expect(samples.map(([,g]) => g > 110)).toEqual([true,true,true,false,false]);
    await click(page, 35, 50 + offset);
    const selected = await ink(page, points);
    expect(selected[2]).not.toEqual(samples[2]);
    expect(selected[0]).toEqual(samples[0]);
    await page.keyboard.press("Escape");
  }
});

test("cancelling during real upload keeps the old history and stops the file queue", async ({page}) => {
  await command(page, "LINE", "0,0", "80,0", "", "LINE");
  await page.evaluate(() => {
    const {app} = (window as any).toolsAudit;
    const step = app.prepare_tab_batch.bind(app);
    app.prepare_tab_batch = (...args: any[]) => {
      const done = step(...args);
      if (args[0].progress()[0] === "upload" && args[0].progress()[1] > 0) document.getElementById("cancel-file-open")!.click();
      return done;
    };
  });
  const source = "0\nSECTION\n2\nENTITIES\n" + "0\nLINE\n10\n0\n20\n0\n11\n10\n21\n5\n".repeat(17001) + "0\nENDSEC\n0\nEOF\n";
  await page.locator("#file-input").setInputFiles(["first.dxf", "next.dxf"].map(name =>
    ({name, mimeType: "application/dxf", buffer: Buffer.from(source)})));
  await expect(page.locator("#status-text")).toContainText("first.dxf cancelled");
  await expect(page.locator("#command-prompt")).toContainText("Specify first point");
  await expect(page.locator("#drawing-tabs [role=tab]")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(page.locator("#undo-btn")).toBeEnabled();
  await page.locator("#undo-btn").click();
  expect(await page.evaluate(() => (window as any).toolsAudit.inspect().entities.length)).toBe(0);
});

test("automatic recovery survives a reload, stays dirty and retires only after a confirmed save", async ({page}) => {
  await command(page, "LINE","1,2","23,4","");
  await expect(page.locator("#recovery-button span")).toHaveText("1", {timeout: 8000});
  await expect(page.locator(".drawing-tab.dirty")).toHaveCount(1);
  await page.reload();
  await expect(page.locator("#loading-overlay")).toBeHidden({timeout: 30000});
  await command(page, "DRAWINGRECOVERY");
  const recovery = page.locator("#drawing-recovery");
  await expect(recovery).toBeVisible();
  await expect(recovery.locator("li")).toHaveCount(1);
  await recovery.getByText("Open copy").click();
  await expect(page.locator("#drawing-tabs .dirty")).toContainText("drawing - recovered.dxf");
  expect(await page.evaluate(() => (window as any).toolsAudit.inspect().entities.length)).toBe(1);
  await page.evaluate(() => {
    (window as any).showSaveFilePicker = async () => { throw new DOMException("cancelled", "AbortError"); };
  });
  await page.locator("#save-btn").click();
  await expect(page.locator("#status-text")).toContainText("cancelled");
  await expect(page.locator("#recovery-button span")).toHaveText("1");
  await page.evaluate(() => {
    (window as any).showSaveFilePicker = async () => ({
      name: "checked.dxf", createWritable: async () => ({ write() {}, close() {} }),
    });
  });
  await page.locator("#save-btn").click();
  await expect(page.locator("#drawing-tabs .dirty")).toHaveCount(0);
  await expect(page.locator("#recovery-button span")).toBeEmpty();
});

test("same-named drafts do not replace each other and disabling recovery stops automatic writes", async ({page}) => {
  await command(page, "LINE","0,0","10,10","", "NEW", "CIRCLE", "0,0","4");
  await page.locator("#recovery-button").click();
  const panel = page.locator("#drawing-recovery");
  await panel.locator("#recovery-now").click();
  await expect(panel.locator("li")).toHaveCount(2);
  await panel.locator("#recovery-enabled").uncheck();
  await panel.getByText("Close").click();
  await command(page,"NEW","LINE","1,1","2,2","","NEW");
  await page.locator("#recovery-button").click();
  await expect(panel.locator("li")).toHaveCount(2);
  await expect(panel.locator("#recovery-enabled")).not.toBeChecked();
});

test("viewport edit uses the model and leaves the paper view available", async ({page}) => {
  await command(page, "LINE", "0,0", "100,0", "");
  await page.locator("#drawing-space").selectOption("Layout1");
  const picker = page.locator("#viewport-picker");
  await picker.selectOption("+");
  await expect(picker.locator("option")).toHaveCount(3);
  await picker.selectOption({index:1});
  await expect(page.locator("#viewport-lock")).toBeVisible();
  await page.locator("#viewport-scale").selectOption("0.5");
  await page.locator("#viewport-lock").click();
  await expect(page.locator("#viewport-scale")).toBeDisabled();
  await command(page, "CIRCLE","50,0","5","PS");
  await expect(picker).toHaveValue("");
  const center = await page.evaluate(() => (window as any).toolsAudit.app.drawing_spaces().viewports.views[0].center);
  await click(page, center[0], center[1], 2);
  await expect(picker).not.toHaveValue("");
  await click(page, 25,0);
  expect(await page.evaluate(() => (window as any).toolsAudit.norm((window as any).toolsAudit.app.get_selection()).count)).toBe(1);
  await command(page,"PS");
  await page.locator("#drawing-space").selectOption("Model");
  expect(await page.evaluate(() => (window as any).toolsAudit.inspect().entities.length)).toBe(2);
});

test("Quick Select previews without selecting, Properties batches a change, grips edit a selected line", async ({page}) => {
  await command(page, "LINE","0,0","60,0","", "LINE","0,10","100,10","", "CIRCLE","40,20","2");
  await page.locator("#fit-view-btn").click();
  await page.locator("#quick-select-button").click();
  const quick = page.locator("#quick-select-dialog");
  await quick.locator("[name=kind]").selectOption({label:"Line (2)"});
  await expect(page.locator("#quick-match-count")).toContainText("2 of 3");
  await expect(page.locator("#grip-layer i")).toHaveCount(0);
  await quick.getByText("Select objects").click();
  await expect(page.locator("#grip-layer i")).toHaveCount(6);
  await page.locator("#properties-button").click();
  const props = page.locator("#properties-dialog");
  await props.locator("[name=color]").fill("Red");
  await props.getByRole("button", {name:"Apply"}).click();
  await expect(props).toBeHidden();
  const read = () => page.evaluate(() => (window as any).toolsAudit.norm((window as any).toolsAudit.app.execute_command("properties",{})).result.objects);
  expect((await read()).map((o:any)=>o.color)).toEqual(["Red","Red"]);
  await page.locator("#undo-btn").click();
  expect((await read()).map((o:any)=>o.color)).toEqual(["ByLayer","ByLayer"]);
  await command(page,"QS");
  await quick.locator("[name=kind]").selectOption({label:"Line (2)"});
  await quick.locator("[name=property]").selectOption("length");
  await quick.locator("[name=operator]").selectOption("<");
  await quick.locator("[name=value]").fill("80");
  await expect(page.locator("#quick-match-count")).toContainText("1 of 3");
  await quick.getByText("Select objects").click();
  await expect(page.locator("#grip-layer i")).toHaveCount(3);
  await click(page,60,0);
  await click(page,75,0);
  expect((await read())[0].length).toBeCloseTo(75,0);
  await page.locator("#undo-btn").click();
  expect((await read())[0].length).toBeCloseTo(60);
});
