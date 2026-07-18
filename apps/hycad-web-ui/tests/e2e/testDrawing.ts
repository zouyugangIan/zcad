import { expect, type Page } from "@playwright/test";

export function createDenseTextDxf(count = 80): string {
  const records = [
    "0", "SECTION", "2", "HEADER", "0", "ENDSEC",
    "0", "SECTION", "2", "ENTITIES",
  ];

  for (let index = 0; index < count; index += 1) {
    records.push(
      "0", "TEXT",
      "8", "0",
      "10", String((index % 10) * 20),
      "20", String(Math.floor(index / 10) * 12),
      "30", "0",
      "40", String(3 + (index % 4)),
      "1", `LABEL-${String(index + 1).padStart(3, "0")}`,
      "50", "0",
    );
  }

  records.push("0", "ENDSEC", "0", "EOF");
  return records.join("\r\n");
}

export async function waitForEngineReady(page: Page): Promise<void> {
  await expect(page.getByTestId("engine-status")).toContainText(
    "图形引擎已就绪",
    { timeout: 20_000 },
  );
}

export async function loadDxfFromMemory(
  page: Page,
  name: string,
  source: string,
): Promise<void> {
  const chooserPromise = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "打开 DXF" }).click();
  const chooser = await chooserPromise;
  await chooser.setFiles({
    name,
    mimeType: "application/dxf",
    buffer: Buffer.from(source, "utf8"),
  });
  await expect(page.getByTestId("engine-status")).toContainText(
    `${name} 已加载`,
    { timeout: 20_000 },
  );
}

export function parseTextRenderPair(value: string): {
  rendered: number;
  candidates: number;
} {
  const match = /^(\d+)\s*\/\s*(\d+)$/.exec(value.trim());
  if (!match) {
    throw new Error(`Invalid text render pair: ${value}`);
  }
  return { rendered: Number(match[1]), candidates: Number(match[2]) };
}
