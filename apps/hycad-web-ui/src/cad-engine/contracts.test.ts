import { describe, expect, it } from "vitest";
import {
  decodeGeometrySummary,
  decodeLayers,
  decodeRenderSummary,
  normalizeWasmValue,
} from "./contracts";

describe("CAD engine DTO boundary", () => {
  it("deeply normalizes serde Maps into transport-neutral objects", () => {
    const value = new Map<string, unknown>([
      ["viewport", new Map([["width", 1920], ["height", 1080]])],
      ["items", [new Map([["name", "尺寸"]])]],
    ]);

    expect(normalizeWasmValue(value)).toEqual({
      viewport: { width: 1920, height: 1080 },
      items: [{ name: "尺寸" }],
    });
  });

  it("decodes object and Map payloads with the same result", () => {
    const objectPayload = {
      entity_count: 42,
      layer_count: 3,
      text_metadata: { total_texts: 12 },
    };
    const mapPayload = new Map<string, unknown>([
      ["entity_count", 42],
      ["layer_count", 3],
      ["text_metadata", new Map([["total_texts", 12]])],
    ]);

    expect(decodeGeometrySummary(mapPayload)).toEqual(
      decodeGeometrySummary(objectPayload),
    );
  });

  it("decodes layer lineweights and text recovery telemetry", () => {
    expect(
      decodeLayers([
        {
          name: "DIM",
          visible: true,
          locked: false,
          color: "#00ff00",
          lineweight: "0.18 mm",
        },
      ]),
    ).toEqual([
      {
        id: "DIM",
        name: "DIM",
        visible: true,
        locked: false,
        color: "#00ff00",
        lineweight: 0.18,
      },
    ]);

    expect(
      decodeRenderSummary({
        zoom: 8,
        viewport: { width: 1200, height: 800 },
        text: {
          frame_input: 50,
          frame_candidates: 40,
          frame_rendered: 32,
          frame_atlas_rejected: 8,
          atlas_rebuilds: 1,
        },
        recovery: {
          text_pending: true,
          text_recovery_attempts: 2,
          text_gpu_rebuilds: 1,
          last_text_frame_status: "recoverable",
        },
      }).text,
    ).toMatchObject({
      input: 50,
      rendered: 32,
      pending: true,
      recoveryAttempts: 2,
      gpuRebuilds: 1,
      status: "recoverable",
    });
  });
});
