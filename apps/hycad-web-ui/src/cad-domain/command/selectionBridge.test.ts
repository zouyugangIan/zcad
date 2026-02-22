import { describe, expect, it, vi } from "vitest";

import { createSelectionControllerState } from "../selection/selectionController";
import { runBoxSelectionBridge, runPickSelectionBridge } from "./selectionBridge";

describe("command selection bridge", () => {
  it("routes pick through canonical decode and controller semantics", () => {
    const wasm = {
      select_entity_at_point: vi.fn(() => ({
        selected: true,
        selection_count: 1,
        mode: "pick",
        entity: { id: "e-1001" }
      })),
      box_select: vi.fn()
    };

    const result = runPickSelectionBridge({
      state: createSelectionControllerState(),
      wasm,
      worldX: 10,
      worldY: 20,
      modifier: "replace"
    });

    expect(result.state.selection.selectedIds).toEqual(["e-1001"]);
    expect(result.statusText).toBe("SELECT (pick): 1 selected");
    expect(wasm.select_entity_at_point).toHaveBeenCalledOnce();
  });

  it("routes box selection through canonical bridge with stable ids", () => {
    const wasm = {
      select_entity_at_point: vi.fn(),
      box_select: vi.fn(() =>
        new Map<string, unknown>([
          ["selection_count", 2],
          ["mode", "crossing"],
          [
            "entities",
            [
              { id: "b-2" },
              { id: "a-1" }
            ]
          ]
        ])
      )
    };

    const result = runBoxSelectionBridge({
      state: createSelectionControllerState(),
      wasm,
      x1: 0,
      y1: 0,
      x2: 100,
      y2: 100,
      mode: "crossing",
      modifier: "replace"
    });

    expect(result.state.selection.selectedIds).toEqual(["a-1", "b-2"]);
    expect(result.statusText).toBe("SELECT (crossing): 2 selected");
    expect(wasm.box_select).toHaveBeenCalledOnce();
  });

  it("handles no-hit clear policy from wasm payload", () => {
    const wasm = {
      select_entity_at_point: vi.fn(() => ({
        selected: false,
        selection_count: 0,
        mode: "pick",
        reason_code: "locked_layer",
        clear_on_no_hit: true
      })),
      box_select: vi.fn()
    };

    const initial = createSelectionControllerState();
    const preselected = runPickSelectionBridge({
      state: initial,
      wasm: {
        ...wasm,
        select_entity_at_point: vi.fn(() => ({
          selected: true,
          selection_count: 1,
          mode: "pick",
          entity: { id: "keep-me" }
        }))
      },
      worldX: 0,
      worldY: 0,
      modifier: "replace"
    }).state;

    const result = runPickSelectionBridge({
      state: preselected,
      wasm,
      worldX: 5,
      worldY: 6,
      modifier: "replace"
    });

    expect(result.state.selection.selectedIds).toEqual([]);
    expect(result.statusText).toBe("SELECT (pick): no hit - locked_layer");
  });
});
