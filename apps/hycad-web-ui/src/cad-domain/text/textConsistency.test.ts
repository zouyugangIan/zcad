import { describe, expect, it } from "vitest";

import {
  buildCssFontFamily,
  compareTextExportParity,
  normalizeTextForExport,
  resolveFontChain
} from "./textConsistency";

describe("text consistency", () => {
  it("builds deterministic font fallback chain", () => {
    const chain = resolveFontChain("Source Han Sans SC", ["Noto Sans CJK SC", "Inter"]);
    expect(chain[0]).toBe("Source Han Sans SC");
    expect(chain).toContain("Noto Sans Symbols 2");
  });

  it("builds css font-family string", () => {
    const css = buildCssFontFamily("Noto Sans CJK SC", ["Inter"]);
    expect(css).toContain('"Noto Sans CJK SC"');
    expect(css).toContain("Inter");
  });

  it("normalizes and compares export parity", () => {
    const normalized = normalizeTextForExport("A\r\nB\tC   ");
    expect(normalized).toBe("A\nB C");

    const parity = compareTextExportParity("A\r\nB", "A\nB");
    expect(parity.equal).toBe(true);
  });
});
