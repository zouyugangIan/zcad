export type SelectionModifier = "replace" | "add" | "toggle";
export type SelectionEntityId = string;

export interface SelectionState {
  selectedIds: SelectionEntityId[];
  previewIds: SelectionEntityId[];
  overlayEnabled: boolean;
}

function normalizeSelectionIds(
  ids: readonly SelectionEntityId[],
): SelectionEntityId[] {
  return [...new Set(ids)].sort((left, right) => left.localeCompare(right));
}

export function createInitialSelectionState(): SelectionState {
  return {
    selectedIds: [],
    previewIds: [],
    overlayEnabled: true,
  };
}

export function applyPointSelection(
  state: SelectionState,
  entityId: SelectionEntityId,
  modifier: SelectionModifier,
): SelectionState {
  const selected = new Set<SelectionEntityId>(state.selectedIds);

  if (modifier === "replace") {
    return { ...state, selectedIds: [entityId] };
  }

  if (modifier === "add") {
    selected.add(entityId);
    return { ...state, selectedIds: normalizeSelectionIds([...selected]) };
  }

  if (selected.has(entityId)) {
    selected.delete(entityId);
  } else {
    selected.add(entityId);
  }

  return { ...state, selectedIds: normalizeSelectionIds([...selected]) };
}

export function setPreviewSelection(
  state: SelectionState,
  previewIds: SelectionEntityId[],
): SelectionState {
  return { ...state, previewIds: normalizeSelectionIds(previewIds) };
}

export function clearSelection(state: SelectionState): SelectionState {
  return { ...state, selectedIds: [], previewIds: [] };
}

export function setOverlayEnabled(
  state: SelectionState,
  overlayEnabled: boolean,
): SelectionState {
  return { ...state, overlayEnabled };
}
