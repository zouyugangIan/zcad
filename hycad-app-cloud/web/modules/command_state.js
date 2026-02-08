export function createCommandStateStore() {
  return {
    commandInProgress: false,
    currentCommand: null,
    collectedPoints: [],
    lastWorldCoord: { x: 0, y: 0 },
    modifyState: {
      step: null,
      basePoint: null,
      mirrorStart: null,
    },
    trimState: {
      step: null,
      cuttingEdgeIds: [],
    },
    offsetState: {
      step: null,
      distance: 1.0,
    },
    filletState: {
      step: null,
      radius: 1.0,
      firstId: null,
    },
    chamferState: {
      step: null,
      distance1: 1.0,
      distance2: 1.0,
      firstId: null,
    },
  };
}
