import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import vm from "node:vm";

// Execute the actual workspace event handlers with a controllable RAF queue.
// The real browser suite additionally covers canvas rendering and DOM layout.
const workspace = fs.readFileSync(new URL("../../index.html", import.meta.url), "utf8");
const handlers = workspace.slice(
  workspace.indexOf("// ========== Box Selection State"),
  workspace.indexOf("// Draw box selection preview rectangle"),
);

function surface() {
  const listeners = new Map();
  return {
    addEventListener(type, listener) {
      const entries = listeners.get(type) || [];
      entries.push(listener);
      listeners.set(type, entries);
    },
    dispatchEvent(event) {
      event.target = this;
      for (const listener of listeners.get(event.type) || []) listener(event);
    },
    contains: () => false,
    emit(type, props = {}) {
      for (const listener of listeners.get(type) || []) {
        listener({ type, target: this, button: 0, buttons: 0, preventDefault() {}, ...props });
      }
    },
  };
}

function setup({ command = false, selecting = false, realtime = false } = {}) {
  const overlay = surface();
  const window = surface();
  const frames = [];
  const timers = new Map();
  const windows = [];
  const boxes = [];
  const picks = [];
  const zoomSteps = [];
  const rect = { left: 10, top: 20, width: 500, height: 400 };
  const elements = new Map();
  const noop = () => {};
  const context = vm.createContext({
    app: { realtime_zoom: (dy) => zoomSteps.push(dy), reset_tracking: noop }, overlay, window,
    canvas: { width: 1000, height: 800, getBoundingClientRect: () => rect },
    commandInProgress: command, commandSelectionPrompt: selecting,
    realtimeZoomActive: realtime, cancelRealtimeZoomGesture: noop,
    suppressCommandClick: false, isPanning: false,
    pendingMouseMove: null, mouseMoveRequested: false,
    trackingTimer: null, previewCtx: null, clearPreview: noop, drawTracking: noop, toScreen: noop,
    setTimeout(fn, ms) { timers.set(fn, ms); return fn; },
    clearTimeout: id => timers.delete(id),
    flushNavigation: noop, navigationPreview: noop, lastWheelAt: -Infinity,
    currentSnapPoint: null, cancelSelectionGesture: noop,
    performance: { now: () => 100 },
    console: { log: noop, warn: noop, error: noop },
    document: { getElementById: (id) => {
      if (!elements.has(id)) elements.set(id, { textContent: "" });
      return elements.get(id);
    } },
    coordDisplay: { textContent: "" },
    requestAnimationFrame: (fn) => frames.push(fn),
    clientToCanvasPoint: (_canvas, x, y) => ({ x: (x - rect.left) * 2, y: (y - rect.top) * 2 }),
    screen_to_world: (_app, x, y) => ({ x, y: -y }),
    parseWorldCoord: (point) => point,
    getCanvasPixelScale: () => ({ x: 2, y: 2 }),
    commandUI: { window: (...args) => windows.push(args) },
    box_select: (...args) => { boxes.push(args); return { count: 0 }; },
    select_entity_at_point: (...args) => { picks.push(args); return { selected: false }; },
    runtimeFeatureFlags: { selectionWorker: false },
    enqueueSelectionPreviewRequest: () => false,
    preview_box_select: () => ({ count: 0 }),
    cancelSelectionPreviewRequest: noop, clear_preselect_highlights: noop,
    clearBoxSelectPreview: noop, drawBoxSelectPreview: noop,
    scheduleRenderFrame: noop, requestRender: noop, debugLog: noop, selectionDebugBreak: noop,
    updateSnapUI: noop, drawSnapMarker: noop, drawPreview: noop,
    addToHistory: noop, showMessage: noop, setStatusText: noop,
    MouseEvent: class MouseEvent { constructor(type, options) { Object.assign(this, { type }, options); } },
  });
  vm.runInContext(handlers, context);
  return { overlay, window, frames, timers, windows, boxes, picks, zoomSteps, context };
}

test("tracking acquires at rest and a move, canvas exit or command change cancels stale timers", () => {
  const {overlay, frames, timers, context} = setup({command:true});
  const calls = [];
  context.app.drafting_cursor = (x,y,shift) => {
    calls.push([x,y,shift]);
    return {x,y,waitMs:405};
  };
  const move = {clientX:60,clientY:65,shiftKey:true};
  overlay.emit("mousemove",move);
  frames.shift()();
  assert.deepEqual(calls,[[100,-90,true]]);
  assert.deepEqual([...timers.values()],[405]);
  const [acquire] = timers.keys();
  timers.delete(acquire);
  acquire();
  frames.shift()();
  assert.deepEqual(calls[1],calls[0]);
  overlay.emit("mousemove",move);
  assert.equal(timers.size,0);
  frames.shift()();
  overlay.emit("mouseleave");
  assert.equal(timers.size,0);
  overlay.emit("mousemove",move);
  frames.shift()();
  context.cancelSelectionGesture();
  assert.equal(timers.size,0);
});

test("a command selection drag reaches command_window before any RAF", () => {
  const state = setup({ command: true, selecting: true });
  state.overlay.emit("mousedown", { clientX: 30, clientY: 40 });
  state.overlay.emit("mousemove", { clientX: 60, clientY: 65, buttons: 1 });
  state.overlay.emit("mouseup", { clientX: 80, clientY: 90 });
  assert.equal(state.windows.length, 1);
  assert.deepEqual(JSON.parse(JSON.stringify(state.windows[0])), [
    { x: 40, y: -40 }, { x: 140, y: -140 }, false,
  ]);
  assert.equal(state.picks.length, 0);
  assert.equal(state.context.pendingMouseMove, null);
  state.frames.forEach((frame) => frame());
  assert.equal(state.windows.length, 1);
});

test("a command selection drag also starts during normal RAF processing", () => {
  const state = setup({ command: true, selecting: true });
  state.overlay.emit("mousedown", { clientX: 80, clientY: 90 });
  state.overlay.emit("mousemove", { clientX: 50, clientY: 60, buttons: 1 });
  state.frames.shift()();
  state.overlay.emit("mouseup", { clientX: 30, clientY: 40 });
  assert.equal(state.windows.length, 1);
  assert.deepEqual(JSON.parse(JSON.stringify(state.windows[0])), [
    { x: 140, y: -140 }, { x: 40, y: -40 }, true,
  ]);
});

test("idle drag commits the release coordinates and preserves its modifier", () => {
  const state = setup();
  state.overlay.emit("mousedown", { clientX: 30, clientY: 40, shiftKey: true });
  state.overlay.emit("mousemove", { clientX: 50, clientY: 55, buttons: 1 });
  state.frames.shift()();
  state.overlay.emit("mouseup", { clientX: 80, clientY: 90, shiftKey: true });
  assert.deepEqual(state.boxes[0].slice(1), [40, -40, 140, -140, "window", "add"]);
  assert.equal(state.picks.length, 0);
});

test("outside release does not suppress the next command point gesture", () => {
  const state = setup({ command: true, selecting: true });
  state.overlay.emit("mousedown", { clientX: 30, clientY: 40 });
  state.window.emit("mouseup", { target: {}, clientX: 80, clientY: 90 });
  assert.equal(state.windows.length, 1);
  state.context.commandSelectionPrompt = false;
  state.overlay.emit("mousedown", { clientX: 100, clientY: 110 });
  assert.equal(state.context.suppressCommandClick, false);
});

test("ordinary point-input prompts do not become selection drags", () => {
  const state = setup({ command: true, selecting: false });
  state.overlay.emit("mousedown", { clientX: 30, clientY: 40 });
  state.overlay.emit("mouseup", { clientX: 80, clientY: 90 });
  assert.equal(state.windows.length, 0);
  assert.equal(state.boxes.length, 0);
});

test("Realtime zoom forwards backing-store deltas including the final release", () => {
  const state = setup({ command: true, realtime: true });
  state.overlay.emit("mousedown", { clientX: 30, clientY: 40 });
  state.overlay.emit("mousemove", { clientX: 30, clientY: 60, buttons: 1 });
  state.overlay.emit("mouseup", { clientX: 30, clientY: 70 });
  assert.deepEqual(state.zoomSteps, [40, 20]);
  assert.equal(state.windows.length, 0);
  assert.equal(state.boxes.length, 0);
  assert.equal(state.frames.length, 0);
});

test("Realtime zoom stops on outside release or blur without a sticky drag", () => {
  for (const ending of ["mouseup", "blur"]) {
    const state = setup({ command: true, realtime: true });
    state.overlay.emit("mousedown", { clientX: 30, clientY: 40 });
    state.window.emit(ending, { target: {}, clientX: 30, clientY: 60 });
    const before = [...state.zoomSteps];
    state.overlay.emit("mousemove", { clientX: 30, clientY: 100, buttons: 1 });
    assert.deepEqual(state.zoomSteps, before);
  }
});

test("mirrored world X and unequal canvas scales do not reverse the screen window", () => {
  const state = setup();
  const modes = [];
  state.context.clientToCanvasPoint = (_,x,y) => ({x:x*2,y:y*3});
  state.context.screen_to_world = (_,x,y) => ({x:(x-y)/Math.SQRT2,y:-(x+y)/Math.SQRT2});
  state.context.preview_box_select = (...args) => { modes.push(args[5]); return {count:1}; };
  state.overlay.emit("mousedown", {clientX:30,clientY:40});
  state.overlay.emit("mousemove", {clientX:80,clientY:120,buttons:1});
  state.frames.shift()();
  state.overlay.emit("mouseup", {clientX:80,clientY:120});
  assert.deepEqual(modes, ["window"]);
  assert.equal(state.boxes[0][5],"window");
  assert.ok(state.boxes[0][3] < state.boxes[0][1]);
});
