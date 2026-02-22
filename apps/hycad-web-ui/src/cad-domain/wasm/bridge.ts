export type WasmRecord = Map<string, unknown> | Record<string, unknown>;

export interface WasmPoint {
  x: number;
  y: number;
}

export interface SelectionDecode {
  selected: boolean;
  selectionCount: number;
  entityId?: number;
  message?: string;
}

export interface CommandDecode {
  success: boolean;
  message?: string;
  payload?: unknown;
}

function asRecord(value: unknown): WasmRecord | null {
  if (!value || typeof value !== "object") {
    return null;
  }
  if (value instanceof Map) {
    return value;
  }
  return value as Record<string, unknown>;
}

function getField(value: WasmRecord | null, key: string): unknown {
  if (!value) {
    return undefined;
  }
  if (value instanceof Map) {
    return value.get(key);
  }
  return value[key];
}

function toNumber(value: unknown): number | null {
  const num = Number(value);
  return Number.isFinite(num) ? num : null;
}

function toBoolean(value: unknown): boolean | null {
  if (typeof value === "boolean") {
    return value;
  }
  return null;
}

function toStringValue(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

export function decodePoint(value: unknown): WasmPoint | null {
  const record = asRecord(value);
  const x = toNumber(getField(record, "x"));
  const y = toNumber(getField(record, "y"));
  if (x === null || y === null) {
    return null;
  }
  return { x, y };
}

export function decodeSelection(value: unknown): SelectionDecode {
  const record = asRecord(value);
  const selected = toBoolean(getField(record, "selected")) ?? false;
  const selectionCount =
    toNumber(getField(record, "selection_count")) ??
    toNumber(getField(record, "selectionCount")) ??
    0;
  const entity = asRecord(getField(record, "entity"));
  const entityId = toNumber(getField(entity, "id")) ?? undefined;
  const message = toStringValue(getField(record, "message")) ?? undefined;
  return {
    selected,
    selectionCount,
    entityId,
    message
  };
}

export function decodeCommandResult(value: unknown): CommandDecode {
  const record = asRecord(value);
  const success = toBoolean(getField(record, "success")) ?? false;
  const message = toStringValue(getField(record, "message")) ?? undefined;
  const payload = getField(record, "payload");
  return {
    success,
    message,
    payload
  };
}

export function decodeBuildEnvelope(value: unknown): {
  schemaVersion: string;
  buildId: string;
} | null {
  const record = asRecord(value);
  const schemaVersion = toStringValue(getField(record, "schema_version"));
  const buildId = toStringValue(getField(record, "build_id"));
  if (!schemaVersion || !buildId) {
    return null;
  }
  return { schemaVersion, buildId };
}
