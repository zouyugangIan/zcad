import { describe, expect, it } from "vitest";

import { resolveParallelMode } from "./parallelMode";

describe("parallel mode resolver", () => {
  it("prefers threads over worker/main", () => {
    expect(
      resolveParallelMode({
        platform: "web",
        webgpu: true,
        webgl2: true,
        wasmThreads: true,
        worker: true,
        sharedArrayBuffer: true
      })
    ).toBe("threads");
  });

  it("falls back to worker when threads unavailable", () => {
    expect(
      resolveParallelMode({
        platform: "web",
        webgpu: false,
        webgl2: true,
        wasmThreads: false,
        worker: true,
        sharedArrayBuffer: false
      })
    ).toBe("worker");
  });

  it("falls back to main when no worker", () => {
    expect(
      resolveParallelMode({
        platform: "web",
        webgpu: false,
        webgl2: false,
        wasmThreads: false,
        worker: false,
        sharedArrayBuffer: false
      })
    ).toBe("main");
  });
});
