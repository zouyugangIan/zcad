import init, { WorkerTags, parse_dwg_intermediate_rkyv, parse_dxf_bytes_rkyv } from "./pkg/hycad_app_cloud.js";
import { loadCadEngine } from "./web/modules/engine_loader.js";

let wasmReady = null;

async function ensureInit(engineModule) {
  if (!wasmReady) {
    const loading = engineModule ? init({ module_or_path: engineModule }) : loadCadEngine(init, {
      wasmUrl: new URL("./pkg/hycad_app_cloud_bg.wasm", import.meta.url),
    });
    wasmReady = loading.catch((error) => {
      wasmReady = null;
      throw error;
    });
  }
  return wasmReady;
}

// One transferred buffer in flight. The receiving job validates its sequence
// and acknowledges it before the next allocation.
let transfer;
function sendNext() {
  const { id, tags, decoder, chunks } = transfer;
  const bytes = tags.next_chunk();
  if (bytes) {
    self.postMessage({ type: "tags", id, bytes, chunks }, [bytes.buffer]);
  } else {
    tags.free();
    transfer = null;
    self.postMessage({ type: "complete", id, decoder });
  }
}

self.onmessage = async (event) => {
  const payload = event.data || {};
  const isDwg = payload.type === "parse_dwg";
  if (!isDwg && payload.type !== "parse_dxf" && payload.type !== "ack") {
    return;
  }

  try {
    const { id, buffer, engineModule } = payload;
    if (payload.type === "ack") {
      if (transfer?.id === id) sendNext();
      return;
    }
    const source = new Uint8Array(buffer);
    if (source.byteLength > (isDwg ? 64 : 256) * 1024 * 1024) throw new Error("Drawing exceeds size limit.");
    let result;
    let openReport = null;
    let dxf = source;
    let report = null;
    if (isDwg) {
      const decoder = await import("../engine/dwg/hycad_dwg.js");
      await decoder.default();
      self.postMessage({ type: "stage", id, stage: "decode" });
      const converted = decoder.convert_dwg(source);
      dxf = converted.dxf;
      report = converted.report;
    }
    self.postMessage({ type: "stage", id, stage: "map" });
    await ensureInit(engineModule);
    if (payload.chunked) {
      const tags = new WorkerTags(dxf, isDwg);
      transfer = { id, tags, chunks: tags.remaining_chunks(), decoder: report };
      sendNext();
      return;
    }
    result = isDwg ? parse_dwg_intermediate_rkyv(dxf) : parse_dxf_bytes_rkyv(dxf);
    if (isDwg) openReport = { decoder: report, mapping: result.mapping_report };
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
        bytes,
        text_meta_bytes: textMetaBytes,
        info: result.info || null,
        open_report: openReport,
      },
      transferables
    );
  } catch (error) {
    self.postMessage({
      type: "error",
      id: payload.id || 0,
      error: error instanceof Error ? error.message : String(error),
    });
  }
};
