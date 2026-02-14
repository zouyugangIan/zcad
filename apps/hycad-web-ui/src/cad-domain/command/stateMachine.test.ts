import { describe, expect, it } from "vitest";

import { resolveAlias } from "./aliases";
import {
  advanceCommandState,
  createInitialCommandState
} from "./stateMachine";
import { processCommandInput } from "./processCommandInput";

describe("command alias and state machine", () => {
  it("resolves aliases to canonical commands", () => {
    expect(resolveAlias("l")).toBe("line");
    expect(resolveAlias("ze")).toBe("fit");
    expect(resolveAlias("dist")).toBe("distance");
    expect(resolveAlias("unknown-cmd")).toBe("unknown");
  });

  it("follows Idle -> Collect -> Execute transition", () => {
    const idle = createInitialCommandState();
    const collect = advanceCommandState(idle, "line");
    expect(collect.stage).toBe("collect");
    expect(collect.active).toBe("line");

    const execute = advanceCommandState(collect, "10,20");
    expect(execute.stage).toBe("execute");
    expect(execute.transcript.at(-1)).toBe("line 10,20");
  });

  it("builds transcript entry through processCommandInput", () => {
    const idle = createInitialCommandState();
    const result = processCommandInput(idle, "zoom", () => 42);

    expect(result.state.stage).toBe("execute");
    expect(result.item.at).toBe(42);
    expect(result.item.prompt).toContain("ZOOM");
  });
});
