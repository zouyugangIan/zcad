import { describe, expect, it } from "vitest";

import {
  evaluateOfflineFeature,
  resolveOfflinePolicySnapshot,
} from "./offlinePolicy";

describe("offline policy", () => {
  const baseInput = {
    connectivity: "online" as const,
    licenseState: "valid" as const,
    nowMs: 10_000,
    lastLicenseRefreshMs: 9_000,
    offlineLeaseTtlMs: 60_000,
    encryptedLocalStoreReady: true,
  };

  it("returns online_full tier for valid online sessions", () => {
    const policy = resolveOfflinePolicySnapshot(baseInput);
    const cloudSolver = evaluateOfflineFeature(baseInput, "cloud_solver_3d");

    expect(policy.tier).toBe("online_full");
    expect(policy.licenseUsable).toBe(true);
    expect(cloudSolver.allowed).toBe(true);
    expect(cloudSolver.reasonCodes).toEqual([]);
  });

  it("allows offline 2d editing when lease is fresh and encrypted store is ready", () => {
    const offlineInput = {
      ...baseInput,
      connectivity: "offline" as const,
    };
    const policy = resolveOfflinePolicySnapshot(offlineInput);
    const editDecision = evaluateOfflineFeature(offlineInput, "edit_2d");
    const cloudSolver = evaluateOfflineFeature(offlineInput, "cloud_solver_3d");

    expect(policy.tier).toBe("offline_2d_edit");
    expect(editDecision.allowed).toBe(true);
    expect(cloudSolver.allowed).toBe(false);
    expect(cloudSolver.reasonCodes).toContain("cloud_solver_requires_online_full");
  });

  it("forces readonly when offline lease is stale", () => {
    const staleInput = {
      ...baseInput,
      connectivity: "offline" as const,
      lastLicenseRefreshMs:
        baseInput.nowMs - baseInput.offlineLeaseTtlMs - 1,
    };

    const policy = resolveOfflinePolicySnapshot(staleInput);
    const editDecision = evaluateOfflineFeature(staleInput, "edit_2d");

    expect(policy.tier).toBe("offline_readonly");
    expect(policy.reasonCodes).toContain("offline_lease_stale");
    expect(editDecision.allowed).toBe(false);
    expect(editDecision.reasonCodes).toContain("readonly_tier_blocks_edit_or_export");
  });

  it("forces readonly without encrypted store in offline/degraded mode", () => {
    const unencryptedInput = {
      ...baseInput,
      connectivity: "degraded" as const,
      encryptedLocalStoreReady: false,
    };
    const policy = resolveOfflinePolicySnapshot(unencryptedInput);

    expect(policy.tier).toBe("offline_readonly");
    expect(policy.reasonCodes).toContain("encrypted_store_required");
  });

  it("blocks sync in fully offline mode and keeps view_2d available", () => {
    const offlineInput = {
      ...baseInput,
      connectivity: "offline" as const,
    };

    const syncDecision = evaluateOfflineFeature(offlineInput, "sync_delta");
    const viewDecision = evaluateOfflineFeature(offlineInput, "view_2d");

    expect(syncDecision.allowed).toBe(false);
    expect(syncDecision.reasonCodes).toContain("sync_requires_network");
    expect(viewDecision.allowed).toBe(true);
  });

  it("blocks write features when license is revoked", () => {
    const revokedInput = {
      ...baseInput,
      licenseState: "revoked" as const,
    };

    const policy = resolveOfflinePolicySnapshot(revokedInput);
    const exportDecision = evaluateOfflineFeature(revokedInput, "export_2d");

    expect(policy.tier).toBe("offline_readonly");
    expect(policy.reasonCodes).toContain("license_blocked");
    expect(exportDecision.allowed).toBe(false);
  });
});
