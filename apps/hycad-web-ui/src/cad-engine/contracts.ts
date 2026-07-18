import type { RuntimePlatform } from "../cad-runtime/CadRuntime";
import type { LayerItem } from "../components/LayerPanel/LayerPanel";

export type EngineStatus =
  | "idle"
  | "initializing"
  | "ready"
  | "loading"
  | "error";

export type RenderTheme = "dark" | "light";
export type EngineParallelMode = "worker" | "main";

export interface GeometrySummary {
  entityCount: number;
  layerCount: number;
  textCount: number;
}

export interface TextRenderSummary {
  input: number;
  candidates: number;
  rendered: number;
  atlasRejected: number;
  atlasRebuilds: number;
  pending: boolean;
  recoveryAttempts: number;
  gpuRebuilds: number;
  status: string;
}

export interface EngineRenderSummary {
  zoom: number;
  viewportWidth: number;
  viewportHeight: number;
  gpuFrameMs: number;
  text: TextRenderSummary;
}

export interface CadEngineSnapshot {
  status: EngineStatus;
  message: string;
  error: string | null;
  fileName: string | null;
  backend: string;
  platform: RuntimePlatform;
  parallelMode: EngineParallelMode;
  theme: RenderTheme;
  geometry: GeometrySummary;
  render: EngineRenderSummary;
  layers: LayerItem[];
  frameCount: number;
  averageFrameMs: number;
  errorCount: number;
}

export const EMPTY_GEOMETRY_SUMMARY: GeometrySummary = Object.freeze({
  entityCount: 0,
  layerCount: 0,
  textCount: 0,
});

export const EMPTY_TEXT_RENDER_SUMMARY: TextRenderSummary = Object.freeze({
  input: 0,
  candidates: 0,
  rendered: 0,
  atlasRejected: 0,
  atlasRebuilds: 0,
  pending: false,
  recoveryAttempts: 0,
  gpuRebuilds: 0,
  status: "idle",
});

export const EMPTY_RENDER_SUMMARY: EngineRenderSummary = Object.freeze({
  zoom: 1,
  viewportWidth: 0,
  viewportHeight: 0,
  gpuFrameMs: 0,
  text: EMPTY_TEXT_RENDER_SUMMARY,
});

function isMap(value: unknown): value is Map<unknown, unknown> {
  return Object.prototype.toString.call(value) === "[object Map]";
}

/**
 * serde-wasm-bindgen may return Map values while mocks and newer DTOs return
 * plain objects. Normalize the complete value graph at the engine boundary so
 * React never needs transport-specific branches.
 */
export function normalizeWasmValue(value: unknown): unknown {
  if (isMap(value)) {
    const record: Record<string, unknown> = {};
    for (const [key, entry] of value.entries()) {
      record[String(key)] = normalizeWasmValue(entry);
    }
    return record;
  }

  if (Array.isArray(value)) {
    return value.map(normalizeWasmValue);
  }

  if (
    value &&
    typeof value === "object" &&
    !(value instanceof ArrayBuffer) &&
    !ArrayBuffer.isView(value)
  ) {
    const record: Record<string, unknown> = {};
    for (const [key, entry] of Object.entries(value)) {
      record[key] = normalizeWasmValue(entry);
    }
    return record;
  }

  return value;
}

function asRecord(value: unknown): Record<string, unknown> {
  return value && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {};
}

function finiteNumber(value: unknown, fallback = 0): number {
  const numeric = Number(value);
  return Number.isFinite(numeric) ? numeric : fallback;
}

function booleanValue(value: unknown, fallback = false): boolean {
  return typeof value === "boolean" ? value : fallback;
}

function parseLineweight(value: unknown, dxfValue: unknown): number {
  if (typeof value === "number" && Number.isFinite(value)) {
    return value;
  }
  if (typeof value === "string") {
    const parsed = Number.parseFloat(value);
    if (Number.isFinite(parsed)) {
      return parsed;
    }
  }
  const dxf = finiteNumber(dxfValue, -1);
  return dxf >= 0 ? dxf / 100 : 0.25;
}

export function decodeLayers(value: unknown): LayerItem[] {
  const normalized = normalizeWasmValue(value);
  if (!Array.isArray(normalized)) {
    return [];
  }

  return normalized.map((entry, index) => {
    const layer = asRecord(entry);
    const name =
      typeof layer.name === "string" && layer.name.length > 0
        ? layer.name
        : `Layer ${index + 1}`;
    return {
      id: name,
      name,
      visible: booleanValue(layer.visible, true),
      locked: booleanValue(layer.locked),
      color: typeof layer.color === "string" ? layer.color : "#ffffff",
      lineweight: parseLineweight(layer.lineweight, layer.lineweight_dxf),
    };
  });
}

export function decodeGeometrySummary(value: unknown): GeometrySummary {
  const geometry = asRecord(normalizeWasmValue(value));
  const textMetadata = asRecord(geometry.text_metadata);
  return {
    entityCount: finiteNumber(geometry.entity_count),
    layerCount: finiteNumber(geometry.layer_count),
    textCount: finiteNumber(textMetadata.total_texts),
  };
}

export function decodeRenderSummary(value: unknown): EngineRenderSummary {
  const stats = asRecord(normalizeWasmValue(value));
  const viewport = asRecord(stats.viewport);
  const gpuTiming = asRecord(stats.gpu_timing);
  const text = asRecord(stats.text);
  const recovery = asRecord(stats.recovery);

  return {
    zoom: finiteNumber(stats.zoom, 1),
    viewportWidth: finiteNumber(viewport.width),
    viewportHeight: finiteNumber(viewport.height),
    gpuFrameMs: finiteNumber(gpuTiming.frame_ms),
    text: {
      input: finiteNumber(text.frame_input),
      candidates: finiteNumber(text.frame_candidates),
      rendered: finiteNumber(text.frame_rendered),
      atlasRejected: finiteNumber(text.frame_atlas_rejected),
      atlasRebuilds: finiteNumber(text.atlas_rebuilds),
      pending: booleanValue(recovery.text_pending),
      recoveryAttempts: finiteNumber(recovery.text_recovery_attempts),
      gpuRebuilds: finiteNumber(recovery.text_gpu_rebuilds),
      status:
        typeof recovery.last_text_frame_status === "string"
          ? recovery.last_text_frame_status
          : "unknown",
    },
  };
}
