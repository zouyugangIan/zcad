const MIB = 1024 * 1024;
const FILE_LIMITS = { dwg: 64 * MIB, dxf: 256 * MIB };

export const DRAWING_FILTER = { name: "CAD drawings", extensions: ["dwg", "dxf"] };

export function drawingExtension(filename) {
  return /\.(dwg|dxf)$/i.exec(filename)?.[1].toLowerCase() ?? null;
}

export function drawingFormat(filename, prefix) {
  const magic = String.fromCharCode(...prefix.subarray(0, 6));
  if (/^AC10\d\d$/.test(magic) || magic === "AD1009") return "dwg";
  return drawingExtension(filename);
}

export function checkDrawingSize(size, format) {
  const limit = FILE_LIMITS[format];
  if (size > limit) {
    throw new Error(`${format.toUpperCase()} input exceeds the ${limit / MIB} MiB open limit.`);
  }
}

function readBlob(blob, signal) {
  signal.throwIfAborted();
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    const abort = () => reader.abort();
    signal.addEventListener("abort", abort, { once: true });
    reader.onloadend = () => signal.removeEventListener("abort", abort);
    reader.onload = () => resolve(new Uint8Array(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.onabort = () => reject(signal.reason);
    reader.readAsArrayBuffer(blob);
  });
}

export async function readDrawingFile(file, signal) {
  const prefix = await readBlob(file.slice(0, 6), signal);
  const format = drawingFormat(file.name, prefix);
  if (!format) throw new Error("Choose a DWG or DXF file.");
  checkDrawingSize(file.size, format);
  return readBlob(file, signal);
}

export function createDrawingParser(getEngineModule) {
  let dxfWorker = null;
  let requestId = 0;
  let busy = false;

  return async function parse(bytes, format, signal, onStage, receiveChunk) {
    signal.throwIfAborted();
    if (busy) throw new Error("A drawing is already being parsed.");
    if (typeof Worker !== "function") throw new Error("Drawing worker is unavailable.");

    const isDwg = format === "dwg";
    const worker = (isDwg ? null : dxfWorker) ?? new Worker(
      new URL("../../parse_worker.js", import.meta.url),
      { type: "module", name: `hycad-${format}-open` },
    );
    if (!isDwg) dxfWorker = worker;

    const id = ++requestId;
    const timeoutMs = Math.max(isDwg ? 30_000 : 15_000, Math.min(120_000, bytes.byteLength / MIB * 2_000));
    busy = true;
    try {
      return await new Promise((resolve, reject) => {
        let timer;
        const cleanup = (stop) => {
          clearTimeout(timer);
          signal.removeEventListener("abort", abort);
          worker.removeEventListener("message", receive);
          worker.removeEventListener("error", failed);
          worker.removeEventListener("messageerror", failed);
          if (stop || isDwg) {
            worker.terminate();
            if (dxfWorker === worker) dxfWorker = null;
          }
        };
        const fail = (error) => {
          cleanup(true);
          reject(error);
        };
        const abort = () => fail(signal.reason);
        const failed = () => fail(new Error(`${format.toUpperCase()} worker stopped while opening the drawing.`));
        const startParseTimeout = () => {
          clearTimeout(timer);
          timer = setTimeout(() => fail(new Error(`${format.toUpperCase()} open timed out. Try a smaller drawing or a DXF copy.`)), timeoutMs);
        };
        const receive = ({ data }) => {
          if (data?.id !== id) return;
          if (data.type === "stage") {
            if (isDwg && data.stage === "decode") startParseTimeout();
            onStage?.(data.stage);
          } else if (receiveChunk && data.type === "tags" && data.bytes instanceof Uint8Array) {
            try {
              receiveChunk(data.bytes);
              worker.postMessage({ type: "ack", id });
            } catch (error) { fail(error); }
          } else if (receiveChunk && data.type === "complete") {
            cleanup(false);
            resolve(data);
          } else if (!receiveChunk && data.type === "parsed" && data.bytes instanceof Uint8Array) {
            cleanup(false);
            resolve(data);
          } else {
            fail(new Error(data.error || "The drawing worker returned an invalid response."));
          }
        };
        worker.addEventListener("message", receive);
        worker.addEventListener("error", failed);
        worker.addEventListener("messageerror", failed);
        signal.addEventListener("abort", abort, { once: true });
        if (isDwg) {
          timer = setTimeout(() => fail(new Error("DWG decoder did not finish loading. Retry opening the drawing.")), 240_000);
        } else {
          startParseTimeout();
        }

        try {
          const wholeBuffer = bytes.buffer instanceof ArrayBuffer &&
            bytes.byteOffset === 0 && bytes.byteLength === bytes.buffer.byteLength;
          const buffer = wholeBuffer ? bytes.buffer : bytes.slice().buffer;
          const request = { type: `parse_${format}`, id, buffer, chunked: !!receiveChunk };
          const engineModule = getEngineModule();
          if (engineModule) {
            try {
              worker.postMessage({ ...request, engineModule }, [buffer]);
              return;
            } catch (error) {
              // Some WebViews cannot clone compiled modules across workers.
              // Their worker can still initialize from the verified assets.
              if (error?.name !== "DataCloneError") throw error;
            }
          }
          worker.postMessage(request, [buffer]);
        } catch (error) {
          fail(error);
        }
      });
    } finally {
      busy = false;
    }
  };
}

export function dwgOpenNotices({ decoder, mapping }) {
  const issues = [];
  if (decoder.skipped_records) issues.push(`${decoder.skipped_records} DWG records could not be decoded.`);
  if (decoder.recovered_errors) issues.push(`${decoder.recovered_errors} DWG read errors were reported.`);
  if (decoder.omitted_arch_records) issues.push(`${decoder.omitted_arch_records} architecture records could not be represented in the DXF copy.`);
  if (decoder.native_only_objects) issues.push(`${decoder.native_only_objects} opaque DWG objects may contain data specific to DWG.`);
  if (mapping.unmapped_records) issues.push(`${mapping.unmapped_records} records could not be mapped to the drawing.`);
  if (mapping.unknown_entities) issues.push(`${mapping.unknown_entities} entities use types with limited display or editing support.`);
  if (mapping.paper_space_entities) issues.push(`${mapping.paper_space_entities} paper-space entities are stored in layouts. The workspace opens in model space.`);
  if (mapping.external_drawings) issues.push(`${mapping.external_drawings} external DWG references need their source drawings.`);
  if (mapping.raster_references) issues.push(`${mapping.raster_references} raster references need their image files.`);
  if (mapping.model_entities && !mapping.projected_entities) issues.push("No model-space geometry could be displayed.");
  issues.push(...decoder.diagnostics);
  if (decoder.omitted_diagnostics) issues.push(`${decoder.omitted_diagnostics} additional diagnostics were omitted.`);
  return issues;
}

// Always yield before activation, even when the drawing fits into one batch.
export async function runOpenBatches(step, signal) {
  let done = false;
  do {
    signal.throwIfAborted();
    const start = performance.now();
    do { done = step(); } while (!done && performance.now() - start < 8);
    if (globalThis.scheduler?.yield) await globalThis.scheduler.yield();
    else await new Promise(resolve => setTimeout(resolve, 0));
    signal.throwIfAborted();
  } while (!done);
}

export function openMetrics(jobId, format, inputBytes, started) {
  const stats = { jobId, format, inputBytes, transferBytes: 0, stages: {}, maxHeapBytes: null, longTasks: null };
  let since = started, stage = "read";
  const observe = entries => {
    for (const entry of entries) stats.longTasks.push(Math.round(entry.duration));
  };
  let observer;
  if (globalThis.PerformanceObserver?.supportedEntryTypes?.includes("longtask")) {
    stats.longTasks = [];
    observer = new PerformanceObserver(list => observe(list.getEntries()));
    observer.observe({ type: "longtask" });
  }
  return {
    add(bytes) { stats.transferBytes += bytes; },
    stage(next) {
      const now = performance.now();
      stats.stages[stage] = (stats.stages[stage] || 0) + now - since;
      since = now;
      stage = next;
      if (performance.memory) stats.maxHeapBytes = Math.max(stats.maxHeapBytes || 0, performance.memory.usedJSHeapSize);
    },
    finish(outcome) {
      this.stage("done");
      if (observer) { observe(observer.takeRecords()); observer.disconnect(); }
      console.info("[OPEN]", { ...stats, outcome, elapsed: performance.now() - started });
    },
  };
}
