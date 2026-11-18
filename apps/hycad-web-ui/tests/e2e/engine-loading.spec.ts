import { expect, test } from "@playwright/test";
import { createDenseTextDxf } from "./testDrawing";

test("engine retries a failed part, starts, and reloads entirely from cached parts", async ({ page }) => {
  const requests = new Map<string, number>();
  let rawRequests = 0;
  await page.route("**/engine/pkg/**", async (route) => {
    const url = new URL(route.request().url());
    if (url.pathname.endsWith("_bg.wasm")) rawRequests += 1;
    if (url.pathname.endsWith(".wasm.gz")) {
      const count = (requests.get(url.pathname) || 0) + 1;
      requests.set(url.pathname, count);
      if (url.pathname.endsWith("/0000.wasm.gz") && count === 1) {
        await route.fulfill({ status: 503, body: "temporary download failure" });
        return;
      }
    }
    await route.continue();
  });
  await page.goto("/");
  await expect(page.locator("#loading-overlay")).toBeHidden({ timeout: 20_000 });
  expect(rawRequests).toBe(0);
  expect(requests.size).toBeGreaterThan(1);
  expect([...requests.entries()].find(([url]) => url.endsWith("/0000.wasm.gz"))?.[1]).toBe(2);
  await page.locator('.ribbon-btn[data-cmd="L"]').click();
  for (const point of ["0,0", "100,0", ""]) {
    await page.locator("#command-input").fill(point);
    await page.locator("#command-input").press("Enter");
  }
  await expect(page.locator("#undo-btn")).toBeEnabled();

  requests.clear();
  await page.reload();
  await expect(page.locator("#loading-overlay")).toBeHidden({ timeout: 20_000 });
  expect(requests.size).toBe(0);
  expect(rawRequests).toBe(0);
});

test("a failed engine download offers retry and preserves completed parts", async ({ page }) => {
  const requests = new Set<string>();
  let failedPart: string | undefined;
  let recoveryPart: string | undefined;
  let fail = true;
  await page.route("**/engine/pkg/**", async (route) => {
    const url = new URL(route.request().url());
    if (fail && url.pathname.endsWith("_bg.wasm")) {
      await route.fulfill({ status: 503, body: "full engine temporarily unavailable" });
      return;
    }
    if (url.pathname.endsWith(".wasm.manifest.json")) {
      const response = await route.fetch();
      const manifest = await response.json();
      failedPart = new URL(manifest.chunks.at(-1).url, url).pathname;
      recoveryPart = new URL(manifest.chunks.at(-1).recovery_url, url).pathname;
      await route.fulfill({ response });
      return;
    }
    if (url.pathname.endsWith(".wasm.gz")) {
      requests.add(url.pathname);
      if (fail && (url.pathname === failedPart || url.pathname === recoveryPart)) {
        await route.fulfill({ status: 503, body: "download interrupted" });
        return;
      }
    }
    await route.continue();
  });
  await page.goto("/");
  await expect(page.locator("#retry-engine-btn")).toBeVisible({ timeout: 20_000 });
  const cachedParts = await page.evaluate(async () => {
    let count = 0;
    for (const name of await caches.keys()) {
      count += (await (await caches.open(name)).keys()).filter((request) => request.url.includes("/chunks/")).length;
    }
    return count;
  });
  expect(cachedParts).toBeGreaterThan(0);
  const initialRequests = requests.size;
  requests.clear();
  fail = false;
  await page.locator("#retry-engine-btn").click();
  await expect(page.locator("#loading-overlay")).toBeHidden({ timeout: 20_000 });
  expect(requests.has(failedPart!)).toBe(true);
  expect(requests.size).toBeLessThan(initialRequests);
  await expect(page.locator("#command-input")).toBeVisible();
});

test("the workspace repairs chunk six from its backup when its original URL repeatedly fails", async ({ page }) => {
  const attempts: (string | null)[] = [];
  let recoveryRequests = 0;
  let rawRequests = 0;
  await page.route("**/engine/pkg/**", async (route) => {
    const url = new URL(route.request().url());
    if (url.pathname.endsWith("/0005.wasm.gz")) {
      if (url.pathname.includes("/recovery/")) {
        recoveryRequests++;
      } else {
        attempts.push(url.searchParams.get("hycad_retry"));
        await route.fulfill({ status: 503 });
        return;
      }
    }
    if (url.pathname.endsWith("_bg.wasm")) rawRequests++;
    await route.continue();
  });
  await page.goto("/");
  await expect(page.locator("#loading-overlay")).toBeHidden({ timeout: 25_000 });
  await expect(page.locator("#open-file-btn")).toBeEnabled();
  expect(attempts).toEqual([null, "1"]);
  expect(recoveryRequests).toBe(1);
  expect(rawRequests).toBe(0);
});

test("the workspace opens a Chinese drawing while its font downloads and redraws after registration", async ({ page }) => {
  let releaseFont!: () => void;
  const fontGate = new Promise<void>((resolve) => { releaseFont = resolve; });
  await page.route("**/engine/pkg/fonts/**/*.otf*", async (route) => {
    await fontGate;
    await route.continue();
  });
  await page.route("**/workspace/index.html*", async (route) => {
    const response = await route.fetch();
    const html = await response.text();
    const marker = "app = create_cloud_app();";
    expect(html).toContain(marker);
    await route.fulfill({ response, body: html.replace(marker, `${marker}
      window.fontLoadingTest = () => normalizeWasmValue(app.get_text_cache_stats());`) });
  });
  const fontStats = () => page.evaluate(() => (window as any).fontLoadingTest());

  try {
    const fontRequest = page.waitForRequest(/\/engine\/pkg\/fonts\/.*\.otf$/);
    await page.goto("/");
    await expect(page.locator("#open-file-btn")).toBeEnabled({ timeout: 20_000 });
    await fontRequest;
    await expect(page.locator("#loading-overlay")).toBeHidden();
    expect((await fontStats()).font_probe.missing_primary).toEqual(["Noto Sans SC"]);

    const drawing = createDenseTextDxf(6)
      .replace("HEADER\r\n", "HEADER\r\n9\r\n$ACADVER\r\n1\r\nAC1027\r\n")
      .replace(/LABEL-\d+/g, "中文标注");
    await page.locator("#file-input").setInputFiles({ name: "cjk.dxf", mimeType: "application/dxf", buffer: Buffer.from(drawing) });
    await expect(page.locator("#status-text")).toContainText("cjk.dxf loaded:");
    await expect.poll(async () => (await fontStats()).glyph_miss_samples.map(({ character }: { character: string }) => character))
      .toContain("中");
  } finally {
    releaseFont();
  }

  await expect.poll(async () => (await fontStats()).font_probe.ready).toBe(true);
  await expect.poll(async () => (await fontStats()).prepare_calls).toBeGreaterThan(0);
  expect((await fontStats()).glyph_miss_samples).toEqual([]);
});
