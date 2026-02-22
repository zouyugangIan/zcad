export type WasmRecord = Map<string, unknown> | Record<string, unknown>;

export interface WasmPoint {
  x: number;
  y: number;
}

export interface SelectionDecode {
  selected: boolean;
  selectionCount: number;
  entityId?: string;
  entityIds: string[];
  message?: string;
  mode?: string;
  source?: string;
  noHitReasonCode?: string;
  clearOnNoHit?: boolean;
}

export interface CommandDecode {
  success: boolean;
  message?: string;
  payload?: unknown;
}

function isMapRecord(value: unknown): value is Map<string, unknown> {
  return Object.prototype.toString.call(value) === "[object Map]";
}

function asRecord(value: unknown): WasmRecord | null {
  if (!value || typeof value !== "object") {
    return null;
  }
  if (isMapRecord(value)) {
    return value;
  }
  return value as Record<string, unknown>;
}

function getField(value: WasmRecord | null, key: string): unknown {
  if (!value) {
    return undefined;
  }
  if (isMapRecord(value)) {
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

function toEntityId(value: unknown): string | null {
  if (typeof value === "string" && value.trim().length > 0) {
    return value;
  }
  if (typeof value === "number" && Number.isFinite(value)) {
    return String(value);
  }
  return null;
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
  const entityId = toEntityId(getField(entity, "id")) ?? undefined;
  const entitiesRaw = getField(record, "entities");
  const entityIds: string[] = Array.isArray(entitiesRaw)
    ? entitiesRaw
        .map((entry) => toEntityId(getField(asRecord(entry), "id")))
        .filter((entry): entry is string => entry !== null)
    : entityId
      ? [entityId]
      : [];
  const message = toStringValue(getField(record, "message")) ?? undefined;
  const mode = toStringValue(getField(record, "mode")) ?? undefined;
  const source = toStringValue(getField(record, "source")) ?? undefined;
  const noHitReasonCode =
    toStringValue(getField(record, "reason_code")) ??
    toStringValue(getField(record, "reasonCode")) ??
    undefined;
  const clearOnNoHit =
    toBoolean(getField(record, "clear_on_no_hit")) ??
    toBoolean(getField(record, "clearOnNoHit")) ??
    undefined;
  return {
    selected,
    selectionCount,
    entityId,
    entityIds,
    message,
    mode,
    source,
    noHitReasonCode,
    clearOnNoHit,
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
    payload,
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
