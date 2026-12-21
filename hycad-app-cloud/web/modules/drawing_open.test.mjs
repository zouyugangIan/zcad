import { expect, test } from "bun:test";
import { runOpenBatches, checkDrawingSize, createDrawingParser, drawingFormat } from "./drawing_open.js";

test("DWG version bytes take precedence and budgets apply before decode", () => {
  const bytes = new TextEncoder().encode("AC1032\x00\x00");
  expect(drawingFormat("renamed.DXF", bytes)).toBe("dwg");
  expect(drawingFormat("source.DWG", bytes.subarray(0, 2))).toBe("dwg");
  expect(drawingFormat("unknown.txt", new Uint8Array())).toBeNull();
  expect(() => checkDrawingSize(64 * 1024 * 1024 + 1, "dwg")).toThrow("64 MiB");
});

test("timeout terminates the DWG worker and the next import can complete", async () => {
  const originalWorker = globalThis.Worker;
  const originalSetTimeout = globalThis.setTimeout;
  const workers = [];
  globalThis.Worker = class extends EventTarget {
    constructor() {
      super();
      this.stopped = false;
      workers.push(this);
    }
    postMessage(request) { this.request = request; }
    terminate() { this.stopped = true; }
  };
  globalThis.setTimeout = (callback, ms, ...args) => originalSetTimeout(callback, ms === 30_000 ? 5 : ms, ...args);
  try {
    const parse = createDrawingParser(() => null);
    const { signal } = new AbortController();
    const pending = parse(new Uint8Array(32), "dwg", signal);
    workers[0].dispatchEvent(new MessageEvent("message", { data: { type: "stage", id: workers[0].request.id, stage: "decode" } }));
    await expect(pending).rejects.toThrow("DWG open timed out");
    expect(workers[0].stopped).toBe(true);

    const next = parse(new Uint8Array(32), "dwg", signal);
    const bytes = new Uint8Array(8);
    const worker = workers[1];
    worker.dispatchEvent(new MessageEvent("message", { data: { type: "parsed", id: worker.request.id, bytes } }));
    expect((await next).bytes).toBe(bytes);
    expect(worker.stopped).toBe(true);
  } finally {
    globalThis.Worker = originalWorker;
    globalThis.setTimeout = originalSetTimeout;
  }
});

test("cancel between projection batches prevents activation", async () => {
  const controller = new AbortController();
  let calls = 0;
  await expect(runOpenBatches(() => {
    calls++;
    queueMicrotask(() => controller.abort());
    return true;
  }, controller.signal)).rejects.toThrow();
  expect(calls).toBe(1);
});
