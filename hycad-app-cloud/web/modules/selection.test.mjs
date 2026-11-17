import assert from "node:assert/strict";
import test from "node:test";
import { createSelectionPreviewController } from "./selection.js";

async function setup(t, overrides = {}) {
  const previousWindow = globalThis.window;
  globalThis.window = { Worker: function Worker() {} };
  t.after(() => { globalThis.window = previousWindow; });
  const sent = [];
  const applied = [];
  const statuses = [];
  const worker = { postMessage: (message) => sent.push(message) };
  const controller = createSelectionPreviewController({
    createWorker: () => worker,
    isReady: () => true,
    getSnapshot: () => ({ entities: [] }),
    applyPreview: (rect, mode) => {
      applied.push({ rect, mode });
      return { count: 0 };
    },
    scheduleRender: () => {},
    setStatusText: (text) => statuses.push(text),
    ...overrides,
  });
  controller.scheduleSnapshot("test", true);
  await new Promise((resolve) => setTimeout(resolve, 100));
  worker.onmessage({ data: { type: "ready" } });
  return { controller, worker, sent, applied, statuses };
}

test("packs the nested Maps returned by the WASM snapshot boundary", async (t) => {
  const { sent } = await setup(t, {
    getSnapshot: () => new Map([["entities", [new Map([
      ["id", "line-1"], ["min_x", 1], ["min_y", 2], ["max_x", 3], ["max_y", 4],
    ])]]]),
  });
  assert.deepEqual(sent[0].ids, ["line-1"]);
  assert.deepEqual(Array.from(sent[0].bounds), [1, 2, 3, 4]);
});

test("uses the canonical preview and count instead of worker AABB hits", async (t) => {
  const { controller, worker, sent, applied, statuses } = await setup(t);
  const rect = { x1: 20, y1: 80, x2: 10, y2: 90 };
  controller.enqueuePreview(rect, "crossing");
  const request = sent.at(-1);
  worker.onmessage({ data: {
    type: "preview_result", generation: request.generation,
    mode: "crossing", ids: ["diagonal-line"], count: 1,
  } });
  assert.deepEqual(applied, [{ rect, mode: "crossing" }]);
  assert.equal(controller.getTelemetry().lastCount, 0);
  assert.equal(statuses.at(-1), "Crossing: 0");
});

test("ignores an older rectangle while a newer request is pending", async (t) => {
  const { controller, worker, sent, applied } = await setup(t);
  controller.enqueuePreview({ x1: 0, y1: 0, x2: 1, y2: 1 }, "window");
  const first = sent.at(-1);
  const latestRect = { x1: 0, y1: 0, x2: 3, y2: 4 };
  controller.enqueuePreview(latestRect, "window");
  worker.onmessage({ data: { type: "preview_result", generation: first.generation } });
  assert.equal(applied.length, 0);
  const latest = sent.at(-1);
  worker.onmessage({ data: { type: "preview_result", generation: latest.generation } });
  assert.deepEqual(applied, [{ rect: latestRect, mode: "window" }]);
});

test("a cancelled response cannot clear or apply the next drag's request", async (t) => {
  const { controller, worker, sent, applied } = await setup(t);
  controller.enqueuePreview({ x1: 0, y1: 0, x2: 1, y2: 1 }, "window");
  const cancelled = sent.at(-1);
  controller.cancelPreview();
  const rect = { x1: 0, y1: 0, x2: -4, y2: 5 };
  controller.enqueuePreview(rect, "crossing");
  const current = sent.at(-1);
  worker.onmessage({ data: { type: "preview_result", generation: cancelled.generation } });
  assert.equal(applied.length, 0);
  worker.onmessage({ data: { type: "preview_result", generation: current.generation } });
  assert.deepEqual(applied, [{ rect, mode: "crossing" }]);
});
