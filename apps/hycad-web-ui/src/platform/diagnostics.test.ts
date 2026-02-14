import JSZip from "jszip";
import { describe, expect, it, vi } from "vitest";

import type { CadRuntime } from "../cad-runtime/CadRuntime";
import { buildDiagnosticArchive, buildDiagnosticZip, exportDiagnostics } from "./diagnostics";

function createMockRuntime(
  saveFile: (name: string, bytes: Uint8Array, mimeType: string) => Promise<void>
): CadRuntime {
  return {
    openDxf: vi.fn(async () => null),
    saveFile,
    copyText: vi.fn(async () => undefined),
    readClipboardText: vi.fn(async () => ""),
    getPlatform: () => "web"
  };
}

describe("diagnostics", () => {
  it("buildDiagnosticArchive keeps stable manifest/log/stats structure", () => {
    const archive = buildDiagnosticArchive({
      exported_at: "2026-02-14T00:00:00.000Z",
      build_id: "ui@0.2.0",
      schema_version: "2026.2",
      runtime: "web",
      logs: ["line-a", "line-b"],
      stats: { fps: 60 }
    });

    expect(archive.manifest).toEqual({
      exported_at: "2026-02-14T00:00:00.000Z",
      build_id: "ui@0.2.0",
      schema_version: "2026.2",
      runtime: "web"
    });
    expect(archive.logs).toBe("line-a\nline-b");
    expect(archive.stats).toEqual({ fps: 60 });
  });

  it("buildDiagnosticZip emits a valid zip with expected files", async () => {
    const bytes = await buildDiagnosticZip({
      exported_at: "2026-02-14T00:00:00.000Z",
      build_id: "ui@0.2.0",
      schema_version: "2026.2",
      runtime: "web",
      logs: ["diag-started"],
      stats: { selectedCount: 3 }
    });

    expect(bytes[0]).toBe(0x50);
    expect(bytes[1]).toBe(0x4b);

    const zip = await JSZip.loadAsync(bytes);
    expect(Object.keys(zip.files).sort()).toEqual([
      "logs.txt",
      "manifest.json",
      "stats.json"
    ]);

    const manifest = JSON.parse(await zip.file("manifest.json")!.async("string"));
    expect(manifest.build_id).toBe("ui@0.2.0");
  });

  it("exportDiagnostics saves a zip payload through runtime", async () => {
    const saveFile = vi.fn(async (_name: string, _bytes: Uint8Array, _mimeType: string) => undefined);
    const runtime = createMockRuntime(saveFile);

    await exportDiagnostics(
      runtime,
      { schema_version: "2026.2", build_id: "ui@0.2.0" },
      ["diagnostics exported"],
      { parallelMode: "threads" }
    );

    expect(saveFile).toHaveBeenCalledTimes(1);
    const firstCall = saveFile.mock.calls[0];
    expect(firstCall).toBeDefined();
    const [name, bytes, mimeType] = firstCall as [string, Uint8Array, string];
    expect(name).toMatch(/^hycad-diagnostic-\d+\.zip$/);
    expect(mimeType).toBe("application/zip");
    expect(bytes[0]).toBe(0x50);
    expect(bytes[1]).toBe(0x4b);
  });
});
