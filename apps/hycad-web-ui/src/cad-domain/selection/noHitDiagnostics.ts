export type NoHitReasonCode =
  | "empty_pick"
  | "locked_layer"
  | "tolerance_small"
  | "not_selectable"
  | "unknown";

export interface NoHitDiagnostic {
  reasonCode: NoHitReasonCode;
  title: string;
  message: string;
  suggestion: string;
}

const NO_HIT_DIAGNOSTICS: Record<NoHitReasonCode, NoHitDiagnostic> = {
  empty_pick: {
    reasonCode: "empty_pick",
    title: "No Entity At Cursor",
    message: "光标附近没有可选图元 / No selectable entity was found near the cursor.",
    suggestion: "放大后重试或改用框选 / Zoom in and retry, or switch to box selection."
  },
  locked_layer: {
    reasonCode: "locked_layer",
    title: "Layer Locked Or Hidden",
    message: "命中的图元位于锁定或隐藏图层 / Candidate entities are on locked or hidden layers.",
    suggestion:
      "解锁并显示目标图层后重试 / Unlock and show the target layer, then retry selection."
  },
  tolerance_small: {
    reasonCode: "tolerance_small",
    title: "Pick Tolerance Too Small",
    message: "当前点选容差过小 / Current pick tolerance is too small for dense geometry.",
    suggestion:
      "提高 pick 容差像素值 / Increase pick tolerance in pixels to improve hit success."
  },
  not_selectable: {
    reasonCode: "not_selectable",
    title: "Nothing Selectable",
    message: "当前场景无可选图元 / No selectable entities are currently available in scene.",
    suggestion:
      "检查图层可见性与可选状态 / Verify layer visibility and selection eligibility."
  },
  unknown: {
    reasonCode: "unknown",
    title: "No Hit (Unknown)",
    message: "未命中原因未明确 / The no-hit reason is unknown.",
    suggestion: "开启诊断日志并回放场景 / Enable diagnostics and replay the scenario."
  }
};

function normalizeReasonCode(reasonCode: string | undefined | null): NoHitReasonCode {
  if (!reasonCode) {
    return "unknown";
  }
  return (NO_HIT_DIAGNOSTICS[reasonCode as NoHitReasonCode]?.reasonCode ?? "unknown") as NoHitReasonCode;
}

export function describeNoHitReason(reasonCode: string | undefined | null): NoHitDiagnostic {
  const normalized = normalizeReasonCode(reasonCode);
  return NO_HIT_DIAGNOSTICS[normalized];
}
