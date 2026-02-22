export const REQUIRED_WASM_EXPORTS = [
  "initialize_app",
  "load_dxf_bytes",
  "render",
  "select_entity_at_point",
  "pick_entities_at_point",
  "box_select",
  "preview_box_select",
  "clear_selection",
  "set_selection_overlay_enabled",
  "set_text_overflow_clip_enabled",
] as const;

export type WasmFallbackMode = "degraded" | "safe" | "legacy";

export interface WasmHandshakeTelemetryEvent {
  event: "runtime.export_degraded";
  missing_exports: string[];
  pkg_version: string;
  fallback_mode: WasmFallbackMode;
}

export interface WasmHandshakeResult {
  ok: boolean;
  missingExports: string[];
  fallbackMode: WasmFallbackMode | null;
  telemetry: WasmHandshakeTelemetryEvent | null;
}

export interface WasmHandshakeInput {
  moduleNamespace: Record<string, unknown>;
  pkgVersion: string;
  requiredExports?: readonly string[];
  fallbackModeOnFailure?: WasmFallbackMode;
}

export function missingWasmExports(
  moduleNamespace: Record<string, unknown>,
  requiredExports: readonly string[] = REQUIRED_WASM_EXPORTS,
): string[] {
  const missing: string[] = [];
  for (const exportName of requiredExports) {
    if (typeof moduleNamespace[exportName] !== "function") {
      missing.push(exportName);
    }
  }
  return missing;
}

export function runWasmStartupHandshake(
  input: WasmHandshakeInput,
): WasmHandshakeResult {
  const missingExports = missingWasmExports(
    input.moduleNamespace,
    input.requiredExports ?? REQUIRED_WASM_EXPORTS,
  );

  if (missingExports.length === 0) {
    return {
      ok: true,
      missingExports: [],
      fallbackMode: null,
      telemetry: null,
    };
  }

  const fallbackMode = input.fallbackModeOnFailure ?? "degraded";
  return {
    ok: false,
    missingExports,
    fallbackMode,
    telemetry: {
      event: "runtime.export_degraded",
      missing_exports: missingExports,
      pkg_version: input.pkgVersion,
      fallback_mode: fallbackMode,
    },
  };
}
