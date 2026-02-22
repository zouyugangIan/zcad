import type { CapabilityMatrix } from "../capability/capabilityMatrix";
import type { RuntimeCompatibilityProfile } from "../capability/parallelMode";

export type OverlayMode = "full" | "degraded" | "disabled";
export type SelectionWorkerMode = "enabled" | "disabled";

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

export interface SelectionRollbackPolicyInput {
  capability: CapabilityMatrix;
  runtimeProfile: RuntimeCompatibilityProfile;
  entityCount: number;
  userOverlayEnabled: boolean;
  userWorkerEnabled: boolean;
}

export interface SelectionRollbackPolicy {
  overlayMode: OverlayMode;
  workerMode: SelectionWorkerMode;
  rollbackReasons: string[];
}

export function resolveSelectionRollbackPolicy(
  input: SelectionRollbackPolicyInput,
): SelectionRollbackPolicy {
  const rollbackReasons: string[] = [];

  if (!input.userOverlayEnabled) {
    rollbackReasons.push("overlay_disabled_by_user");
  }
  if (!input.userWorkerEnabled) {
    rollbackReasons.push("worker_disabled_by_user");
  }

  if (input.runtimeProfile.backend !== "webgpu") {
    rollbackReasons.push(
      `backend_${input.runtimeProfile.backend}_forced_rollback`,
    );
    return {
      overlayMode: "disabled",
      workerMode: "disabled",
      rollbackReasons,
    };
  }

  let overlayMode = input.userOverlayEnabled
    ? resolveOverlayMode({
        capability: input.capability,
        entityCount: input.entityCount,
        userEnabled: true,
      })
    : "disabled";
  if (
    input.runtimeProfile.selectionOverlay === "degraded" &&
    overlayMode === "full"
  ) {
    overlayMode = "degraded";
    rollbackReasons.push("runtime_profile_degraded_overlay");
  }
  if (
    input.runtimeProfile.selectionOverlay === "disabled" &&
    overlayMode !== "disabled"
  ) {
    overlayMode = "disabled";
    rollbackReasons.push("runtime_profile_disabled_overlay");
  }

  let workerMode: SelectionWorkerMode =
    input.userWorkerEnabled &&
    input.runtimeProfile.selectionWorker === "enabled"
      ? "enabled"
      : "disabled";
  if (
    workerMode === "disabled" &&
    input.runtimeProfile.selectionWorker === "disabled"
  ) {
    rollbackReasons.push("runtime_profile_disabled_worker");
  }

  return {
    overlayMode,
    workerMode,
    rollbackReasons,
  };
}
