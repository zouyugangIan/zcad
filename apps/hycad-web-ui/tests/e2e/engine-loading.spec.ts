import { expect, test } from "@playwright/test";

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
  let fail = true;
  await page.route("**/engine/pkg/**", async (route) => {
    const url = new URL(route.request().url());
    if (url.pathname.endsWith(".wasm.manifest.json")) {
      const response = await route.fetch();
      const manifest = await response.json();
      failedPart = new URL(manifest.chunks.at(-1).url, url).pathname;
      await route.fulfill({ response });
      return;
    }
    if (url.pathname.endsWith(".wasm.gz")) {
      requests.add(url.pathname);
      if (fail && url.pathname === failedPart) {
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
