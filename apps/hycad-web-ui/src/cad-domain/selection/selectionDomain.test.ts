import { describe, expect, it } from "vitest";

import {
  applyPointSelection,
  clearSelection,
  createInitialSelectionState,
  setOverlayEnabled,
  setPreviewSelection,
} from "./selectionDomain";

describe("selection domain", () => {
  it("applies replace/add/toggle modifiers", () => {
    let state = createInitialSelectionState();

    state = applyPointSelection(state, "3", "replace");
    expect(state.selectedIds).toEqual(["3"]);

    state = applyPointSelection(state, "9", "add");
    expect(state.selectedIds).toEqual(["3", "9"]);

    state = applyPointSelection(state, "3", "toggle");
    expect(state.selectedIds).toEqual(["9"]);
  });

  it("supports preview and overlay toggles", () => {
    let state = createInitialSelectionState();
    state = setPreviewSelection(state, ["1", "2", "2", "3"]);
    expect(state.previewIds).toEqual(["1", "2", "3"]);

    state = setOverlayEnabled(state, false);
    expect(state.overlayEnabled).toBe(false);

    state = clearSelection(state);
    expect(state.selectedIds).toEqual([]);
    expect(state.previewIds).toEqual([]);
  });
});
