import { describe, expect, it } from "vitest";

import {
  applyPan,
  applyZoom,
  createInitialViewStateMachine,
  fitView,
  zoomPrevious,
  zoomWindow
} from "./viewCommands";

describe("view commands", () => {
  it("supports pan/zoom/fit and zoom previous", () => {
    let state = createInitialViewStateMachine();
    state = applyPan(state, 20, -10);
    state = applyZoom(state, 2);
    expect(state.current.panX).toBe(20);
    expect(state.current.zoom).toBe(2);

    state = fitView(state);
    expect(state.current.zoom).toBe(1);

    state = zoomPrevious(state);
    expect(state.current.zoom).toBe(2);
  });

  it("calculates zoom window from extents", () => {
    let state = createInitialViewStateMachine();
    state = zoomWindow(state, 200, 100);
    expect(state.current.zoom).toBeCloseTo(0.5, 5);
  });
});
