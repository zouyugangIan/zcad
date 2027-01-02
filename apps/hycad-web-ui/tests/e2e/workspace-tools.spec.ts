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
        setView: (center, height) => commandUI.execute("view.set", {center, height}),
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
    // The command adapter schedules a frame even if the upload already finished rendering.
    await page.evaluate(() => (window as any).toolsAudit.setView([50,30],70));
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

const drawing = (page: Page) => page.evaluate(() => (window as any).toolsAudit.inspect());
const revision = (page: Page) => page.evaluate(() => Number((window as any).toolsAudit.app.drawing_revision()));

test.describe("drawing workflows", () => {
  test("Space submits drawing actions and dimension options but preserves dimension text", async ({page}) => {
    const input = page.locator("#command-input");
    for (const [name, dialog] of [["CLIPBOARD", "#cad-clipboard"], ["D", "#dimension-dialog"]]) {
      await input.fill(name);
      await input.press("Space");
      await expect(page.locator(dialog)).toBeVisible();
      await page.keyboard.press("Escape");
    }
    await command(page, "DLI", "10,0", "70,0");
    await input.fill("Text");
    await input.press("Space");
    await input.fill("Width");
    await input.press("Space");
    await expect(input).toHaveValue("Width ");
    await page.keyboard.insertText("<>");
    await input.press("Enter");
    await command(page, "40,12", "SELECTALL");
    await page.locator("#properties-button").click();
    await expect(page.locator("#properties-dialog [name=textOverride]")).toHaveValue("Width <>");
  });

  test("smart dimension finishes on right click and grip preview matches the snapped measurement", async ({page}) => {
    await command(page, "LINE", "0,0", "100,0", "");
    await page.locator("#fit-view-btn").click();
    const smart = page.locator("#smart-dimension");
    const canvas = page.locator("#event-overlay");
    const bounds = await canvas.boundingBox();
    await smart.click();
    await command(page, "10,0", "70,0");
    expect(await canvas.boundingBox()).toEqual(bounds);
    const location = await screen(page,40,12);
    await page.mouse.move(location.x,location.y);
    await expect(page.locator("#dimension-readout strong")).toHaveText("60");
    await command(page, "40,12");
    await page.mouse.click(location.x,location.y,{button:"right"});
    await expect(smart).toHaveAttribute("aria-pressed","false");
    await click(page,27,12);
    await expect(page.locator("#grip-layer [data-role=text]")).toHaveCount(1);
    const before = await revision(page);
    await click(page,70,0);
    const end = await screen(page,100,0);
    await page.mouse.move(end.x-4,end.y-3);
    await expect(page.locator("#grip-ghost")).toHaveClass(/snapped/);
    await expect(page.locator("#dimension-readout strong")).toHaveText("90");
    expect(await revision(page)).toBe(before);
    await page.mouse.click(end.x-4,end.y-3);
    await expect(page.locator("#dimension-readout")).toBeHidden();
    expect((await drawing(page)).entities[1].geometry.measurement).toBe(90);
    await page.locator("#undo-btn").click();
    expect((await drawing(page)).entities[1].geometry.measurement).toBe(60);
  });

  test("copy with a base point, paste across tabs, cut and undo independently", async ({page}) => {
    await command(page,"LINE","12,5","32,5","","SELECTALL");
    await page.keyboard.press("Control+Shift+c");
    await expect(page.locator("#command-prompt")).toContainText(/base point/i);
    await command(page,"12,5");
    await page.locator("#clipboard-button").click();
    const clip = page.locator("#cad-clipboard");
    await expect(clip.locator("[role=status]")).toContainText("1 on the drawing clipboard");
    await expect(clip.locator("[data-clip=pasteorig]")).toBeDisabled();
    await clip.locator("[data-close]").click();
    await command(page,"NEW");
    await expect(page.locator("#drawing-tabs [role=tab]")).toHaveCount(2);
    await page.keyboard.press("Control+v");
    await command(page,"100,40");
    expect((await drawing(page)).entities[0].geometry).toMatchObject({a:{x:100,y:40},b:{x:120,y:40}});
    await page.locator("#clipboard-button").click();
    await clip.locator("[data-clip=pasteorig]").click();
    expect((await drawing(page)).entities[1].geometry.a).toEqual({x:12,y:5,z:0});
    await page.locator("#undo-btn").click();
    expect((await drawing(page)).entities).toHaveLength(1);
    await command(page,"SELECTALL");
    await page.keyboard.press("Control+x");
    expect((await drawing(page)).entities).toHaveLength(0);
    await page.locator("#undo-btn").click();
    expect((await drawing(page)).entities).toHaveLength(1);
    await page.locator("#drawing-tabs [role=tab]").first().click();
    expect((await drawing(page)).entities[0].geometry.a).toEqual({x:12,y:5,z:0});
    await page.keyboard.press("Control+Shift+v");
    await command(page,"45,15");
    expect((await drawing(page)).entities[1].type).toBe("Block Reference");
  });

  test("find pages, literal Unicode snippets, confirmed replace across pages, single undo", async ({page}) => {
    await page.evaluate(() => {
      const {app} = (window as any).toolsAudit;
      for (let i=0;i<52;i++) app.execute_command("text",{at:[0,i*4], height:2,text:"İ 中文 ABC " + i});
      app.execute_command("layer.new",{name:"Labels",current:true});
      app.execute_command("text",{at:[0,-10],height:2,text:"abc abc"});
      app.execute_command("layer.set",{name:"Labels",locked:true});
    });
    const before = await revision(page);
    await page.keyboard.press("Control+f");
    const dialog = page.locator("#find-dialog");
    await dialog.locator("[name=needle]").fill("abc");
    await expect(page.locator("#find-status")).toContainText("54 match(es) in 53 object(s) · 2 locked");
    await expect(page.locator("#find-results mark")).toHaveCount(50);
    await expect(page.locator("#find-results mark").first()).toHaveText("ABC");
    await dialog.locator("[data-page='1']").click();
    await expect(page.locator("#find-results button")).toHaveCount(3);
    await page.locator("#find-results button").last().click();
    await expect(page.locator("#find-replace")).toBeDisabled();
    await dialog.locator("[name=replacement]").fill("门");
    await page.locator("#find-all").click();
    await expect(page.locator("#find-confirm")).toContainText("52 editable");
    expect(await revision(page)).toBe(before);
    await dialog.locator("[data-apply]").click();
    await expect(page.locator("#find-status")).toContainText("52 replacement(s) in 52 object(s)");
    await dialog.locator("[name=needle]").fill("门");
    await expect(page.locator("#find-results span").first()).toHaveText("İ 中文 门 0");
    await dialog.locator("[data-close]").click();
    await page.locator("#undo-btn").click();
    await command(page,"FIND");
    await expect(page.locator("#find-status")).toContainText("0 match");
    await dialog.locator("[name=needle]").fill("ABC");
    await dialog.locator("[name=matchCase]").check();
    await expect(page.locator("#find-status")).toContainText("52 match");
    await page.locator("#find-select").click();
    expect(await page.evaluate(() => (window as any).toolsAudit.app.clipboard_info().selected)).toBe(52);
  });

  test("layer isolation, creation, rename and selective state restore keep later changes", async ({page}) => {
    await command(page,"LA");
    const dialog = page.locator("#manage-layers");
    const edit = dialog.locator("#layer-edit");
    const state = dialog.locator("#layer-states");
    const layer = edit.locator("[name=layer]");
    await dialog.locator("#new-layer").click();
    await edit.locator("[name=layerName]").fill("Steel's 柱");
    await edit.locator("[name=color]").fill("Red");
    await edit.locator("[type=submit]").click();
    await expect(layer).toHaveValue("Steel's 柱");
    await state.locator("[name=stateName]").fill("Plan");
    await state.locator("[type=submit]").click();
    await expect(state.locator("[name=state]")).toHaveValue("Plan");
    await edit.locator("[name=layerName]").fill("Steel A");
    await edit.locator("[name=color]").fill("Blue");
    await edit.locator("[name=locked]").check();
    await edit.locator("[name=on]").uncheck();
    await edit.locator("[type=submit]").click();
    await state.locator("[value=appearance]").uncheck();
    await state.locator("[value=lock]").uncheck();
    await state.locator("#restore-state").click();
    await expect(edit.locator("[name=on]")).toBeChecked();
    await expect(edit.locator("[name=locked]")).toBeChecked();
    await expect(edit.locator("[name=color]")).toHaveValue(/blue/i);
    await edit.locator("#isolate-layer").click();
    await expect(dialog).toBeHidden();
    await expect(page.locator("#layer-unisolate")).toBeEnabled();
    await command(page,"LAYER");
    await dialog.locator("#new-layer").click();
    await edit.locator("[name=layerName]").fill("Survey");
    await edit.locator("[type=submit]").click();
    await dialog.locator("[data-close]").click();
    await page.locator("#toggle-panel-btn").click();
    await page.locator("#layer-unisolate").click();
    await expect(page.locator('[data-layer-name=Survey]')).toBeVisible();
    await expect(page.locator('[data-layer-name="0"]')).toHaveClass(/current-layer/);
    await expect(page.locator('[data-layer-name="Steel A"] [title=Locked]')).toBeVisible();
    await page.locator("#undo-btn").click();
    await expect(page.locator("#layer-unisolate")).toBeEnabled();
  });

  test("drafting toggles during a line, endpoint cursor and grip use the same target", async ({page}) => {
    await command(page,"LINE","0,0","100,0","","DS");
    const dialog = page.locator("#drafting-dialog");
    await dialog.locator("[name=enabled]").check();
    await dialog.locator("#snap-none").click();
    await dialog.getByText("Endpoint",{exact:true}).locator("input").check();
    await dialog.locator("[name=snap]").uncheck();
    await dialog.locator("[name=aperture]").fill("16");
    await dialog.locator("[name=direction]").selectOption("ortho");
    await dialog.locator("[type=submit]").click();
    await expect(dialog).toBeHidden();
    await expect(page.locator("[data-draft=ortho]")).toHaveAttribute("aria-pressed","true");
    await page.locator("#fit-view-btn").click();
    await command(page,"LINE","20,7");
    await page.keyboard.press("F10");
    await expect(page.locator("[data-draft=ortho]")).toHaveAttribute("aria-pressed","false");
    await expect(page.locator("[data-draft=polar]")).toHaveAttribute("aria-pressed","true");
    await page.keyboard.press("F10");
    const endpoint = await screen(page,100,0);
    await page.mouse.move(endpoint.x-5,endpoint.y-4);
    await expect(page.locator("#snap-type-display")).toHaveText("Endpoint");
    await page.mouse.click(endpoint.x-5,endpoint.y-4);
    await command(page,"");
    expect((await drawing(page)).entities[1].geometry.b).toEqual({x:100,y:0,z:0});
    await click(page,60,3.5);
    await expect(page.locator("#grip-layer i")).toHaveCount(3);
    await click(page,20,7);
    const start = await screen(page,0,0);
    await page.mouse.move(start.x+4,start.y+3);
    await expect(page.locator("#grip-ghost")).toHaveClass(/snapped/);
    await page.mouse.click(start.x+4,start.y+3);
    expect((await drawing(page)).entities[1].geometry.a).toEqual({x:0,y:0,z:0});
  });

  test("model plot validates scale, picks a real canvas window and downloads its PDF", async ({page}) => {
    await command(page,"LINE","0,0","1000,0","");
    await page.locator("#fit-view-btn").click();
    const before = await revision(page);
    await page.keyboard.press("Control+p");
    const dialog = page.locator("#plot-preview");
    const download = dialog.locator("[value=download]");
    await expect(dialog.locator("img")).toBeVisible();
    await dialog.locator("[name=scale]").selectOption("1");
    await expect(download).toBeDisabled();
    await expect(dialog.locator("img")).toBeHidden();
    await dialog.locator("[name=scale]").selectOption("50");
    await expect(dialog.locator("p")).toContainText("1 mm = 50 drawing units");
    await dialog.locator("[name=area]").selectOption("window");
    await expect(download).toBeDisabled();
    await page.locator("#plot-pick").click();
    const a = await screen(page,250,-40);
    const b = await screen(page,750,40);
    await page.mouse.move(a.x,a.y);
    await page.mouse.down();
    await page.mouse.move(b.x,b.y,{steps:4});
    await page.mouse.up();
    await expect(download).toBeEnabled();
    const pdf = page.waitForEvent("download");
    await download.click();
    const bytes = await (await pdf).createReadStream();
    let payload = "";
    for await (const chunk of bytes) payload += chunk.toString("latin1");
    expect(payload).toContain("841.889764 595.275591");
    const stroke = /([\d.]+) [\d.]+ m\s+([\d.]+) [\d.]+ l/.exec(payload)!;
    expect(Number(stroke[2])-Number(stroke[1])).toBeCloseTo(10,1);
    expect(await revision(page)).toBe(before);
  });
});

test("geometry cleanup reviews a gap in the drawing and restores the original view", async ({page}) => {
  await command(page,"LINE","0,0","9.95,0","","LINE","10,0","20,0","");
  await page.locator("#fit-view-btn").click();
  const view = () => page.evaluate(() => {
    const {app,norm} = (window as any).toolsAudit;
    return norm(app.execute_command("view.get",{})).result;
  });
  const before = await view();
  const rev = await revision(page);
  await page.locator("#review-button").click();
  await page.locator("#cleanup-button").click();
  await expect(page.locator("#cleanup-list button")).toHaveCount(1);
  await expect(page.locator("#cleanup-list button")).toContainText("Gap");
  await page.locator("#cleanup-choice").selectOption({label:"Meet halfway"});
  await expect(page.locator("#cleanup-overlay circle.after")).toHaveCount(2);
  expect((await view()).height).toBeLessThan(before.height);
  expect(await revision(page)).toBe(rev);
  await page.keyboard.press("Escape");
  await expect(page.locator("#cleanup-dialog")).toBeHidden();
  await expect.poll(view).toEqual(before);
  await command(page,"GEOMETRYCLEANUPOPEN");
  await page.locator("#cleanup-list input").check();
  await page.locator("#cleanup-choice").selectOption({label:"Meet halfway"});
  await page.locator("#cleanup-apply").click();
  await expect(page.locator("#cleanup-status")).toContainText("1 repaired");
  await expect(page.locator("#cleanup-list button")).toHaveCount(0);
  await page.locator("#cleanup-dialog [data-close]").click();
  expect((await drawing(page)).entities.map((e:any) => [e.geometry.a.x,e.geometry.b.x])).toEqual([[0,9.975],[9.975,20]]);
  await page.locator("#undo-btn").click();
  expect((await drawing(page)).entities.map((e:any) => [e.geometry.a.x,e.geometry.b.x])).toEqual([[0,9.95],[10,20]]);
});

test("WebGL range updates preserve later layers after compacting a hidden layer", async ({page}) => {
  const lines = Array.from({length: 24600}, (_, i) => {
    const y = i === 128 ? 10 : i === 16386 ? 30 : i === 24599 ? 50 : 1000+i;
    return `0\nLINE\n8\n${i < 9000 ? "A":"B"}\n62\n3\n10\n0\n20\n${y}\n11\n100\n21\n${y}\n`;
  });
  await openDxf(page,"visibility.dxf","0\nSECTION\n2\nENTITIES\n"+lines.join("")+"0\nENDSEC\n0\nEOF\n");
  await page.evaluate(() => (window as any).toolsAudit.setView([50,30],70));
  const stats = () => page.evaluate(() => {
    const {app,norm} = (window as any).toolsAudit;
    return norm(app.get_render_stats()).submission;
  });
  const points = [[35,10],[35,30],[35,50],[35,40]];
  const all = await ink(page,points);
  expect(all.map(p=>p[1]>100)).toEqual([true,true,true,false]);
  expect((await stats()).submitted).toBeLessThan(512);
  await page.evaluate(() => {
    const {app} = (window as any).toolsAudit;
    app.execute_command("layer.set",{name:"A",on:false});
    app.invalidate();
    app.render();
  });
  const hidden = await ink(page,points);
  expect(hidden.map(p=>p[1]>100)).toEqual([false,true,true,false]);
  await click(page,35,50);
  const highlighted = await ink(page,points);
  expect(highlighted[1]).toEqual(hidden[1]);
  expect(highlighted[2]).not.toEqual(hidden[2]);
  await command(page,"MOVE","0,0","0,-10");
  expect((await ink(page,points)).map(p=>Math.max(...p)>100)).toEqual([false,true,false,true]);
  await page.locator("#undo-btn").click();
  expect((await ink(page,points)).map(p=>Math.max(...p)>100)).toEqual([false,true,true,false]);
});
