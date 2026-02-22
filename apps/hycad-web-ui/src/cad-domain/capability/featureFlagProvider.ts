export type FeatureFlagProviderStatus = "not_ready" | "ready" | "error";
export type FeatureFlagEvaluationReason =
  | "provider"
  | "provider_missing"
  | "provider_not_ready"
  | "provider_error";

export type FeatureFlagContext = Record<string, boolean | number | string | null | undefined>;

export interface FeatureFlagProvider {
  name: string;
  status(): FeatureFlagProviderStatus;
  evaluateBoolean(
    key: string,
    defaultValue: boolean,
    context: FeatureFlagContext
  ): boolean;
}

export interface FeatureFlagHookContext {
  key: string;
  defaultValue: boolean;
  context: FeatureFlagContext;
}

export interface FeatureFlagEvaluationDetails {
  key: string;
  value: boolean;
  defaultValue: boolean;
  reason: FeatureFlagEvaluationReason;
  providerName: string;
  evaluatedAtMs: number;
  context: FeatureFlagContext;
  errorMessage?: string;
}

export interface FeatureFlagHook {
  name: string;
  before?(context: FeatureFlagHookContext): Partial<FeatureFlagHookContext> | void;
  after?(details: FeatureFlagEvaluationDetails): void;
  error?(details: FeatureFlagEvaluationDetails): void;
  finally?(details: FeatureFlagEvaluationDetails): void;
}

export interface FeatureFlagEvaluationRequest {
  key: string;
  defaultValue: boolean;
  context?: FeatureFlagContext;
  now?: () => number;
}

function cloneContext(context: FeatureFlagContext): FeatureFlagContext {
  return { ...context };
}

export class FeatureFlagEngine {
  private provider: FeatureFlagProvider | null = null;
  private hooks: FeatureFlagHook[] = [];

  constructor(provider: FeatureFlagProvider | null = null) {
    this.provider = provider;
  }

  setProvider(provider: FeatureFlagProvider | null): void {
    this.provider = provider;
  }

  registerHook(hook: FeatureFlagHook): void {
    this.hooks.push(hook);
  }

  getHookNames(): string[] {
    return this.hooks.map((hook) => hook.name);
  }

  evaluateBoolean(request: FeatureFlagEvaluationRequest): FeatureFlagEvaluationDetails {
    const now = request.now ?? Date.now;
    let context: FeatureFlagHookContext = {
      key: request.key,
      defaultValue: request.defaultValue,
      context: cloneContext(request.context ?? {})
    };

    for (const hook of this.hooks) {
      const patch = hook.before?.({
        key: context.key,
        defaultValue: context.defaultValue,
        context: cloneContext(context.context)
      });
      if (!patch) {
        continue;
      }
      context = {
        key: patch.key ?? context.key,
        defaultValue: patch.defaultValue ?? context.defaultValue,
        context: patch.context ? cloneContext(patch.context) : context.context
      };
    }

    const providerName = this.provider?.name ?? "none";
    let value = context.defaultValue;
    let reason: FeatureFlagEvaluationReason = "provider_missing";
    let errorMessage: string | undefined;

    try {
      if (!this.provider) {
        reason = "provider_missing";
      } else {
        const providerStatus = this.provider.status();
        if (providerStatus !== "ready") {
          reason = providerStatus === "not_ready" ? "provider_not_ready" : "provider_error";
        } else {
          value = this.provider.evaluateBoolean(
            context.key,
            context.defaultValue,
            cloneContext(context.context)
          );
          reason = "provider";
        }
      }
    } catch (error) {
      reason = "provider_error";
      errorMessage = error instanceof Error ? error.message : String(error);
    }

    const details: FeatureFlagEvaluationDetails = {
      key: context.key,
      value,
      defaultValue: context.defaultValue,
      reason,
      providerName,
      evaluatedAtMs: now(),
      context: cloneContext(context.context),
      errorMessage
    };

    if (reason === "provider_error") {
      for (const hook of this.hooks) {
        hook.error?.(details);
      }
    }
    for (const hook of this.hooks) {
      hook.after?.(details);
    }
    for (const hook of this.hooks) {
      hook.finally?.(details);
    }

    return details;
  }
}

export function createStaticFlagProvider(
  flags: Record<string, boolean>,
  options: {
    name?: string;
    status?: FeatureFlagProviderStatus;
  } = {}
): FeatureFlagProvider {
  const status = options.status ?? "ready";
  return {
    name: options.name ?? "static",
    status: () => status,
    evaluateBoolean(key, defaultValue) {
      if (Object.hasOwn(flags, key)) {
        return flags[key];
      }
      return defaultValue;
    }
  };
}
