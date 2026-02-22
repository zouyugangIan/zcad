import {
  applyPointSelection,
  clearSelection,
  createInitialSelectionState,
  setPreviewSelection,
  type SelectionEntityId,
  type SelectionModifier,
  type SelectionState,
} from "./selectionDomain";

export type SelectionPhase = "idle" | "drag_preview" | "commit" | "cancel";
export type SelectionMode = "pick" | "window" | "crossing";

export interface SelectionControllerState {
  phase: SelectionPhase;
  mode: SelectionMode;
  modifier: SelectionModifier;
  selection: SelectionState;
  previewGeneration: number;
  clearOnNoHit: boolean;
  lastEvent: SelectionControllerEvent["type"];
}

export type SelectionControllerEvent =
  | {
      type: "pick";
      entityId: SelectionEntityId;
      modifier?: SelectionModifier;
    }
  | {
      type: "drag.start";
      mode?: Exclude<SelectionMode, "pick">;
      modifier?: SelectionModifier;
    }
  | {
      type: "drag.preview";
      ids: SelectionEntityId[];
      generation: number;
    }
  | {
      type: "drag.commit";
      ids: SelectionEntityId[];
      generation: number;
      modifier?: SelectionModifier;
      clearOnNoHit?: boolean;
    }
  | {
      type: "cancel";
    }
  | {
      type: "clear";
    }
  | {
      type: "settle";
    };

export function createSelectionControllerState(
  initialSelection: SelectionState = createInitialSelectionState(),
  options: {
    clearOnNoHit?: boolean;
  } = {},
): SelectionControllerState {
  return {
    phase: "idle",
    mode: "pick",
    modifier: "replace",
    selection: initialSelection,
    previewGeneration: 0,
    clearOnNoHit: options.clearOnNoHit ?? false,
    lastEvent: "settle",
  };
}

function applySelectionIds(
  selection: SelectionState,
  ids: SelectionEntityId[],
  modifier: SelectionModifier,
): SelectionState {
  const uniqueIds = [...new Set(ids)].sort((a, b) => a.localeCompare(b));
  if (uniqueIds.length === 0) {
    if (modifier === "replace") {
      return { ...selection, selectedIds: [] };
    }
    return selection;
  }

  if (modifier === "replace") {
    return {
      ...selection,
      selectedIds: uniqueIds,
    };
  }

  const selectedSet = new Set<SelectionEntityId>(selection.selectedIds);
  if (modifier === "add") {
    for (const id of uniqueIds) {
      selectedSet.add(id);
    }
  } else {
    for (const id of uniqueIds) {
      if (selectedSet.has(id)) {
        selectedSet.delete(id);
      } else {
        selectedSet.add(id);
      }
    }
  }

  return {
    ...selection,
    selectedIds: [...selectedSet].sort((a, b) => a.localeCompare(b)),
  };
}

export function reduceSelectionController(
  state: SelectionControllerState,
  event: SelectionControllerEvent,
): SelectionControllerState {
  switch (event.type) {
    case "pick": {
      const modifier = event.modifier ?? "replace";
      const next = applyPointSelection(
        state.selection,
        event.entityId,
        modifier,
      );
      return {
        ...state,
        phase: "commit",
        mode: "pick",
        modifier,
        selection: setPreviewSelection(next, []),
        lastEvent: event.type,
      };
    }

    case "drag.start":
      return {
        ...state,
        phase: "drag_preview",
        mode: event.mode ?? "window",
        modifier: event.modifier ?? "replace",
        selection: setPreviewSelection(state.selection, []),
        lastEvent: event.type,
      };

    case "drag.preview":
      if (event.generation < state.previewGeneration) {
        return state;
      }
      return {
        ...state,
        phase: "drag_preview",
        selection: setPreviewSelection(state.selection, event.ids),
        previewGeneration: event.generation,
        lastEvent: event.type,
      };

    case "drag.commit": {
      if (event.generation < state.previewGeneration) {
        return state;
      }
      const modifier = event.modifier ?? state.modifier;
      const shouldClearOnNoHit = event.clearOnNoHit ?? state.clearOnNoHit;
      let selection = state.selection;
      if (event.ids.length === 0) {
        if (shouldClearOnNoHit && modifier === "replace") {
          selection = clearSelection(selection);
        }
      } else {
        selection = applySelectionIds(selection, event.ids, modifier);
      }
      selection = setPreviewSelection(selection, []);

      return {
        ...state,
        phase: "commit",
        selection,
        modifier,
        previewGeneration: event.generation,
        lastEvent: event.type,
      };
    }

    case "cancel":
      return {
        ...state,
        phase: "cancel",
        selection: setPreviewSelection(state.selection, []),
        lastEvent: event.type,
      };

    case "clear":
      return {
        ...state,
        phase: "commit",
        selection: clearSelection(state.selection),
        lastEvent: event.type,
      };

    case "settle":
      if (state.phase === "idle") {
        return {
          ...state,
          lastEvent: event.type,
        };
      }
      return {
        ...state,
        phase: "idle",
        mode: "pick",
        selection: setPreviewSelection(state.selection, []),
        lastEvent: event.type,
      };

    default:
      return state;
  }
}

export class SelectionController {
  private state: SelectionControllerState;

  constructor(
    initialState: SelectionControllerState = createSelectionControllerState(),
  ) {
    this.state = initialState;
  }

  dispatch(event: SelectionControllerEvent): SelectionControllerState {
    this.state = reduceSelectionController(this.state, event);
    return this.state;
  }

  getState(): SelectionControllerState {
    return this.state;
  }
}
