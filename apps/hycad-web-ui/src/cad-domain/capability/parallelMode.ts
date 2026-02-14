import type { CapabilityMatrix } from "./capabilityMatrix";

export type ParallelMode = "threads" | "worker" | "main";

export function resolveParallelMode(matrix: CapabilityMatrix): ParallelMode {
  if (matrix.wasmThreads) {
    return "threads";
  }
  if (matrix.worker) {
    return "worker";
  }
  return "main";
}
