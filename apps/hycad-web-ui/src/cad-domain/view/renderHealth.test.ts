import { describe, expect, it } from "vitest";

import { createRenderHealth, reportFrame } from "./renderHealth";

describe("render health", () => {
  it("aggregates fps/render/error metrics", () => {
    let health = createRenderHealth();
    health = reportFrame(health, 16, false);
    health = reportFrame(health, 20, true);

    expect(health.frameCount).toBe(2);
    expect(health.errorCount).toBe(1);
    expect(health.errorRate).toBe(0.5);
    expect(health.renderMs).toBeGreaterThan(0);
    expect(health.fps).toBeGreaterThan(0);
  });
});
