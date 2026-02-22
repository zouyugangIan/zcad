import type { RuntimePlatform } from "../../cad-runtime/CadRuntime";

export interface CapabilityMatrix {
  platform: RuntimePlatform;
  webgpu: boolean;
  webgl2: boolean;
  wasmThreads: boolean;
  worker: boolean;
  sharedArrayBuffer: boolean;
}

export type RuntimeGpuStatus =
  | "unknown"
  | "webgpu_ready"
  | "webgpu_available_but_no_adapter"
  | "webgpu_unavailable"
  | "device_lost";

export interface RuntimeGpuSignal {
  status: RuntimeGpuStatus;
  adapterAvailable: boolean | null;
  deviceLost: boolean;
  lastUpdatedMs: number;
  lossReason?: string;
}

export interface RuntimeGpuProbeOptions {
  now?: () => number;
  webgpuSupported?: boolean;
  requestAdapter?: (() => Promise<unknown>) | null;
}

interface NavigatorWithGpu extends Navigator {
  gpu?: {
    requestAdapter?: () => Promise<unknown>;
  };
}

function supportsWebGpu(): boolean {
  const nav = navigator as Navigator & { gpu?: unknown };
  return typeof nav.gpu !== "undefined";
}

function supportsWebGl2(): boolean {
  if (
    typeof navigator !== "undefined" &&
    navigator.userAgent.includes("jsdom")
  ) {
    return false;
  }

  try {
    const canvas = document.createElement("canvas");
    return canvas.getContext("webgl2") !== null;
  } catch {
    return false;
  }
}

function supportsWasmThreads(): boolean {
  return (
    typeof SharedArrayBuffer !== "undefined" &&
    typeof Atomics !== "undefined" &&
    typeof Worker !== "undefined" &&
    (self as Window & { crossOriginIsolated?: boolean }).crossOriginIsolated ===
      true
  );
}

export function detectCapabilityMatrix(
  platform: RuntimePlatform,
): CapabilityMatrix {
  return {
    platform,
    webgpu: supportsWebGpu(),
    webgl2: supportsWebGl2(),
    wasmThreads: supportsWasmThreads(),
    worker: typeof Worker !== "undefined",
    sharedArrayBuffer: typeof SharedArrayBuffer !== "undefined",
  };
}

export function createRuntimeGpuSignal(
  overrides: Partial<RuntimeGpuSignal> = {},
): RuntimeGpuSignal {
  const now = Date.now();
  return {
    status: overrides.status ?? "unknown",
    adapterAvailable: overrides.adapterAvailable ?? null,
    deviceLost: overrides.deviceLost ?? false,
    lastUpdatedMs: overrides.lastUpdatedMs ?? now,
    lossReason: overrides.lossReason,
  };
}

export async function probeRuntimeGpuSignal(
  options: RuntimeGpuProbeOptions = {},
): Promise<RuntimeGpuSignal> {
  const now = options.now ?? Date.now;
  const webgpuSupported =
    typeof options.webgpuSupported === "boolean"
      ? options.webgpuSupported
      : supportsWebGpu();

  if (!webgpuSupported) {
    return createRuntimeGpuSignal({
      status: "webgpu_unavailable",
      adapterAvailable: null,
      deviceLost: false,
      lastUpdatedMs: now(),
    });
  }

  const requestAdapter =
    options.requestAdapter ??
    (navigator as NavigatorWithGpu).gpu?.requestAdapter?.bind(
      (navigator as NavigatorWithGpu).gpu,
    );

  if (!requestAdapter) {
    return createRuntimeGpuSignal({
      status: "webgpu_available_but_no_adapter",
      adapterAvailable: false,
      deviceLost: false,
      lastUpdatedMs: now(),
    });
  }

  try {
    const adapter = await requestAdapter();
    return createRuntimeGpuSignal({
      status: adapter ? "webgpu_ready" : "webgpu_available_but_no_adapter",
      adapterAvailable: adapter !== null,
      deviceLost: false,
      lastUpdatedMs: now(),
    });
  } catch {
    return createRuntimeGpuSignal({
      status: "webgpu_available_but_no_adapter",
      adapterAvailable: false,
      deviceLost: false,
      lastUpdatedMs: now(),
    });
  }
}

export function markRuntimeGpuDeviceLost(
  signal: RuntimeGpuSignal,
  lossReason = "device_lost",
  now: () => number = Date.now,
): RuntimeGpuSignal {
  return {
    ...signal,
    status: "device_lost",
    deviceLost: true,
    lossReason,
    lastUpdatedMs: now(),
  };
}
