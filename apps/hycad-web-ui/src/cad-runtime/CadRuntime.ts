export type RuntimePlatform = "web" | "tauri";

export interface OpenFileResult {
  name: string;
  bytes: Uint8Array;
}

export interface CadRuntime {
  openDxf(): Promise<OpenFileResult | null>;
  saveFile(name: string, bytes: Uint8Array, mimeType: string): Promise<void>;
  copyText(text: string): Promise<void>;
  readClipboardText(): Promise<string>;
  getPlatform(): RuntimePlatform;
}
