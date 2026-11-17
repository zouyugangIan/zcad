import { normalizeWasmValue } from "./wasm_value.js";

export function createSelectionPreviewController(options) {
  const state = {
    worker: null,
    workerReady: false,
    generation: 0,
    appliedGeneration: 0,
    cancelledGeneration: 0,
    inFlight: null,
    pending: null,
    snapshotVersion: 0,
    snapshotSignature: "",
    snapshotTimer: null,
    telemetry: {
      lastElapsedMs: 0,
      lastCount: 0,
    },
  };

  function getSnapshotSignature(snapshot) {
    const entities = snapshot && Array.isArray(snapshot.entities) ? snapshot.entities : [];
    const count = entities.length;
    if (count === 0) {
      return "0";
    }
    const firstId = entities[0] && entities[0].id ? entities[0].id : "";
    const lastId =
      entities[count - 1] && entities[count - 1].id ? entities[count - 1].id : "";
    return `${count}:${firstId}:${lastId}`;
  }

  function packSnapshot(snapshot) {
    const entities = snapshot && Array.isArray(snapshot.entities) ? snapshot.entities : [];
    const ids = new Array(entities.length);
    const bounds = new Float64Array(entities.length * 4);

    for (let i = 0; i < entities.length; i += 1) {
      const entity = entities[i] || {};
      ids[i] = entity.id || "";
      bounds[i * 4 + 0] = Number(entity.min_x) || 0;
      bounds[i * 4 + 1] = Number(entity.min_y) || 0;
      bounds[i * 4 + 2] = Number(entity.max_x) || 0;
      bounds[i * 4 + 3] = Number(entity.max_y) || 0;
    }

    return { ids, bounds };
  }

  function ensureWorker() {
    if (!window.Worker) {
      return null;
    }

    if (state.worker) {
      return state.worker;
    }

    const worker = options.createWorker();
    worker.onmessage = (event) => {
      const payload = event.data || {};

      if (payload.type === "ready") {
        state.workerReady = true;
        flushPreviewRequest();
        return;
      }

      if (payload.type === "preview_result") {
        const request = state.inFlight;
        // A cancelled drag can finish after a new drag has already started.
        if (!request || payload.generation !== request.generation) return;
        state.inFlight = null;
        applyPreviewResult(payload, request);
        flushPreviewRequest();
      }
    };

    worker.onerror = (error) => {
      console.error("[SELECT-WORKER] Worker error:", error);
      state.workerReady = false;
      state.inFlight = null;
      state.pending = null;
      state.worker = null;
    };

    worker.onmessageerror = (error) => {
      console.error("[SELECT-WORKER] Message error:", error);
    };

    state.worker = worker;
    return state.worker;
  }

  function flushPreviewRequest() {
    if (!state.pending || state.inFlight) {
      return;
    }

    const worker = ensureWorker();
    if (!worker || !state.workerReady) {
      return;
    }

    const req = state.pending;
    state.pending = null;
    state.inFlight = req;
    worker.postMessage({
      type: "preview",
      generation: req.generation,
      mode: req.mode,
      rect: req.rect,
    });
  }

  function applyPreviewResult(payload, request) {
    const generation = payload.generation || 0;
    if (generation <= state.appliedGeneration || generation !== state.generation) {
      return;
    }
    state.appliedGeneration = generation;

    if (!options.isReady()) {
      return;
    }

    try {
      const started = performance.now();
      // AABB candidates cannot decide crossing selection. Always ask the
      // canonical runtime to apply the precise preview for this request.
      const result = normalizeWasmValue(options.applyPreview(request.rect, request.mode));
      state.telemetry.lastElapsedMs = (payload.elapsed_ms || 0) + performance.now() - started;
      state.telemetry.lastCount = Number(result?.count) || 0;
      options.scheduleRender();
      const modeLabel = request.mode === "crossing" ? "Crossing" : "Window";
      options.setStatusText(`${modeLabel}: ${state.telemetry.lastCount}`);
    } catch (error) {
      console.warn("[SELECT-WORKER] Failed to apply preview IDs:", error);
    }
  }

  function syncSnapshot(reason = "manual", force = false) {
    if (!options.isReady()) {
      return;
    }

    const worker = ensureWorker();
    if (!worker) {
      return;
    }

    try {
      const snapshot = normalizeWasmValue(options.getSnapshot()) || { entities: [] };
      const signature = getSnapshotSignature(snapshot);
      if (!force && signature === state.snapshotSignature) {
        return;
      }

      state.snapshotSignature = signature;
      state.snapshotVersion += 1;
      const type = state.workerReady ? "update" : "init";
      const packed = packSnapshot(snapshot);
      worker.postMessage(
        {
          type,
          version: state.snapshotVersion,
          request_id: reason,
          ids: packed.ids,
          bounds: packed.bounds,
        },
        [packed.bounds.buffer],
      );
    } catch (error) {
      console.warn("[SELECT-WORKER] Snapshot sync failed:", error);
    }
  }

  function scheduleSnapshot(reason = "deferred", force = false) {
    if (state.snapshotTimer) {
      clearTimeout(state.snapshotTimer);
    }

    state.snapshotTimer = setTimeout(() => {
      state.snapshotTimer = null;
      syncSnapshot(reason, force);
    }, 80);
  }

  function enqueuePreview(rect, mode) {
    const worker = ensureWorker();
    if (!worker || !state.workerReady) {
      return false;
    }

    state.pending = {
      generation: ++state.generation,
      mode,
      rect: { ...rect },
    };
    flushPreviewRequest();
    return true;
  }

  function cancelPreview() {
    state.pending = null;
    state.inFlight = null;

    // Invalidate in-flight responses from prior drag sessions so they cannot
    // re-apply stale preselection highlights after pointer release/cancel.
    state.generation += 1;
    state.appliedGeneration = state.generation;
    state.cancelledGeneration = state.generation;

    const worker = ensureWorker();
    if (worker && state.workerReady) {
      worker.postMessage({
        type: "cancel",
        generation: state.cancelledGeneration,
      });
    }
  }

  function getTelemetry() {
    return {
      lastElapsedMs: state.telemetry.lastElapsedMs,
      lastCount: state.telemetry.lastCount,
    };
  }

  return {
    scheduleSnapshot,
    enqueuePreview,
    cancelPreview,
    getTelemetry,
  };
}
