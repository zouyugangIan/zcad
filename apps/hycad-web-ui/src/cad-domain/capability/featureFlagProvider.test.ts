import { describe, expect, it } from "vitest";

import {
  createStaticFlagProvider,
  FeatureFlagEngine,
  type FeatureFlagProvider
} from "./featureFlagProvider";

describe("feature flag provider lifecycle", () => {
  it("uses default value when provider is missing", () => {
    const engine = new FeatureFlagEngine(null);
    const details = engine.evaluateBoolean({
      key: "selectionOverlay",
      defaultValue: true,
      now: () => 10
    });

    expect(details.value).toBe(true);
    expect(details.reason).toBe("provider_missing");
    expect(details.providerName).toBe("none");
    expect(details.evaluatedAtMs).toBe(10);
  });

  it("uses default value when provider is not ready", () => {
    const engine = new FeatureFlagEngine(
      createStaticFlagProvider(
        {
          selectionOverlay: false
        },
        {
          name: "remote-flags",
          status: "not_ready"
        }
      )
    );

    const details = engine.evaluateBoolean({
      key: "selectionOverlay",
      defaultValue: true
    });

    expect(details.value).toBe(true);
    expect(details.reason).toBe("provider_not_ready");
    expect(details.providerName).toBe("remote-flags");
  });

  it("executes hooks in deterministic before/after/finally order", () => {
    const calls: string[] = [];
    const provider: FeatureFlagProvider = {
      name: "ordered-provider",
      status: () => "ready",
      evaluateBoolean(key) {
        calls.push(`provider:${key}`);
        return true;
      }
    };

    const engine = new FeatureFlagEngine(provider);
    engine.registerHook({
      name: "hook-a",
      before: () => {
        calls.push("hook-a:before");
      },
      after: () => {
        calls.push("hook-a:after");
      },
      finally: () => {
        calls.push("hook-a:finally");
      }
    });
    engine.registerHook({
      name: "hook-b",
      before: () => {
        calls.push("hook-b:before");
      },
      after: () => {
        calls.push("hook-b:after");
      },
      finally: () => {
        calls.push("hook-b:finally");
      }
    });

    const details = engine.evaluateBoolean({
      key: "selectionWorker",
      defaultValue: false
    });

    expect(details.value).toBe(true);
    expect(details.reason).toBe("provider");
    expect(calls).toEqual([
      "hook-a:before",
      "hook-b:before",
      "provider:selectionWorker",
      "hook-a:after",
      "hook-b:after",
      "hook-a:finally",
      "hook-b:finally"
    ]);
  });

  it("reports provider errors through fallback details and error hooks", () => {
    const errors: string[] = [];
    const provider: FeatureFlagProvider = {
      name: "unstable-provider",
      status: () => "ready",
      evaluateBoolean() {
        throw new Error("backend unreachable");
      }
    };

    const engine = new FeatureFlagEngine(provider);
    engine.registerHook({
      name: "error-recorder",
      error: (details) => {
        errors.push(details.errorMessage ?? "none");
      }
    });

    const details = engine.evaluateBoolean({
      key: "textOverflowClip",
      defaultValue: false
    });

    expect(details.value).toBe(false);
    expect(details.reason).toBe("provider_error");
    expect(details.errorMessage).toBe("backend unreachable");
    expect(errors).toEqual(["backend unreachable"]);
  });
});
