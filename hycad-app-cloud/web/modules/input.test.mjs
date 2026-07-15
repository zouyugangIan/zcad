import assert from "node:assert/strict";
import test from "node:test";

import {
  clientToCanvasPoint,
  cssDeltaToCanvasDelta,
  getCanvasPixelScale,
  wheelDeltaToZoomFactor,
} from "./input.js";

function canvas(width, height, rect) {
  return {
    width,
    height,
    getBoundingClientRect: () => rect,
  };
}

test("maps client coordinates to HiDPI backing-store pixels", () => {
  const rect = { left: 100, top: 40, width: 800, height: 450 };
  const target = canvas(1600, 900, rect);

  assert.deepEqual(getCanvasPixelScale(target), { x: 2, y: 2 });
  assert.deepEqual(clientToCanvasPoint(target, 500, 265), {
    x: 800,
    y: 450,
  });
  assert.deepEqual(cssDeltaToCanvasDelta(target, 12, -7), {
    x: 24,
    y: -14,
  });
});

test("uses actual non-uniform backing ratio instead of devicePixelRatio", () => {
  const rect = { left: 0, top: 0, width: 5000, height: 3000 };
  const target = canvas(8192, 4096, rect);

  assert.deepEqual(getCanvasPixelScale(target), {
    x: 8192 / 5000,
    y: 4096 / 3000,
  });
  assert.deepEqual(clientToCanvasPoint(target, 2500, 1500), {
    x: 4096,
    y: 2048,
  });
});

test("falls back to identity scaling for a temporarily empty layout box", () => {
  const rect = { left: 0, top: 0, width: 0, height: 0 };
  const target = canvas(1600, 900, rect);

  assert.deepEqual(getCanvasPixelScale(target), { x: 1, y: 1 });
  assert.deepEqual(clientToCanvasPoint(target, 20, 30), { x: 20, y: 30 });
});

test("normalizes wheel delta modes and keeps inverse zoom symmetric", () => {
  const zoomIn = wheelDeltaToZoomFactor(-120, 0, 600);
  const zoomOut = wheelDeltaToZoomFactor(120, 0, 600);

  assert.ok(Math.abs(zoomIn * zoomOut - 1) < Number.EPSILON);
  assert.equal(wheelDeltaToZoomFactor(3, 1, 600), Math.exp(-48 * 0.001));
  assert.equal(wheelDeltaToZoomFactor(1, 2, 600), Math.exp(-600 * 0.001));
  assert.equal(wheelDeltaToZoomFactor(Number.NaN), 1);
  assert.ok(wheelDeltaToZoomFactor(Number.POSITIVE_INFINITY) > 0);
});
