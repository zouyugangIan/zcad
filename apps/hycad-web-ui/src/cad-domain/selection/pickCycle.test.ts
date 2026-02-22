import { describe, expect, it } from "vitest";

import {
  createInitialPickCycleState,
  cyclePickCandidate,
  resolvePickFirstCandidate
} from "./pickCycle";

describe("pick-first cycling", () => {
  it("selects nearest candidate first and cycles on repeated pick", () => {
    let state = createInitialPickCycleState();

    const request = {
      worldX: 12,
      worldY: 24,
      tolerancePx: 8,
      candidates: [
        { id: "id-B", distance: 2.5 },
        { id: "id-A", distance: 1.0 },
        { id: "id-C", distance: 4.0 }
      ]
    };

    const first = resolvePickFirstCandidate(state, request);
    state = first.state;
    expect(first.pickedId).toBe("id-A");
    expect(first.cycleLength).toBe(3);

    const second = resolvePickFirstCandidate(state, request);
    state = second.state;
    expect(second.pickedId).toBe("id-B");

    const third = resolvePickFirstCandidate(state, request);
    state = third.state;
    expect(third.pickedId).toBe("id-C");
  });

  it("cycles using tab-style next action", () => {
    const initialized = resolvePickFirstCandidate(createInitialPickCycleState(), {
      worldX: 1,
      worldY: 2,
      tolerancePx: 6,
      candidates: [
        { id: "id-1", distance: 1 },
        { id: "id-2", distance: 2 }
      ]
    }).state;

    const cycle1 = cyclePickCandidate(initialized);
    expect(cycle1.pickedId).toBe("id-2");

    const cycle2 = cyclePickCandidate(cycle1.state);
    expect(cycle2.pickedId).toBe("id-1");
  });
});
