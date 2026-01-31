import init, { parse_dxf_bytes_rkyv } from "./pkg/hycad_app_cloud.js";

let wasmReady = null;

async function ensureInit() {
  if (!wasmReady) {
    wasmReady = init();
  }
  return wasmReady;
}

self.onmessage = async (event) => {
  const payload = event.data || {};
  if (payload.type !== "parse_dxf") {
    return;
  }

  try {
    await ensureInit();
    const buffer = payload.buffer;
    const filename = payload.filename || "drawing.dxf";
    const id = payload.id || 0;
    const bytesInput = new Uint8Array(buffer);
    const result = parse_dxf_bytes_rkyv(bytesInput);
    const bytes = result.bytes;

    self.postMessage(
      {
        type: "parsed",
        id,
        filename,
        bytes,
        info: result.info || null,
      },
      [bytes.buffer]
    );
  } catch (error) {
    self.postMessage({
      type: "error",
      id: payload.id || 0,
      error: String(error),
    });
  }
};
