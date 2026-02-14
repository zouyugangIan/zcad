import type { RuntimePlatform } from "../../cad-runtime/CadRuntime";

export interface CapabilityMatrix {
  platform: RuntimePlatform;
  webgpu: boolean;
  webgl2: boolean;
  wasmThreads: boolean;
  worker: boolean;
  sharedArrayBuffer: boolean;
}

function supportsWebGpu(): boolean {
  const nav = navigator as Navigator & { gpu?: unknown };
  return typeof nav.gpu !== "undefined";
}

function supportsWebGl2(): boolean {
  if (typeof navigator !== "undefined" && navigator.userAgent.includes("jsdom")) {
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
    (self as Window & { crossOriginIsolated?: boolean }).crossOriginIsolated === true
  );
}

export function detectCapabilityMatrix(platform: RuntimePlatform): CapabilityMatrix {
  return {
    platform,
    webgpu: supportsWebGpu(),
    webgl2: supportsWebGl2(),
    wasmThreads: supportsWasmThreads(),
    worker: typeof Worker !== "undefined",
    sharedArrayBuffer: typeof SharedArrayBuffer !== "undefined"
  };
}
