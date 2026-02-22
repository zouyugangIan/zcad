import { describe, expect, it } from "vitest";

import { createRuntimeGpuSignal } from "./capabilityMatrix";
import {
  createRuntimeFallbackTelemetry,
  createRuntimeRecoveryWindow,
  resolveParallelMode,
  resolveRuntimeCompatibilityProfile,
  RuntimePolicyLatch,
} from "./parallelMode";

describe("parallel mode resolver", () => {
  const webCapability = {
    platform: "web" as const,
    webgpu: true,
    webgl2: true,
    wasmThreads: true,
    worker: true,
    sharedArrayBuffer: true,
  };

  it("prefers threads over worker/main", () => {
    expect(
      resolveParallelMode({
        ...webCapability,
      }),
    ).toBe("threads");
  });

  it("falls back to worker when threads unavailable", () => {
    expect(
      resolveParallelMode({
        ...webCapability,
        webgpu: false,
        wasmThreads: false,
        sharedArrayBuffer: false,
      }),
    ).toBe("worker");
  });

  it("falls back to main when no worker", () => {
    expect(
      resolveParallelMode({
        ...webCapability,
        webgpu: false,
        webgl2: false,
        wasmThreads: false,
        worker: false,
        sharedArrayBuffer: false,
      }),
    ).toBe("main");
  });

  it("builds a webgpu-first profile when adapter is available", () => {
    const profile = resolveRuntimeCompatibilityProfile({
      capability: webCapability,
      gpuSignal: createRuntimeGpuSignal({
        status: "webgpu_ready",
        adapterAvailable: true,
      }),
      now: () => 11,
    });

    expect(profile.profileId).toBe("webgpu_primary");
    expect(profile.backend).toBe("webgpu");
    expect(profile.aaProfile).toBe("msaa");
    expect(profile.selectionOverlay).toBe("full");
    expect(profile.selectionWorker).toBe("enabled");
    expect(profile.fallbackReason).toBe("none");
    expect(profile.appliedAtMs).toBe(11);
  });

  it("falls back to gl with deterministic telemetry when adapter is missing", () => {
    const signal = createRuntimeGpuSignal({
      status: "webgpu_available_but_no_adapter",
      adapterAvailable: false,
    });
    const profile = resolveRuntimeCompatibilityProfile({
      capability: webCapability,
      gpuSignal: signal,
      now: () => 77,
    });
    const telemetry = createRuntimeFallbackTelemetry(profile, signal);
    const recoveryWindow = createRuntimeRecoveryWindow(profile);

    expect(profile.profileId).toBe("gl_fallback");
    expect(profile.backend).toBe("gl");
    expect(profile.aaProfile).toBe("post_aa");
    expect(profile.fallbackReason).toBe("webgpu_available_but_no_adapter");
    expect(telemetry).toEqual({
      event: "runtime.backend_fallback",
      backend: "gl",
      aa_profile: "post_aa",
      fallback_reason: "webgpu_available_but_no_adapter",
      adapter_status: "webgpu_available_but_no_adapter",
      at_ms: 77,
    });
    expect(recoveryWindow).toEqual({
      reason: "webgpu_available_but_no_adapter",
      backend: "gl",
      startedAtMs: 77,
      deadlineMs: 2077,
    });
  });

  it("falls back to safe mode when device is lost and webgl2 is unavailable", () => {
    const profile = resolveRuntimeCompatibilityProfile({
      capability: {
        ...webCapability,
        webgl2: false,
      },
      gpuSignal: createRuntimeGpuSignal({
        status: "device_lost",
        deviceLost: true,
        adapterAvailable: false,
      }),
      now: () => 222,
    });

    expect(profile.profileId).toBe("safe_mode");
    expect(profile.backend).toBe("safe");
    expect(profile.aaProfile).toBe("off");
    expect(profile.selectionOverlay).toBe("disabled");
    expect(profile.selectionWorker).toBe("disabled");
    expect(profile.fallbackReason).toBe("device_lost");
  });

  it("applies runtime profile exactly once through the latch", () => {
    const latch = new RuntimePolicyLatch();
    const first = latch.applyOnce({
      capability: {
        ...webCapability,
        webgpu: false,
        wasmThreads: false,
      },
      now: () => 10,
    });

    const second = latch.applyOnce({
      capability: webCapability,
      gpuSignal: createRuntimeGpuSignal({
        status: "webgpu_ready",
        adapterAvailable: true,
      }),
      now: () => 99,
    });

    expect(first).toBe(second);
    expect(second.backend).toBe("gl");
    expect(second.appliedAtMs).toBe(10);
  });
});
