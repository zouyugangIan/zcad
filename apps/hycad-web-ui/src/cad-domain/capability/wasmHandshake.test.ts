import { describe, expect, it } from "vitest";

import {
  missingWasmExports,
  runWasmStartupHandshake
} from "./wasmHandshake";

describe("wasm startup handshake", () => {
  it("passes when required exports are present", () => {
    const moduleNamespace = {
      initialize_app: () => undefined,
      load_dxf_bytes: () => undefined,
      render: () => undefined
    };
    const result = runWasmStartupHandshake({
      moduleNamespace,
      pkgVersion: "0.2.0",
      requiredExports: ["initialize_app", "load_dxf_bytes", "render"]
    });

    expect(result.ok).toBe(true);
    expect(result.missingExports).toEqual([]);
    expect(result.fallbackMode).toBeNull();
    expect(result.telemetry).toBeNull();
  });

  it("returns degraded fallback contract when exports are missing", () => {
    const moduleNamespace = {
      initialize_app: () => undefined
    };
    const result = runWasmStartupHandshake({
      moduleNamespace,
      pkgVersion: "0.2.0",
      requiredExports: ["initialize_app", "render", "select_entity_at_point"],
      fallbackModeOnFailure: "safe"
    });

    expect(result.ok).toBe(false);
    expect(result.missingExports).toEqual(["render", "select_entity_at_point"]);
    expect(result.fallbackMode).toBe("safe");
    expect(result.telemetry).toEqual({
      event: "runtime.export_degraded",
      missing_exports: ["render", "select_entity_at_point"],
      pkg_version: "0.2.0",
      fallback_mode: "safe"
    });
  });

  it("provides raw missing export list helper for diagnostics", () => {
    const missing = missingWasmExports(
      {
        initialize_app: () => undefined,
        render: "not-a-function"
      },
      ["initialize_app", "render", "clear_selection"]
    );

    expect(missing).toEqual(["render", "clear_selection"]);
  });
});
