export type RenderInvalidationReason =
  | "manual"
  | "view"
  | "selection"
  | "hover"
  | "resize"
  | "command"
  | "runtime_fallback";

export interface ScheduledRenderFrame {
  frameId: number;
  reasons: RenderInvalidationReason[];
  requestedAtMs: number;
}

export type RenderFn = (frame: ScheduledRenderFrame) => void;

export interface SchedulerClock {
  now: () => number;
  requestAnimationFrame: (callback: FrameRequestCallback) => number;
  cancelAnimationFrame: (id: number) => void;
}

function createBrowserClock(): SchedulerClock {
  return {
    now: () => Date.now(),
    requestAnimationFrame: (callback) => requestAnimationFrame(callback),
    cancelAnimationFrame: (id) => cancelAnimationFrame(id),
  };
}

const REASON_PRIORITY: RenderInvalidationReason[] = [
  "runtime_fallback",
  "resize",
  "selection",
  "command",
  "view",
  "hover",
  "manual",
];

function orderedReasons(
  reasons: Set<RenderInvalidationReason>,
): RenderInvalidationReason[] {
  return [...reasons].sort(
    (left, right) =>
      REASON_PRIORITY.indexOf(left) - REASON_PRIORITY.indexOf(right),
  );
}

export class ViewRenderScheduler {
  private rafId: number | null = null;
  private frameId = 0;
  private invalidationReasons = new Set<RenderInvalidationReason>();

  constructor(private readonly clock: SchedulerClock = createBrowserClock()) {}

  invalidate(reason: RenderInvalidationReason): void {
    this.invalidationReasons.add(reason);
  }

  needsRender(): boolean {
    return this.invalidationReasons.size > 0;
  }

  peekPendingReasons(): RenderInvalidationReason[] {
    return orderedReasons(this.invalidationReasons);
  }

  request(render: RenderFn, reason: RenderInvalidationReason = "manual"): void {
    if (reason !== "manual" || this.invalidationReasons.size === 0) {
      this.invalidationReasons.add(reason);
    }
    if (this.rafId !== null) {
      return;
    }

    const requestedAtMs = this.clock.now();
    this.rafId = this.clock.requestAnimationFrame(() => {
      this.rafId = null;
      const reasons = this.consumeReasons();
      this.frameId += 1;
      render({
        frameId: this.frameId,
        reasons,
        requestedAtMs,
      });
    });
  }

  requestIfNeeded(render: RenderFn): boolean {
    if (!this.needsRender()) {
      return false;
    }
    this.request(render);
    return true;
  }

  cancel(): void {
    if (this.rafId !== null) {
      this.clock.cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }

  private consumeReasons(): RenderInvalidationReason[] {
    if (this.invalidationReasons.size === 0) {
      return ["manual"];
    }
    const reasons = orderedReasons(this.invalidationReasons);
    this.invalidationReasons.clear();
    return reasons;
  }
}
