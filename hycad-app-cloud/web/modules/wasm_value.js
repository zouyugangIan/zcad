function isMap(value) {
  return Object.prototype.toString.call(value) === "[object Map]";
}

/**
 * serde-wasm-bindgen may return nested Maps while worker messages and future
 * JSON-compatible DTOs return objects. Normalize once at the WASM boundary so
 * workspace status/UI code never silently reads `undefined` from a Map.
 */
export function normalizeWasmValue(value) {
  if (isMap(value)) {
    const record = {};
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
    const record = {};
    for (const [key, entry] of Object.entries(value)) {
      record[key] = normalizeWasmValue(entry);
    }
    return record;
  }

  return value;
}
