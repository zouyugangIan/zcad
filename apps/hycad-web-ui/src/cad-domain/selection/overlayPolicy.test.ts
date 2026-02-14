import { describe, expect, it } from "vitest";

import { resolveOverlayMode } from "./overlayPolicy";

describe("selection overlay policy", () => {
  const baseCapability = {
    platform: "web" as const,
    webgpu: true,
    webgl2: true,
    wasmThreads: true,
    worker: true,
    sharedArrayBuffer: true
  };

  it("returns disabled when user turns it off", () => {
    expect(
      resolveOverlayMode({
        capability: baseCapability,
        entityCount: 100,
        userEnabled: false
      })
    ).toBe("disabled");
  });

  it("degrades when webgpu is unavailable", () => {
    expect(
      resolveOverlayMode({
        capability: { ...baseCapability, webgpu: false },
        entityCount: 100,
        userEnabled: true
      })
    ).toBe("degraded");
  });

  it("disables large-scene overlay without webgl2", () => {
    expect(
      resolveOverlayMode({
        capability: { ...baseCapability, webgl2: false },
        entityCount: 25_000,
        userEnabled: true
      })
    ).toBe("disabled");
  });
});
