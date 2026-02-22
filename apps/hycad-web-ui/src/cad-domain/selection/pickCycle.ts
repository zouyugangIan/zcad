import type { SelectionEntityId } from "./selectionDomain";

export interface PickCandidate {
  id: SelectionEntityId;
  distance: number;
}

export interface PickCycleState {
  lastPickKey: string | null;
  orderedCandidates: SelectionEntityId[];
  cursor: number;
}

export interface PickCycleRequest {
  worldX: number;
  worldY: number;
  tolerancePx: number;
  candidates: PickCandidate[];
}

export interface PickCycleResult {
  state: PickCycleState;
  pickedId?: SelectionEntityId;
  cycleLength: number;
}

function buildPickKey(request: PickCycleRequest): string {
  const x = request.worldX.toFixed(4);
  const y = request.worldY.toFixed(4);
  const tolerance = request.tolerancePx.toFixed(2);
  return `${x}:${y}:${tolerance}`;
}

function normalizeCandidates(candidates: PickCandidate[]): SelectionEntityId[] {
  return [...candidates]
    .sort((left, right) => {
      if (left.distance !== right.distance) {
        return left.distance - right.distance;
      }
      return left.id.localeCompare(right.id);
    })
    .map((candidate) => candidate.id);
}

function sameCandidateSet(
  left: readonly SelectionEntityId[],
  right: readonly SelectionEntityId[]
): boolean {
  if (left.length !== right.length) {
    return false;
  }
  return left.every((id, index) => id === right[index]);
}

export function createInitialPickCycleState(): PickCycleState {
  return {
    lastPickKey: null,
    orderedCandidates: [],
    cursor: 0
  };
}

export function resolvePickFirstCandidate(
  state: PickCycleState,
  request: PickCycleRequest
): PickCycleResult {
  const pickKey = buildPickKey(request);
  const orderedCandidates = normalizeCandidates(request.candidates);
  if (orderedCandidates.length === 0) {
    return {
      state: {
        lastPickKey: pickKey,
        orderedCandidates: [],
        cursor: 0
      },
      cycleLength: 0
    };
  }

  const shouldCycle =
    state.lastPickKey === pickKey && sameCandidateSet(state.orderedCandidates, orderedCandidates);
  const nextCursor = shouldCycle ? (state.cursor + 1) % orderedCandidates.length : 0;
  return {
    state: {
      lastPickKey: pickKey,
      orderedCandidates,
      cursor: nextCursor
    },
    pickedId: orderedCandidates[nextCursor],
    cycleLength: orderedCandidates.length
  };
}

export function cyclePickCandidate(state: PickCycleState): PickCycleResult {
  if (state.orderedCandidates.length === 0) {
    return {
      state,
      cycleLength: 0
    };
  }

  const nextCursor = (state.cursor + 1) % state.orderedCandidates.length;
  return {
    state: {
      ...state,
      cursor: nextCursor
    },
    pickedId: state.orderedCandidates[nextCursor],
    cycleLength: state.orderedCandidates.length
  };
}
