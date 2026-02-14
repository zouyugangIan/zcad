export type SelectionModifier = "replace" | "add" | "toggle";

export interface SelectionState {
  selectedIds: number[];
  previewIds: number[];
  overlayEnabled: boolean;
}

export function createInitialSelectionState(): SelectionState {
  return {
    selectedIds: [],
    previewIds: [],
    overlayEnabled: true
  };
}

export function applyPointSelection(
  state: SelectionState,
  entityId: number,
  modifier: SelectionModifier
): SelectionState {
  const selected = new Set(state.selectedIds);

  if (modifier === "replace") {
    return { ...state, selectedIds: [entityId] };
  }

  if (modifier === "add") {
    selected.add(entityId);
    return { ...state, selectedIds: [...selected].sort((a, b) => a - b) };
  }

  if (selected.has(entityId)) {
    selected.delete(entityId);
  } else {
    selected.add(entityId);
  }

  return { ...state, selectedIds: [...selected].sort((a, b) => a - b) };
}

export function setPreviewSelection(
  state: SelectionState,
  previewIds: number[]
): SelectionState {
  return { ...state, previewIds: [...new Set(previewIds)] };
}

export function clearSelection(state: SelectionState): SelectionState {
  return { ...state, selectedIds: [], previewIds: [] };
}

export function setOverlayEnabled(
  state: SelectionState,
  overlayEnabled: boolean
): SelectionState {
  return { ...state, overlayEnabled };
}
