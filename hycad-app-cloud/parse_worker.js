import init, { parse_dwg_intermediate_rkyv, parse_dxf_bytes_rkyv } from "./pkg/hycad_app_cloud.js";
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

self.onmessage = async (event) => {
  const payload = event.data || {};
  const isDwg = payload.type === "parse_dwg";
  if (!isDwg && payload.type !== "parse_dxf") {
    return;
  }

  try {
    const { id, buffer, engineModule } = payload;
    const source = new Uint8Array(buffer);
    let result;
    let openReport = null;
    if (isDwg) {
      const decoder = await import("../engine/dwg/hycad_dwg.js");
      await decoder.default();
      self.postMessage({ type: "stage", id, stage: "decode" });
      const converted = decoder.convert_dwg(source);
      self.postMessage({ type: "stage", id, stage: "map" });
      await ensureInit(engineModule);
      result = parse_dwg_intermediate_rkyv(converted.dxf);
      openReport = { decoder: converted.report, mapping: result.mapping_report };
    } else {
      await ensureInit(engineModule);
      result = parse_dxf_bytes_rkyv(source);
    }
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
