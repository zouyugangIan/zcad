import type { CapabilityMatrix, RuntimeGpuSignal } from "./capabilityMatrix";

export type ParallelMode = "threads" | "worker" | "main";
export type RuntimeBackend = "webgpu" | "gl" | "safe";
export type AAProfile = "msaa" | "post_aa" | "off";
export type RuntimeProfileId = "webgpu_primary" | "gl_fallback" | "safe_mode";
export type RuntimeFallbackReason =
  | "none"
  | "webgpu_available_but_no_adapter"
  | "device_lost"
  | "webgpu_unavailable"
  | "webgl_unavailable";

export interface RuntimeCompatibilityProfile {
  profileId: RuntimeProfileId;
  backend: RuntimeBackend;
  aaProfile: AAProfile;
  parallelMode: ParallelMode;
  renderBundles: boolean;
  selectionOverlay: "full" | "degraded" | "disabled";
  selectionWorker: "enabled" | "disabled";
  fallbackReason: RuntimeFallbackReason;
  appliedAtMs: number;
}

export interface RuntimePolicyInput {
  capability: CapabilityMatrix;
  gpuSignal?: RuntimeGpuSignal;
  now?: () => number;
}

export interface RuntimeFallbackTelemetry {
  event: "runtime.backend_fallback";
  backend: RuntimeBackend;
  aa_profile: AAProfile;
  fallback_reason: RuntimeFallbackReason;
  adapter_status: RuntimeGpuSignal["status"] | "unknown";
  at_ms: number;
}

export interface RuntimeRecoveryWindow {
  reason: RuntimeFallbackReason;
  startedAtMs: number;
  deadlineMs: number;
  backend: RuntimeBackend;
}

const RUNTIME_FALLBACK_STABILIZATION_MS = 2000;

export function resolveParallelMode(matrix: CapabilityMatrix): ParallelMode {
  if (matrix.wasmThreads) {
    return "threads";
  }
  if (matrix.worker) {
    return "worker";
  }
  return "main";
}

function resolveFallbackReason(
  capability: CapabilityMatrix,
  gpuSignal?: RuntimeGpuSignal,
): RuntimeFallbackReason {
  if (gpuSignal?.status === "device_lost" || gpuSignal?.deviceLost) {
    return "device_lost";
  }

  if (
    capability.webgpu &&
    (gpuSignal?.status === "webgpu_available_but_no_adapter" ||
      gpuSignal?.adapterAvailable === false)
  ) {
    return "webgpu_available_but_no_adapter";
  }

  if (!capability.webgpu && capability.webgl2) {
    return "webgpu_unavailable";
  }

  if (!capability.webgpu && !capability.webgl2) {
    return "webgl_unavailable";
  }

  return "none";
}

function resolveBackend(
  capability: CapabilityMatrix,
  fallbackReason: RuntimeFallbackReason,
): RuntimeBackend {
  if (
    fallbackReason === "device_lost" ||
    fallbackReason === "webgpu_available_but_no_adapter"
  ) {
    return capability.webgl2 ? "gl" : "safe";
  }

  if (capability.webgpu) {
    return "webgpu";
  }

  if (capability.webgl2) {
    return "gl";
  }

  return "safe";
}

function resolveAaProfile(backend: RuntimeBackend): AAProfile {
  if (backend === "webgpu") {
    return "msaa";
  }
  if (backend === "gl") {
    return "post_aa";
  }
  return "off";
}

function resolveProfileId(backend: RuntimeBackend): RuntimeProfileId {
  if (backend === "webgpu") {
    return "webgpu_primary";
  }
  if (backend === "gl") {
    return "gl_fallback";
  }
  return "safe_mode";
}

function resolveSelectionOverlay(
  backend: RuntimeBackend,
): "full" | "degraded" | "disabled" {
  if (backend === "webgpu") {
    return "full";
  }
  if (backend === "gl") {
    return "degraded";
  }
  return "disabled";
}

function resolveSelectionWorker(
  backend: RuntimeBackend,
  parallelMode: ParallelMode,
): "enabled" | "disabled" {
  if (backend !== "webgpu") {
    return "disabled";
  }
  return parallelMode === "main" ? "disabled" : "enabled";
}

export function resolveRuntimeCompatibilityProfile(
  input: RuntimePolicyInput,
): RuntimeCompatibilityProfile {
  const now = input.now ?? Date.now;
  const fallbackReason = resolveFallbackReason(
    input.capability,
    input.gpuSignal,
  );
  const backend = resolveBackend(input.capability, fallbackReason);
  const parallelMode = resolveParallelMode(input.capability);
  const aaProfile = resolveAaProfile(backend);

  return {
    profileId: resolveProfileId(backend),
    backend,
    aaProfile,
    parallelMode,
    renderBundles: backend === "webgpu",
    selectionOverlay: resolveSelectionOverlay(backend),
    selectionWorker: resolveSelectionWorker(backend, parallelMode),
    fallbackReason,
    appliedAtMs: now(),
  };
}

export function createRuntimeFallbackTelemetry(
  profile: RuntimeCompatibilityProfile,
  gpuSignal?: RuntimeGpuSignal,
): RuntimeFallbackTelemetry | null {
  if (profile.fallbackReason === "none") {
    return null;
  }

  return {
    event: "runtime.backend_fallback",
    backend: profile.backend,
    aa_profile: profile.aaProfile,
    fallback_reason: profile.fallbackReason,
    adapter_status: gpuSignal?.status ?? "unknown",
    at_ms: profile.appliedAtMs,
  };
}

export function createRuntimeRecoveryWindow(
  profile: RuntimeCompatibilityProfile,
): RuntimeRecoveryWindow | null {
  if (profile.fallbackReason === "none") {
    return null;
  }

  return {
    reason: profile.fallbackReason,
    backend: profile.backend,
    startedAtMs: profile.appliedAtMs,
    deadlineMs: profile.appliedAtMs + RUNTIME_FALLBACK_STABILIZATION_MS,
  };
}

export class RuntimePolicyLatch {
  private appliedProfile: RuntimeCompatibilityProfile | null = null;

  applyOnce(input: RuntimePolicyInput): RuntimeCompatibilityProfile {
    if (this.appliedProfile) {
      return this.appliedProfile;
    }

    this.appliedProfile = resolveRuntimeCompatibilityProfile(input);
    return this.appliedProfile;
  }

  peek(): RuntimeCompatibilityProfile | null {
    return this.appliedProfile;
  }

  resetForTests(): void {
    this.appliedProfile = null;
  }
}
