import {
  reduceSelectionController,
  type SelectionControllerState,
  type SelectionMode,
} from "../selection/selectionController";
import type {
  SelectionEntityId,
  SelectionModifier,
} from "../selection/selectionDomain";
import { decodeSelection, type SelectionDecode } from "../wasm/bridge";
import { buildSelectionStatusText } from "./statusSemantics";

export interface CanonicalSelectionWasmApi {
  select_entity_at_point(
    worldX: number,
    worldY: number,
    modifier: SelectionModifier,
    tolerancePx?: number,
  ): unknown;
  box_select(
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    mode: "window" | "crossing" | "auto",
    modifier: SelectionModifier,
  ): unknown;
}

export interface SelectionBridgeResult {
  state: SelectionControllerState;
  decoded: SelectionDecode;
  statusText: string;
}

function normalizeMode(
  mode: string | undefined,
  fallback: SelectionMode,
): SelectionMode {
  if (mode === "window" || mode === "crossing" || mode === "pick") {
    return mode;
  }
  return fallback;
}

function normalizeDragMode(
  mode: string | undefined,
  fallback: "window" | "crossing",
): "window" | "crossing" {
  if (mode === "window" || mode === "crossing") {
    return mode;
  }
  return fallback;
}

function nextGeneration(state: SelectionControllerState): number {
  return state.previewGeneration + 1;
}

function normalizeIds(ids: readonly string[]): SelectionEntityId[] {
  return ids.filter((id) => id.trim().length > 0);
}

export function runPickSelectionBridge(input: {
  state: SelectionControllerState;
  wasm: CanonicalSelectionWasmApi;
  worldX: number;
  worldY: number;
  modifier: SelectionModifier;
  tolerancePx?: number;
}): SelectionBridgeResult {
  const decoded = decodeSelection(
    input.wasm.select_entity_at_point(
      input.worldX,
      input.worldY,
      input.modifier,
      input.tolerancePx,
    ),
  );

  let state = input.state;
  if (decoded.selected && decoded.entityId) {
    state = reduceSelectionController(state, {
      type: "pick",
      entityId: decoded.entityId,
      modifier: input.modifier,
    });
  } else {
    state = reduceSelectionController(state, {
      type: "drag.commit",
      ids: [],
      generation: nextGeneration(state),
      modifier: input.modifier,
      clearOnNoHit: decoded.clearOnNoHit,
    });
  }
  state = reduceSelectionController(state, { type: "settle" });

  return {
    state,
    decoded,
    statusText: buildSelectionStatusText({
      mode: normalizeMode(decoded.mode, "pick"),
      selected: decoded.selected,
      selectionCount: decoded.selectionCount,
      noHitReasonCode: decoded.noHitReasonCode,
    }),
  };
}

export function runBoxSelectionBridge(input: {
  state: SelectionControllerState;
  wasm: CanonicalSelectionWasmApi;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  mode: "window" | "crossing" | "auto";
  modifier: SelectionModifier;
}): SelectionBridgeResult {
  const decoded = decodeSelection(
    input.wasm.box_select(
      input.x1,
      input.y1,
      input.x2,
      input.y2,
      input.mode,
      input.modifier,
    ),
  );

  const mode = normalizeDragMode(
    decoded.mode,
    input.mode === "crossing" ? "crossing" : "window",
  );
  let state = reduceSelectionController(input.state, {
    type: "drag.start",
    mode,
    modifier: input.modifier,
  });
  state = reduceSelectionController(state, {
    type: "drag.commit",
    ids: normalizeIds(decoded.entityIds),
    generation: nextGeneration(state),
    modifier: input.modifier,
    clearOnNoHit: decoded.clearOnNoHit,
  });
  state = reduceSelectionController(state, { type: "settle" });

  return {
    state,
    decoded,
    statusText: buildSelectionStatusText({
      mode,
      selected: decoded.selected || decoded.entityIds.length > 0,
      selectionCount: decoded.selectionCount,
      noHitReasonCode: decoded.noHitReasonCode,
    }),
  };
}
