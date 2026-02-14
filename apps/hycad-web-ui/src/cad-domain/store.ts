import {
  createInitialCommandState,
  type CommandState
} from "./command/stateMachine";
import {
  createInitialSelectionState,
  type SelectionState
} from "./selection/selectionDomain";
import { createInitialSnapState, type SnapState } from "./snap/snapDomain";

export interface ViewState {
  zoom: number;
  panX: number;
  panY: number;
}

export interface CadDomainState {
  command: CommandState;
  selection: SelectionState;
  snap: SnapState;
  view: ViewState;
}

export type CadAction =
  | { type: "view.zoom"; factor: number }
  | { type: "view.pan"; dx: number; dy: number }
  | { type: "command.set"; payload: CommandState }
  | { type: "selection.set"; payload: SelectionState }
  | { type: "snap.set"; payload: SnapState };

export function createInitialCadDomainState(): CadDomainState {
  return {
    command: createInitialCommandState(),
    selection: createInitialSelectionState(),
    snap: createInitialSnapState(),
    view: {
      zoom: 1,
      panX: 0,
      panY: 0
    }
  };
}

export function reduceCadDomain(
  state: CadDomainState,
  action: CadAction
): CadDomainState {
  switch (action.type) {
    case "view.zoom":
      return {
        ...state,
        view: {
          ...state.view,
          zoom: Math.max(0.01, Math.min(100, state.view.zoom * action.factor))
        }
      };
    case "view.pan":
      return {
        ...state,
        view: {
          ...state.view,
          panX: state.view.panX + action.dx,
          panY: state.view.panY + action.dy
        }
      };
    case "command.set":
      return { ...state, command: action.payload };
    case "selection.set":
      return { ...state, selection: action.payload };
    case "snap.set":
      return { ...state, snap: action.payload };
    default:
      return state;
  }
}
