import { describe, expect, it } from "vitest";

import { createRuntime, isTauriEnvironment } from "./index";

describe("cad runtime adapter", () => {
  it("detects web environment when __TAURI__ is absent", () => {
    expect(isTauriEnvironment({})).toBe(false);

    const runtime = createRuntime({});
    expect(runtime.getPlatform()).toBe("web");
  });

  it("detects tauri environment when __TAURI__ exists", () => {
    expect(isTauriEnvironment({ __TAURI__: {} })).toBe(true);

    const runtime = createRuntime({ __TAURI__: {} });
    expect(runtime.getPlatform()).toBe("tauri");
  });
});
