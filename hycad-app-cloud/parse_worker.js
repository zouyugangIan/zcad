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
    const textMetaBytes = result.text_meta_bytes || null;
    const transferables = [bytes.buffer];
    if (textMetaBytes && textMetaBytes.buffer) {
      transferables.push(textMetaBytes.buffer);
    }

    self.postMessage(
      {
        type: "parsed",
        id,
        filename,
        bytes,
        text_meta_bytes: textMetaBytes,
        info: result.info || null,
      },
      transferables
    );
  } catch (error) {
    self.postMessage({
      type: "error",
      id: payload.id || 0,
      error: String(error),
    });
  }
};
