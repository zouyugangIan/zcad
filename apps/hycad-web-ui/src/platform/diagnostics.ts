import JSZip from "jszip";

import type { CadRuntime } from "../cad-runtime/CadRuntime";
import type { BaseApiEnvelope } from "../types/wasm";

export interface DiagnosticPayload {
  exported_at: string;
  build_id: string;
  schema_version: string;
  runtime: "web" | "tauri";
  logs: string[];
  stats: Record<string, unknown>;
}

export interface DiagnosticArchive {
  manifest: Omit<DiagnosticPayload, "logs" | "stats">;
  logs: string;
  stats: Record<string, unknown>;
}

export function buildDiagnosticArchive(payload: DiagnosticPayload): DiagnosticArchive {
  return {
    manifest: {
      exported_at: payload.exported_at,
      build_id: payload.build_id,
      schema_version: payload.schema_version,
      runtime: payload.runtime
    },
    logs: payload.logs.join("\n"),
    stats: payload.stats
  };
}

export async function buildDiagnosticZip(payload: DiagnosticPayload): Promise<Uint8Array> {
  const archive = buildDiagnosticArchive(payload);
  const zip = new JSZip();

  zip.file("manifest.json", JSON.stringify(archive.manifest, null, 2));
  zip.file("logs.txt", archive.logs || "(empty)");
  zip.file("stats.json", JSON.stringify(archive.stats, null, 2));

  return zip.generateAsync({
    type: "uint8array",
    compression: "DEFLATE",
    compressionOptions: { level: 6 }
  });
}

export async function exportDiagnostics(
  runtime: CadRuntime,
  envelope: BaseApiEnvelope,
  logs: string[],
  stats: Record<string, unknown>
): Promise<void> {
  const payload: DiagnosticPayload = {
    exported_at: new Date().toISOString(),
    build_id: envelope.build_id,
    schema_version: envelope.schema_version,
    runtime: runtime.getPlatform(),
    logs,
    stats
  };

  const bytes = await buildDiagnosticZip(payload);
  await runtime.saveFile(`hycad-diagnostic-${Date.now()}.zip`, bytes, "application/zip");
}
