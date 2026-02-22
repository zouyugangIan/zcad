import { describe, expect, test } from "vitest";
import {
  decodeBuildEnvelope,
  decodeCommandResult,
  decodePoint,
  decodeSelection,
} from "./bridge";

describe("wasm bridge decoders", () => {
  test("decodePoint supports object and map payloads", () => {
    expect(decodePoint({ x: 12, y: 34 })).toEqual({ x: 12, y: 34 });
    expect(
      decodePoint(
        new Map([
          ["x", 56],
          ["y", 78],
        ]),
      ),
    ).toEqual({
      x: 56,
      y: 78,
    });
    expect(decodePoint({ x: "bad", y: 1 })).toBeNull();
  });

  test("decodeSelection normalizes selection payload from object and map", () => {
    const objectDecoded = decodeSelection({
      selected: true,
      selection_count: 3,
      entity: { id: 42 },
      message: "ok",
    });
    expect(objectDecoded).toEqual({
      selected: true,
      selectionCount: 3,
      entityId: 42,
      message: "ok",
      mode: undefined,
      source: undefined,
      noHitReasonCode: undefined,
      clearOnNoHit: undefined,
    });

    const mapDecoded = decodeSelection(
      new Map<string, unknown>([
        ["selected", false],
        ["selection_count", 8],
        ["mode", "pick"],
        ["source", "api"],
        ["reason_code", "empty_pick"],
        ["clear_on_no_hit", true],
        ["entity", new Map<string, unknown>([["id", 99]])],
      ]),
    );
    expect(mapDecoded).toEqual({
      selected: false,
      selectionCount: 8,
      entityId: 99,
      message: undefined,
      mode: "pick",
      source: "api",
      noHitReasonCode: "empty_pick",
      clearOnNoHit: true,
    });
  });

  test("decodeCommandResult and build envelope handle shape safely", () => {
    expect(
      decodeCommandResult(
        new Map<string, unknown>([
          ["success", true],
          ["message", "done"],
        ]),
      ),
    ).toEqual({
      success: true,
      message: "done",
      payload: undefined,
    });

    expect(
      decodeBuildEnvelope({
        schema_version: "2026.1",
        build_id: "abc123",
      }),
    ).toEqual({
      schemaVersion: "2026.1",
      buildId: "abc123",
    });

    expect(decodeBuildEnvelope({ schema_version: "2026.1" })).toBeNull();
  });
});
