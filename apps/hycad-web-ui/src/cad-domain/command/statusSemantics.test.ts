import { describe, expect, it } from "vitest";

import { buildSelectionStatusText } from "./statusSemantics";

describe("selection status semantics", () => {
  it("formats selected and retained flows consistently", () => {
    expect(
      buildSelectionStatusText({
        mode: "pick",
        selected: true,
        selectionCount: 2
      })
    ).toBe("SELECT (pick): 2 selected");

    expect(
      buildSelectionStatusText({
        mode: "window",
        selected: false,
        selectionCount: 1
      })
    ).toBe("SELECT (window): retained 1");
  });

  it("maps no-hit result into normalized status text", () => {
    expect(
      buildSelectionStatusText({
        mode: "pick",
        selected: false,
        selectionCount: 0,
        noHitReasonCode: "locked_layer"
      })
    ).toBe("SELECT (pick): no hit - locked_layer");
  });
});
