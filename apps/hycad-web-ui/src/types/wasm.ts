export interface BaseApiEnvelope {
  schema_version: string;
  build_id: string;
}

export interface BoundsInfo {
  min: {
    x: number;
    y: number;
  };
  max: {
    x: number;
    y: number;
  };
}

export interface GeometryInfo extends BaseApiEnvelope {
  entity_count: number;
  layer_count: number;
  bounds: BoundsInfo;
  text_metadata: {
    total_texts: number;
    style_variants: number;
    shx_texts: number;
  };
}

export interface RenderStats extends BaseApiEnvelope {
  zoom: number;
  viewport: {
    width: number;
    height: number;
  };
  gpu_timing?: {
    supported: boolean;
    active: boolean;
    frame_ms: number;
  };
}

export interface TextCacheStats extends BaseApiEnvelope {
  hits: number;
  misses: number;
  rebuilds: number;
  prepare_calls: number;
  glyph_miss_count: number;
  glyph_miss_rate: number;
}

export function hasApiEnvelope(value: unknown): value is BaseApiEnvelope {
  if (!value || typeof value !== "object") {
    return false;
  }
  const record = value as Record<string, unknown>;
  return (
    typeof record.schema_version === "string" &&
    typeof record.build_id === "string"
  );
}
