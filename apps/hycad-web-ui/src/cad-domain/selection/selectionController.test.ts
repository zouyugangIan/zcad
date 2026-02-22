import { describe, expect, it } from "vitest";

import {
  createSelectionControllerState,
  reduceSelectionController,
  SelectionController,
} from "./selectionController";

describe("selection controller state machine", () => {
  it("supports idle -> drag_preview -> commit -> idle flow", () => {
    let state = createSelectionControllerState();

    state = reduceSelectionController(state, {
      type: "drag.start",
      mode: "window",
      modifier: "replace",
    });
    expect(state.phase).toBe("drag_preview");
    expect(state.mode).toBe("window");

    state = reduceSelectionController(state, {
      type: "drag.preview",
      ids: ["4", "2", "2"],
      generation: 1,
    });
    expect(state.selection.previewIds).toEqual(["2", "4"]);

    state = reduceSelectionController(state, {
      type: "drag.commit",
      ids: ["4", "2", "2"],
      generation: 1,
    });
    expect(state.phase).toBe("commit");
    expect(state.selection.selectedIds).toEqual(["2", "4"]);
    expect(state.selection.previewIds).toEqual([]);

    state = reduceSelectionController(state, { type: "settle" });
    expect(state.phase).toBe("idle");
  });

  it("ignores stale preview/commit generations", () => {
    let state = createSelectionControllerState();
    state = reduceSelectionController(state, {
      type: "drag.start",
    });
    state = reduceSelectionController(state, {
      type: "drag.preview",
      ids: ["8", "9"],
      generation: 3,
    });

    const stalePreview = reduceSelectionController(state, {
      type: "drag.preview",
      ids: ["1"],
      generation: 2,
    });
    expect(stalePreview).toBe(state);

    const staleCommit = reduceSelectionController(state, {
      type: "drag.commit",
      ids: ["1", "2", "3"],
      generation: 1,
    });
    expect(staleCommit).toBe(state);
  });

  it("keeps selection on no-hit by default and can clear when configured", () => {
    let state = createSelectionControllerState();
    state = reduceSelectionController(state, {
      type: "pick",
      entityId: "33",
    });
    expect(state.selection.selectedIds).toEqual(["33"]);

    state = reduceSelectionController(state, {
      type: "drag.commit",
      ids: [],
      generation: 2,
    });
    expect(state.selection.selectedIds).toEqual(["33"]);

    state = reduceSelectionController(state, {
      type: "drag.commit",
      ids: [],
      generation: 3,
      clearOnNoHit: true,
    });
    expect(state.selection.selectedIds).toEqual([]);
  });

  it("supports controller object wrapper for imperative integration", () => {
    const controller = new SelectionController();
    controller.dispatch({
      type: "pick",
      entityId: "12",
      modifier: "replace",
    });
    controller.dispatch({
      type: "pick",
      entityId: "99",
      modifier: "add",
    });

    expect(controller.getState().selection.selectedIds).toEqual(["12", "99"]);
    controller.dispatch({ type: "cancel" });
    expect(controller.getState().phase).toBe("cancel");
    controller.dispatch({ type: "settle" });
    expect(controller.getState().phase).toBe("idle");
  });
});
