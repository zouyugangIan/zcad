import { describe, expect, test } from "bun:test";
import { normalizeWasmValue } from "./wasm_value.js";

describe("normalizeWasmValue", () => {
  test("normalizes nested serde-wasm-bindgen Maps", () => {
    const input = new Map([
      ["entity_count", 26_343],
      ["text_metadata", new Map([["total_texts", 2_084]])],
      ["layers", [new Map([["name", "DIM"]])]],
    ]);

    expect(normalizeWasmValue(input)).toEqual({
      entity_count: 26_343,
      text_metadata: { total_texts: 2_084 },
      layers: [{ name: "DIM" }],
    });
  });

  test("preserves typed arrays used by worker payloads", () => {
    const bytes = new Uint8Array([1, 2, 3]);
    expect(normalizeWasmValue(bytes)).toBe(bytes);
  });
});
