import { describe, expect, it, vi } from "vitest";

import { ViewRenderScheduler } from "./viewScheduler";

describe("ViewRenderScheduler", () => {
  it("coalesces multiple requests into one frame", () => {
    vi.useFakeTimers();

    let rafCallback: FrameRequestCallback | undefined;
    vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => {
      rafCallback = cb;
      return 1;
    });
    vi.stubGlobal("cancelAnimationFrame", vi.fn());

    const scheduler = new ViewRenderScheduler();
    const render = vi.fn();

    scheduler.request(render);
    scheduler.request(render);
    expect(render).toHaveBeenCalledTimes(0);

    if (rafCallback) {
      rafCallback(16);
    }
    expect(render).toHaveBeenCalledTimes(1);

    vi.useRealTimers();
  });
});
