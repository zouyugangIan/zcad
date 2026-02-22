import { describe, expect, it } from "vitest";

import { describeNoHitReason } from "./noHitDiagnostics";

describe("no-hit diagnostics", () => {
  it("returns explicit diagnostics for known reason codes", () => {
    const reason = describeNoHitReason("locked_layer");
    expect(reason.reasonCode).toBe("locked_layer");
    expect(reason.title).toContain("Layer");
    expect(reason.message).toContain("锁定");
  });

  it("falls back to unknown when reason code is missing or unsupported", () => {
    expect(describeNoHitReason(undefined).reasonCode).toBe("unknown");
    expect(describeNoHitReason("unsupported_reason").reasonCode).toBe("unknown");
  });
});
