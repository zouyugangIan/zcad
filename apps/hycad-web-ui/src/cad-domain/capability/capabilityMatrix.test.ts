import { describe, expect, it } from "vitest";

import { detectCapabilityMatrix } from "./capabilityMatrix";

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
});
