export type ConnectivityState = "online" | "degraded" | "offline";
export type OfflineLicenseState =
  | "valid"
  | "grace_period"
  | "expired"
  | "revoked"
  | "missing";
export type OfflineCapabilityTier =
  | "online_full"
  | "offline_2d_edit"
  | "offline_readonly";
export type OfflineFeature =
  | "view_2d"
  | "edit_2d"
  | "export_2d"
  | "sync_delta"
  | "cloud_solver_3d";

export interface OfflinePolicyInput {
  connectivity: ConnectivityState;
  licenseState: OfflineLicenseState;
  nowMs: number;
  lastLicenseRefreshMs: number | null;
  offlineLeaseTtlMs: number;
  encryptedLocalStoreReady: boolean;
}

export interface OfflinePolicySnapshot {
  tier: OfflineCapabilityTier;
  connectivity: ConnectivityState;
  licenseState: OfflineLicenseState;
  licenseUsable: boolean;
  offlineLeaseFresh: boolean;
  encryptedLocalStoreReady: boolean;
  reasonCodes: string[];
}

export interface OfflineFeatureDecision {
  feature: OfflineFeature;
  tier: OfflineCapabilityTier;
  allowed: boolean;
  requiresNetwork: boolean;
  reasonCodes: string[];
}

function isLicenseUsable(licenseState: OfflineLicenseState): boolean {
  return licenseState === "valid" || licenseState === "grace_period";
}

function isOfflineLeaseFresh(input: OfflinePolicyInput): boolean {
  if (input.lastLicenseRefreshMs === null) {
    return false;
  }
  return input.nowMs - input.lastLicenseRefreshMs <= input.offlineLeaseTtlMs;
}

export function resolveOfflinePolicySnapshot(
  input: OfflinePolicyInput,
): OfflinePolicySnapshot {
  const licenseUsable = isLicenseUsable(input.licenseState);
  const offlineLeaseFresh = isOfflineLeaseFresh(input);
  const reasonCodes: string[] = [];

  if (!licenseUsable) {
    if (input.licenseState === "revoked" || input.licenseState === "missing") {
      reasonCodes.push("license_blocked");
    } else {
      reasonCodes.push("license_expired");
    }
  }

  if (input.connectivity !== "online") {
    reasonCodes.push("network_offline_or_degraded");
  }

  if (input.connectivity !== "online" && !offlineLeaseFresh) {
    reasonCodes.push("offline_lease_stale");
  }

  if (input.connectivity !== "online" && !input.encryptedLocalStoreReady) {
    reasonCodes.push("encrypted_store_required");
  }

  let tier: OfflineCapabilityTier = "offline_readonly";

  if (licenseUsable && input.connectivity === "online") {
    tier = "online_full";
  } else if (
    licenseUsable &&
    input.connectivity !== "online" &&
    offlineLeaseFresh &&
    input.encryptedLocalStoreReady
  ) {
    tier = "offline_2d_edit";
  }

  return {
    tier,
    connectivity: input.connectivity,
    licenseState: input.licenseState,
    licenseUsable,
    offlineLeaseFresh,
    encryptedLocalStoreReady: input.encryptedLocalStoreReady,
    reasonCodes,
  };
}

export function evaluateOfflineFeature(
  input: OfflinePolicyInput,
  feature: OfflineFeature,
): OfflineFeatureDecision {
  const policy = resolveOfflinePolicySnapshot(input);
  const reasonCodes = [...policy.reasonCodes];

  if (feature === "view_2d") {
    return {
      feature,
      tier: policy.tier,
      allowed: true,
      requiresNetwork: false,
      reasonCodes,
    };
  }

  if (feature === "sync_delta") {
    if (policy.connectivity === "offline") {
      reasonCodes.push("sync_requires_network");
      return {
        feature,
        tier: policy.tier,
        allowed: false,
        requiresNetwork: true,
        reasonCodes,
      };
    }

    if (!policy.licenseUsable) {
      reasonCodes.push("sync_requires_valid_license");
      return {
        feature,
        tier: policy.tier,
        allowed: false,
        requiresNetwork: true,
        reasonCodes,
      };
    }

    return {
      feature,
      tier: policy.tier,
      allowed: true,
      requiresNetwork: true,
      reasonCodes,
    };
  }

  if (feature === "cloud_solver_3d") {
    const allowed =
      policy.tier === "online_full" && policy.connectivity === "online";
    if (!allowed) {
      reasonCodes.push("cloud_solver_requires_online_full");
    }
    return {
      feature,
      tier: policy.tier,
      allowed,
      requiresNetwork: true,
      reasonCodes,
    };
  }

  const allowed =
    policy.tier === "online_full" || policy.tier === "offline_2d_edit";
  if (!allowed) {
    reasonCodes.push("readonly_tier_blocks_edit_or_export");
  }
  return {
    feature,
    tier: policy.tier,
    allowed,
    requiresNetwork: false,
    reasonCodes,
  };
}
