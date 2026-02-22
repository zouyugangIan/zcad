import { describe, expect, it, vi } from "vitest";

import { ViewRenderScheduler } from "./viewScheduler";

describe("ViewRenderScheduler", () => {
  function createClock(nowValue = 10) {
    let now = nowValue;
    const callbacks: FrameRequestCallback[] = [];
    const canceled: number[] = [];

    return {
      callbacks,
      canceled,
      clock: {
        now: () => now,
        requestAnimationFrame: (cb: FrameRequestCallback) => {
          callbacks.push(cb);
          return callbacks.length;
        },
        cancelAnimationFrame: (id: number) => {
          canceled.push(id);
        },
      },
      setNow: (next: number) => {
        now = next;
      },
    };
  }

  it("coalesces multiple requests into one frame", () => {
    const harness = createClock();
    const scheduler = new ViewRenderScheduler(harness.clock);
    const render = vi.fn();

    scheduler.request(render, "view");
    scheduler.request(render, "selection");
    expect(render).toHaveBeenCalledTimes(0);
    expect(harness.callbacks).toHaveLength(1);
    expect(scheduler.peekPendingReasons()).toEqual(["selection", "view"]);

    harness.callbacks[0](16);
    expect(render).toHaveBeenCalledTimes(1);
    expect(render).toHaveBeenLastCalledWith({
      frameId: 1,
      reasons: ["selection", "view"],
      requestedAtMs: 10,
    });
    expect(scheduler.needsRender()).toBe(false);
  });

  it("supports invalidate + requestIfNeeded flow without adding fake manual reasons", () => {
    const harness = createClock(20);
    const scheduler = new ViewRenderScheduler(harness.clock);
    const render = vi.fn();

    expect(scheduler.requestIfNeeded(render)).toBe(false);

    scheduler.invalidate("resize");
    scheduler.invalidate("command");
    expect(scheduler.needsRender()).toBe(true);
    expect(scheduler.peekPendingReasons()).toEqual(["resize", "command"]);

    expect(scheduler.requestIfNeeded(render)).toBe(true);
    expect(harness.callbacks).toHaveLength(1);
    harness.callbacks[0](33);

    expect(render).toHaveBeenCalledTimes(1);
    expect(render).toHaveBeenLastCalledWith({
      frameId: 1,
      reasons: ["resize", "command"],
      requestedAtMs: 20,
    });
  });

  it("cancels scheduled frame without clearing accumulated invalidations", () => {
    const harness = createClock(30);
    const scheduler = new ViewRenderScheduler(harness.clock);
    const render = vi.fn();

    scheduler.invalidate("runtime_fallback");
    scheduler.requestIfNeeded(render);
    scheduler.cancel();

    expect(harness.canceled).toEqual([1]);
    expect(scheduler.needsRender()).toBe(true);
    expect(render).toHaveBeenCalledTimes(0);
  });
});
