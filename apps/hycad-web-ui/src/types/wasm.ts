export interface BaseApiEnvelope {
  schema_version: string;
  build_id: string;
}

export interface GeometryInfo extends BaseApiEnvelope {
  entity_count: number;
  layer_count: number;
}

export interface RenderStats extends BaseApiEnvelope {
  zoom: number;
  viewport: {
    width: number;
    height: number;
  };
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
