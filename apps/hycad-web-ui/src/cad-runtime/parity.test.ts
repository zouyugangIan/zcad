import { describe, expect, it } from "vitest";

import { createTauriRuntime } from "./tauriRuntime";
import { createWebRuntime } from "./webRuntime";

describe("web/tauri runtime parity", () => {
  it("exposes identical adapter surface", () => {
    const web = createWebRuntime();
    const tauri = createTauriRuntime();

    expect(typeof web.openDxf).toBe(typeof tauri.openDxf);
    expect(typeof web.saveFile).toBe(typeof tauri.saveFile);
    expect(typeof web.copyText).toBe(typeof tauri.copyText);
    expect(typeof web.readClipboardText).toBe(typeof tauri.readClipboardText);
    expect(typeof web.getPlatform).toBe(typeof tauri.getPlatform);
  });
});
