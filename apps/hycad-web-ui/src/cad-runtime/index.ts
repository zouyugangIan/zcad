import type { CadRuntime } from "./CadRuntime";
import { createTauriRuntime } from "./tauriRuntime";
import { createWebRuntime } from "./webRuntime";

export type RuntimeHost = { __TAURI__?: unknown };

export function isTauriEnvironment(host: RuntimeHost = window as RuntimeHost): boolean {
  return typeof host.__TAURI__ !== "undefined";
}

export function createRuntime(host: RuntimeHost = window as RuntimeHost): CadRuntime {
  return isTauriEnvironment(host) ? createTauriRuntime() : createWebRuntime();
}
