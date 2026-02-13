import type { CadRuntime, OpenFileResult } from "./CadRuntime";

async function openViaInput(): Promise<OpenFileResult | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".dxf";
    input.onchange = async () => {
      const file = input.files?.[0];
      if (!file) {
        resolve(null);
        return;
      }
      const bytes = new Uint8Array(await file.arrayBuffer());
      resolve({ name: file.name, bytes });
    };
    input.click();
  });
}

function toArrayBuffer(bytes: Uint8Array): ArrayBuffer {
  return bytes.buffer.slice(
    bytes.byteOffset,
    bytes.byteOffset + bytes.byteLength
  ) as ArrayBuffer;
}

export function createWebRuntime(): CadRuntime {
  return {
    async openDxf() {
      return openViaInput();
    },
    async saveFile(name, bytes, mimeType) {
      const blob = new Blob([toArrayBuffer(bytes)], { type: mimeType });
      const url = URL.createObjectURL(blob);
      const anchor = document.createElement("a");
      anchor.href = url;
      anchor.download = name;
      anchor.click();
      URL.revokeObjectURL(url);
    },
    async copyText(text) {
      await navigator.clipboard.writeText(text);
    },
    async readClipboardText() {
      return navigator.clipboard.readText();
    },
    getPlatform() {
      return "web" as const;
    }
  };
}
