import { describe, expect, it } from "vitest";

import {
  detectCapabilityMatrix,
  markRuntimeGpuDeviceLost,
  probeRuntimeGpuSignal,
} from "./capabilityMatrix";

describe("capability matrix", () => {
  it("returns a matrix with stable shape", () => {
    const matrix = detectCapabilityMatrix("web");
    expect(matrix.platform).toBe("web");
    expect(typeof matrix.webgpu).toBe("boolean");
    expect(typeof matrix.webgl2).toBe("boolean");
    expect(typeof matrix.wasmThreads).toBe("boolean");
    expect(typeof matrix.worker).toBe("boolean");
    expect(typeof matrix.sharedArrayBuffer).toBe("boolean");
  });

  it("reports adapter-missing state when webgpu exists but requestAdapter returns null", async () => {
    const signal = await probeRuntimeGpuSignal({
      webgpuSupported: true,
      requestAdapter: async () => null,
      now: () => 100,
    });

    expect(signal.status).toBe("webgpu_available_but_no_adapter");
    expect(signal.adapterAvailable).toBe(false);
    expect(signal.deviceLost).toBe(false);
    expect(signal.lastUpdatedMs).toBe(100);
  });

  it("marks device lost with stable timestamp and reason", async () => {
    const initial = await probeRuntimeGpuSignal({
      webgpuSupported: true,
      requestAdapter: async () => ({}),
    });

    const lost = markRuntimeGpuDeviceLost(initial, "gpu_reset", () => 4200);

    expect(lost.status).toBe("device_lost");
    expect(lost.deviceLost).toBe(true);
    expect(lost.lossReason).toBe("gpu_reset");
    expect(lost.lastUpdatedMs).toBe(4200);
  });
});
