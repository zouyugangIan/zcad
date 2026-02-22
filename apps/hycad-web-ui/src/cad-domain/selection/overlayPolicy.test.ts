import { describe, expect, it } from "vitest";

import { resolveRuntimeCompatibilityProfile } from "../capability/parallelMode";
import {
  resolveOverlayMode,
  resolveSelectionRollbackPolicy,
} from "./overlayPolicy";

describe("selection overlay policy", () => {
  const baseCapability = {
    platform: "web" as const,
    webgpu: true,
    webgl2: true,
    wasmThreads: true,
    worker: true,
    sharedArrayBuffer: true,
  };

  it("returns disabled when user turns it off", () => {
    expect(
      resolveOverlayMode({
        capability: baseCapability,
        entityCount: 100,
        userEnabled: false,
      }),
    ).toBe("disabled");
  });

  it("degrades when webgpu is unavailable", () => {
    expect(
      resolveOverlayMode({
        capability: { ...baseCapability, webgpu: false },
        entityCount: 100,
        userEnabled: true,
      }),
    ).toBe("degraded");
  });

  it("disables large-scene overlay without webgl2", () => {
    expect(
      resolveOverlayMode({
        capability: { ...baseCapability, webgl2: false },
        entityCount: 25_000,
        userEnabled: true,
      }),
    ).toBe("disabled");
  });

  it("forces overlay/worker rollback on gl fallback profiles", () => {
    const glProfile = resolveRuntimeCompatibilityProfile({
      capability: {
        ...baseCapability,
        webgpu: false,
        wasmThreads: false,
      },
      now: () => 1,
    });

    expect(
      resolveSelectionRollbackPolicy({
        capability: {
          ...baseCapability,
          webgpu: false,
          wasmThreads: false,
        },
        runtimeProfile: glProfile,
        entityCount: 2000,
        userOverlayEnabled: true,
        userWorkerEnabled: true,
      }),
    ).toEqual({
      overlayMode: "disabled",
      workerMode: "disabled",
      rollbackReasons: ["backend_gl_forced_rollback"],
    });
  });

  it("keeps webgpu overlay active while honoring runtime worker disable", () => {
    const webgpuProfile = resolveRuntimeCompatibilityProfile({
      capability: {
        ...baseCapability,
        worker: false,
        wasmThreads: false,
      },
      now: () => 2,
    });

    expect(
      resolveSelectionRollbackPolicy({
        capability: {
          ...baseCapability,
          worker: false,
          wasmThreads: false,
        },
        runtimeProfile: webgpuProfile,
        entityCount: 500,
        userOverlayEnabled: true,
        userWorkerEnabled: true,
      }),
    ).toEqual({
      overlayMode: "full",
      workerMode: "disabled",
      rollbackReasons: ["runtime_profile_disabled_worker"],
    });
  });
});
