import { describeNoHitReason } from "../selection/noHitDiagnostics";

export interface SelectionStatusInput {
  mode: "pick" | "window" | "crossing";
  selected: boolean;
  selectionCount: number;
  noHitReasonCode?: string;
}

export function buildSelectionStatusText(input: SelectionStatusInput): string {
  if (input.selected) {
    return `SELECT (${input.mode}): ${input.selectionCount} selected`;
  }

  if (input.selectionCount > 0) {
    return `SELECT (${input.mode}): retained ${input.selectionCount}`;
  }

  const diagnostic = describeNoHitReason(input.noHitReasonCode);
  return `SELECT (${input.mode}): no hit - ${diagnostic.reasonCode}`;
}
