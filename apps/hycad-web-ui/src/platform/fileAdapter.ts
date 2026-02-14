import type { CadRuntime, OpenFileResult } from "../cad-runtime/CadRuntime";

export class FileAdapter {
  constructor(private readonly runtime: CadRuntime) {}

  openDxf(): Promise<OpenFileResult | null> {
    return this.runtime.openDxf();
  }

  saveDxf(name: string, bytes: Uint8Array): Promise<void> {
    return this.runtime.saveFile(name, bytes, "application/dxf");
  }

  saveSvg(name: string, bytes: Uint8Array): Promise<void> {
    return this.runtime.saveFile(name, bytes, "image/svg+xml");
  }

  savePng(name: string, bytes: Uint8Array): Promise<void> {
    return this.runtime.saveFile(name, bytes, "image/png");
  }

  savePdf(name: string, bytes: Uint8Array): Promise<void> {
    return this.runtime.saveFile(name, bytes, "application/pdf");
  }
}
