import type { CommandState } from "./stateMachine";
import { advanceCommandState } from "./stateMachine";

export interface CommandTranscriptItem {
  at: number;
  input: string;
  stage: CommandState["stage"];
  prompt: string;
}

export interface CommandProcessingResult {
  state: CommandState;
  item: CommandTranscriptItem;
}

export function processCommandInput(
  previousState: CommandState,
  input: string,
  now: () => number = Date.now
): CommandProcessingResult {
  const nextState = advanceCommandState(previousState, input);
  return {
    state: nextState,
    item: {
      at: now(),
      input,
      stage: nextState.stage,
      prompt: nextState.prompt
    }
  };
}
