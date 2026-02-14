import { describe, expect, it } from "vitest";

import { createInitialCadDomainState, reduceCadDomain } from "./store";

describe("cad domain store", () => {
  it("updates view and command slices", () => {
    let state = createInitialCadDomainState();
    state = reduceCadDomain(state, { type: "view.zoom", factor: 2 });
    state = reduceCadDomain(state, { type: "view.pan", dx: 5, dy: -3 });

    expect(state.view.zoom).toBe(2);
    expect(state.view.panX).toBe(5);
    expect(state.view.panY).toBe(-3);
  });
});
