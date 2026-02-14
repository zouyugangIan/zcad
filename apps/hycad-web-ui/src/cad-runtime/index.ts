import type { CadRuntime } from "./CadRuntime";
import { createTauriRuntime } from "./tauriRuntime";
import { createWebRuntime } from "./webRuntime";

export type RuntimeHost = { __TAURI__?: unknown };

function resolveHost(host?: RuntimeHost): RuntimeHost {
  if (host) {
    return host;
  }

  if (typeof window !== "undefined") {
    return window as RuntimeHost;
  }

  return {};
}

export function isTauriEnvironment(host?: RuntimeHost): boolean {
  return typeof resolveHost(host).__TAURI__ !== "undefined";
}

export function createRuntime(host?: RuntimeHost): CadRuntime {
  return isTauriEnvironment(host) ? createTauriRuntime() : createWebRuntime();
}
