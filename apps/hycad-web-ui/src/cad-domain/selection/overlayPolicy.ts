import type { CapabilityMatrix } from "../capability/capabilityMatrix";

export type OverlayMode = "full" | "degraded" | "disabled";

export interface OverlayPolicyInput {
  capability: CapabilityMatrix;
  entityCount: number;
  userEnabled: boolean;
}

export function resolveOverlayMode(input: OverlayPolicyInput): OverlayMode {
  if (!input.userEnabled) {
    return "disabled";
  }

  if (!input.capability.webgl2 && input.entityCount > 20_000) {
    return "disabled";
  }

  if (!input.capability.webgpu || input.entityCount > 100_000) {
    return "degraded";
  }

  return "full";
}
