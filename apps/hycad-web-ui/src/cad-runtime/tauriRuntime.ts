import type { CadRuntime, OpenFileResult } from "./CadRuntime";
import { createWebRuntime } from "./webRuntime";

type DialogModule = typeof import("@tauri-apps/plugin-dialog");
type FsModule = typeof import("@tauri-apps/plugin-fs");
type ClipboardModule = typeof import("@tauri-apps/plugin-clipboard-manager");

interface TauriApis {
  open: DialogModule["open"];
  save: DialogModule["save"];
  readFile: FsModule["readFile"];
  writeFile: FsModule["writeFile"];
  readText: ClipboardModule["readText"];
  writeText: ClipboardModule["writeText"];
}

async function loadTauriApis(): Promise<TauriApis | null> {
  try {
    const [dialog, fs, clipboard] = await Promise.all([
      import("@tauri-apps/plugin-dialog"),
      import("@tauri-apps/plugin-fs"),
      import("@tauri-apps/plugin-clipboard-manager")
    ]);

    return {
      open: dialog.open,
      save: dialog.save,
      readFile: fs.readFile,
      writeFile: fs.writeFile,
      readText: clipboard.readText,
      writeText: clipboard.writeText
    };
  } catch (error) {
    console.warn("[cad-runtime] Tauri plugins unavailable, fallback to web runtime", error);
    return null;
  }
}

function toBytes(payload: Uint8Array | ArrayBuffer | number[]): Uint8Array {
  if (payload instanceof Uint8Array) {
    return payload;
  }
  if (payload instanceof ArrayBuffer) {
    return new Uint8Array(payload);
  }
  return new Uint8Array(payload);
}

function extractName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts.at(-1) ?? "drawing.dxf";
}

export function createTauriRuntime(): CadRuntime {
  const fallback = createWebRuntime();

  return {
    async openDxf(): Promise<OpenFileResult | null> {
      const apis = await loadTauriApis();
      if (!apis) {
        return fallback.openDxf();
      }

      const selected = await apis.open({
        multiple: false,
        directory: false,
        filters: [{ name: "DXF", extensions: ["dxf"] }]
      });

      if (typeof selected !== "string") {
        return null;
      }

      const bytes = await apis.readFile(selected);
      return {
        name: extractName(selected),
        bytes: toBytes(bytes)
      };
    },

    async saveFile(name: string, bytes: Uint8Array, mimeType: string): Promise<void> {
      const apis = await loadTauriApis();
      if (!apis) {
        return fallback.saveFile(name, bytes, mimeType);
      }

      const selected = await apis.save({
        defaultPath: name,
        filters: [{ name: mimeType || "file", extensions: [name.split(".").at(-1) ?? "dat"] }]
      });

      if (typeof selected !== "string") {
        return;
      }

      await apis.writeFile(selected, bytes);
    },

    async copyText(text: string): Promise<void> {
      const apis = await loadTauriApis();
      if (!apis) {
        return fallback.copyText(text);
      }
      await apis.writeText(text);
    },

    async readClipboardText(): Promise<string> {
      const apis = await loadTauriApis();
      if (!apis) {
        return fallback.readClipboardText();
      }
      return apis.readText();
    },

    getPlatform() {
      return "tauri" as const;
    }
  };
}
