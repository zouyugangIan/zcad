export type SnapMode = "endpoint" | "midpoint" | "center" | "intersection";

export interface SnapState {
  enabled: boolean;
  modes: SnapMode[];
}

const DEFAULT_MODES: SnapMode[] = [
  "endpoint",
  "midpoint",
  "center",
  "intersection"
];

export function createInitialSnapState(): SnapState {
  return {
    enabled: true,
    modes: [...DEFAULT_MODES]
  };
}

export function toggleSnapEnabled(state: SnapState): SnapState {
  return {
    ...state,
    enabled: !state.enabled
  };
}

export function toggleSnapMode(state: SnapState, mode: SnapMode): SnapState {
  const set = new Set(state.modes);
  if (set.has(mode)) {
    set.delete(mode);
  } else {
    set.add(mode);
  }

  return {
    ...state,
    modes: [...set]
  };
}
