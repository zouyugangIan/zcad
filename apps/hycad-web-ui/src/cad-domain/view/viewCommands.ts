export interface ViewTransformState {
  panX: number;
  panY: number;
  zoom: number;
}

export interface ViewStateMachine {
  current: ViewTransformState;
  history: ViewTransformState[];
}

export function createInitialViewStateMachine(): ViewStateMachine {
  return {
    current: {
      panX: 0,
      panY: 0,
      zoom: 1
    },
    history: []
  };
}

function pushHistory(state: ViewStateMachine): ViewStateMachine {
  const history = [...state.history, state.current].slice(-64);
  return {
    ...state,
    history
  };
}

export function applyPan(
  state: ViewStateMachine,
  dx: number,
  dy: number
): ViewStateMachine {
  const next = pushHistory(state);
  return {
    ...next,
    current: {
      ...next.current,
      panX: next.current.panX + dx,
      panY: next.current.panY + dy
    }
  };
}

export function applyZoom(state: ViewStateMachine, factor: number): ViewStateMachine {
  const next = pushHistory(state);
  return {
    ...next,
    current: {
      ...next.current,
      zoom: Math.max(0.01, Math.min(100, next.current.zoom * factor))
    }
  };
}

export function fitView(state: ViewStateMachine): ViewStateMachine {
  const next = pushHistory(state);
  return {
    ...next,
    current: {
      panX: 0,
      panY: 0,
      zoom: 1
    }
  };
}

export function resetView(state: ViewStateMachine): ViewStateMachine {
  return fitView(state);
}

export function zoomWindow(
  state: ViewStateMachine,
  width: number,
  height: number
): ViewStateMachine {
  const next = pushHistory(state);
  const size = Math.max(width, height, 1);
  return {
    ...next,
    current: {
      ...next.current,
      zoom: Math.max(0.01, Math.min(100, 100 / size))
    }
  };
}

export function zoomPrevious(state: ViewStateMachine): ViewStateMachine {
  if (state.history.length === 0) {
    return state;
  }
  const history = [...state.history];
  const previous = history.pop() ?? state.current;
  return {
    current: previous,
    history
  };
}
