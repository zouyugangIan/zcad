import { describe, expect, it } from "vitest";

import {
  createInitialSnapState,
  toggleSnapEnabled,
  toggleSnapMode
} from "./snapDomain";

describe("snap domain", () => {
  it("toggles enable and mode flags", () => {
    let state = createInitialSnapState();
    state = toggleSnapEnabled(state);
    expect(state.enabled).toBe(false);

    state = toggleSnapMode(state, "endpoint");
    expect(state.modes.includes("endpoint")).toBe(false);

    state = toggleSnapMode(state, "endpoint");
    expect(state.modes.includes("endpoint")).toBe(true);
  });
});
