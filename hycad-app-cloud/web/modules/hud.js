export async function collectRuntimeCapabilityMatrix(options = {}) {
  const matrix = {
    timestampQuery: false,
    loaf: false,
    measureUserAgentSpecificMemory:
      typeof performance?.measureUserAgentSpecificMemory === "function",
    sharedArrayBuffer: typeof SharedArrayBuffer === "function",
    offscreenCanvas: typeof OffscreenCanvas === "function",
    crossOriginIsolated: !!window.crossOriginIsolated,
  };

  try {
    const supported = PerformanceObserver.supportedEntryTypes || [];
    matrix.loaf = supported.includes("long-animation-frame");
  } catch (_error) {
    matrix.loaf = false;
  }

  const adapter = options.gpuAdapter || null;
  if (adapter && adapter.features && typeof adapter.features.has === "function") {
    matrix.timestampQuery = adapter.features.has("timestamp-query");
  }

  return matrix;
}

export function createPerfHudController(options = {}) {
  const historyMaxSamples = Number(options.historyMaxSamples || 120);
  const systemMemorySampleIntervalMs = Number(
    options.systemMemorySampleIntervalMs || 15000,
  );
  const loafWindowMs = Number(options.loafWindowMs || 30000);
  const defaultMetrics = Array.isArray(options.defaultMetrics)
    ? options.defaultMetrics
    : ["fps", "cpu", "gpu", "mem", "health"];

  const state = {
    enabledMetrics: new Set(defaultMetrics),
    fpsHistory: [],
    frameMsHistory: [],
    renderMsHistory: [],
    memoryHistory: [],
    systemMemoryMB: null,
    systemMemorySupported:
      typeof performance.measureUserAgentSpecificMemory === "function" &&
      window.isSecureContext,
    systemMemoryUnavailableReason: "",
    systemMemoryPending: false,
    lastSystemMemorySample: 0,
    loafSupported: false,
    loafCount30s: 0,
    loafLastMs: 0,
  };

  const loafEvents = [];
  let loafObserver = null;

  function pushPerfSample(target, value) {
    if (!Number.isFinite(value)) {
      return;
    }
    target.push(value);
    if (target.length > historyMaxSamples) {
      target.shift();
    }
  }

  function percentileOf(values, percentile) {
    if (!values.length) return 0;
    const sorted = [...values].sort((a, b) => a - b);
    const rank = Math.max(
      0,
      Math.min(sorted.length - 1, Math.floor(percentile * (sorted.length - 1))),
    );
    return sorted[rank];
  }

  function formatPerfNumber(value, digits = 1, fallback = "--") {
    if (!Number.isFinite(value)) {
      return fallback;
    }
    return value.toFixed(digits);
  }

  function setupPerformanceControls(controls) {
    if (!controls) {
      return;
    }

    controls.querySelectorAll(".perf-toggle").forEach((btn) => {
      btn.addEventListener("click", () => {
        const metric = btn.dataset.metric;
        if (!metric) return;

        if (state.enabledMetrics.has(metric)) {
          state.enabledMetrics.delete(metric);
          btn.classList.remove("active");
        } else {
          state.enabledMetrics.add(metric);
          btn.classList.add("active");
        }
      });
    });
  }

  function setupLongAnimationFrameObserver() {
    if (!("PerformanceObserver" in window)) {
      return;
    }

    const supported = PerformanceObserver.supportedEntryTypes || [];
    if (!supported.includes("long-animation-frame")) {
      return;
    }

    try {
      loafObserver = new PerformanceObserver((list) => {
        const now = performance.now();
        for (const entry of list.getEntries()) {
          loafEvents.push({ t: now, d: entry.duration });
        }

        while (loafEvents.length && now - loafEvents[0].t > loafWindowMs) {
          loafEvents.shift();
        }

        state.loafSupported = true;
        state.loafCount30s = loafEvents.length;
        state.loafLastMs = loafEvents.length ? loafEvents[loafEvents.length - 1].d : 0;
      });
      loafObserver.observe({ type: "long-animation-frame", buffered: true });
    } catch (_error) {
      loafObserver = null;
    }
  }

  function requestSystemMemorySample(now) {
    if (!state.systemMemorySupported) return;
    if (state.systemMemoryPending) return;
    if (now - state.lastSystemMemorySample < systemMemorySampleIntervalMs) {
      return;
    }

    state.systemMemoryPending = true;
    let sampler;
    try {
      sampler = performance.measureUserAgentSpecificMemory();
    } catch (error) {
      state.systemMemorySupported = false;
      state.systemMemoryUnavailableReason = classifyMemoryUnavailableReason(error);
      state.systemMemoryPending = false;
      state.lastSystemMemorySample = now;
      return;
    }

    Promise.resolve(sampler)
      .then((result) => {
        if (result && Number.isFinite(result.bytes)) {
          state.systemMemoryMB = result.bytes / 1048576;
        }
      })
      .catch((error) => {
        state.systemMemorySupported = false;
        state.systemMemoryUnavailableReason = classifyMemoryUnavailableReason(error);
      })
      .finally(() => {
        state.systemMemoryPending = false;
        state.lastSystemMemorySample = now;
      });
  }

  function classifyMemoryUnavailableReason(error) {
    if (!window.isSecureContext) {
      return "insecure-context";
    }
    if (!window.crossOriginIsolated) {
      return "cross-origin-isolation";
    }
    if (error && typeof error.name === "string" && error.name.trim() !== "") {
      return error.name;
    }
    return "unsupported";
  }

  function buildPerformanceSummary(snapshot) {
    const enabled = state.enabledMetrics;
    const parts = [];

    if (enabled.has("fps")) {
      parts.push(
        `FPS ${snapshot.fps} (min ${snapshot.fpsMin}, max ${snapshot.fpsMax}, 1%low ${snapshot.fpsLow1})`,
      );
    }

    if (enabled.has("cpu")) {
      let cpuPart = `CPU frame ${snapshot.frameMs}ms / render ${snapshot.renderMs}ms`;
      if (snapshot.loafSupported) {
        cpuPart += ` | LoAF30s ${snapshot.loafCount30s}`;
        if (snapshot.loafLastMs > 0) {
          cpuPart += ` (last ${formatPerfNumber(snapshot.loafLastMs, 1, "0.0")}ms)`;
        }
      }
      parts.push(cpuPart);
    }

    if (enabled.has("gpu")) {
      let gpuPart = `${snapshot.gpuMode} ${snapshot.gpuPipelines} ${snapshot.gpuMsaa}`;
      if (snapshot.gpuFrameMs !== null) {
        gpuPart += ` | GPU ${snapshot.gpuFrameMs}ms`;
        if (
          snapshot.gpuBaseMs !== null &&
          snapshot.gpuOverlayMs !== null &&
          snapshot.gpuTextMs !== null
        ) {
          gpuPart += ` (B${snapshot.gpuBaseMs}/O${snapshot.gpuOverlayMs}/T${snapshot.gpuTextMs})`;
        }
      } else if (snapshot.gpuTimingSupported) {
        gpuPart += " | GPU TS pending";
      }
      if (snapshot.degradedMode) {
        gpuPart += " | DEGRADED";
      }
      parts.push(gpuPart);
    }

    if (snapshot.recoveryErrors > 0) {
      parts.push(`REC ${snapshot.recoveryAction} #${snapshot.recoveryErrors}`);
    }

    if ((snapshot.recoveryDeviceLost || 0) > 0 || (snapshot.recoveryUncaptured || 0) > 0) {
      parts.push(
        `GPUERR L${snapshot.recoveryDeviceLost || 0}/U${snapshot.recoveryUncaptured || 0}`,
      );
    }

    if (enabled.has("mem")) {
      let memPart = `MEM JS ${snapshot.jsMemoryMB}MB`;
      if (snapshot.systemMemoryMB !== null) {
        memPart += ` | SYS ${snapshot.systemMemoryMB}MB`;
      } else if (snapshot.systemMemorySupported === false) {
        memPart += " | MEM-SYS unavailable";
      }
      parts.push(memPart);
    }

    if (enabled.has("text")) {
      let textPart = `TEXT key ${snapshot.textKey}/${snapshot.textRendered} atlas ${snapshot.textAtlas} ${snapshot.textMode}`;
      if (Number.isFinite(snapshot.glyphMissCount)) {
        textPart += ` miss ${snapshot.glyphMissCount}`;
      }
      if (Number.isFinite(snapshot.glyphResolveMissCount)) {
        textPart += ` resolve ${snapshot.glyphResolveMissCount}`;
      }
      if (Number.isFinite(snapshot.glyphMissRate)) {
        textPart += ` (${formatPerfNumber(snapshot.glyphMissRate * 100, 2, "0.00")}%)`;
      }
      parts.push(textPart);
    }

    if (enabled.has("geo")) {
      parts.push(
        `GEO L${snapshot.geoLines} C${snapshot.geoCircles} T${snapshot.geoTexts} Tri${snapshot.geoTris}`,
      );
    }

    if (enabled.has("health")) {
      parts.push(`HEALTH ${snapshot.healthScore}`);
    }

    if (!parts.length) {
      return "Metrics hidden";
    }

    return parts.join(" | ");
  }

  function updateHealthBoard(boardElement, snapshot) {
    if (!boardElement) {
      return;
    }
    boardElement.textContent =
      `HEALTH ${snapshot.healthScore} | black ${snapshot.blackFrameRate}% | ` +
      `recovery ${snapshot.recoveryLatencyMs}ms | LoAF30s ${snapshot.loafCount30s} | cmdFail ${snapshot.commandFailureRate}%`;
  }

  return {
    state,
    pushPerfSample,
    percentileOf,
    formatPerfNumber,
    setupPerformanceControls,
    setupLongAnimationFrameObserver,
    requestSystemMemorySample,
    buildPerformanceSummary,
    updateHealthBoard,
  };
}
