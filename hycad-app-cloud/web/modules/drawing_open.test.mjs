import { expect, test } from "bun:test";
import { openDrawingJob, runOpenBatches, checkDrawingSize, createDrawingParser, drawingFormat } from "./drawing_open.js";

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

test("a late native read cannot start parsing after cancellation", async () => {
  let finishRead;
  const controller = new AbortController();
  let parsed = false;
  const job = openDrawingJob({
    jobId: 1, filename: "late.dxf", signal: controller.signal,
    isCurrent: () => true, parse: () => { parsed = true; },
    read: () => new Promise(resolve => { finishRead = resolve; }),
  });
  await Promise.resolve();
  controller.abort();
  await expect(job).rejects.toThrow();
  finishRead(new Uint8Array(2));
  await Promise.resolve();
  expect(parsed).toBe(false);
});

test("upload abort, obsolete job and failed install all release the candidate once", async () => {
  for (const stop of ["abort", "stale", "fail", "success"]) {
    const controller = new AbortController();
    let live = true, releases = 0, installs = 0;
    const candidate = {
      push() {}, map_batch: () => true, project_batch: () => true,
      display_issues: () => [], progress: () => ["upload", 1, 2], free() { releases++; },
    };
    const app = {
      begin_open: () => candidate,
      prepare_tab_batch() {
        if (stop === "stale") live = false;
        if (stop === "abort") controller.abort();
        return true;
      },
    };
    const job = openDrawingJob({
      app, jobId: 2, filename: "candidate.dxf", signal: controller.signal, isCurrent: () => live,
      read: () => new Uint8Array(2),
      parse: async (bytes, format, signal, stage, push) => { push(bytes, 1); return {}; },
      activate() { if (stop === "fail") throw Error("changed device"); installs++; },
    });
    if (stop === "success") await job;
    else await expect(job).rejects.toThrow();
    expect(releases).toBe(1);
    expect(installs).toBe(stop === "success" ? 1 : 0);
  }
});
