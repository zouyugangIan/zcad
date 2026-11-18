import type { CadRuntime } from "../cad-runtime/CadRuntime";
import {
  ViewRenderScheduler,
  type RenderInvalidationReason,
} from "../cad-domain/view/viewScheduler";
import {
  decodeGeometrySummary,
  decodeLayers,
  decodeRenderSummary,
  EMPTY_GEOMETRY_SUMMARY,
  EMPTY_RENDER_SUMMARY,
  type CadEngineSnapshot,
  type RenderTheme,
} from "./contracts";

interface WasmCloudApp {
  free(): void;
  initialize(
    canvas: HTMLCanvasElement,
    backendPreference?: string | null,
  ): Promise<void>;
  invalidate(): void;
  needs_render(): boolean;
  render(): void;
  resize(width: number, height: number): void;
  load_file(bytes: Uint8Array, fileName: string): Promise<void>;
  load_geometry_rkyv(bytes: Uint8Array, fileName: string): void;
  get_geometry_info(): unknown;
  get_render_stats(): unknown;
  get_text_cache_stats(): unknown;
  load_runtime_font_data(bytes: Uint8Array, family: string): boolean;
  get_layers(): unknown;
  get_renderer_backend(): string;
  fit_view(): void;
  reset_view(): void;
  pan(dx: number, dy: number): void;
  handle_wheel_event(x: number, y: number, deltaY: number): void;
  handle_left_click(x: number, y: number): unknown;
  toggle_layer_visibility(layerName: string): void;
  toggle_layer_lock(layerName: string): void;
  set_render_theme?(theme: RenderTheme): void;
  get_render_theme?(): string;
}

interface WasmCloudModule {
  default(input?: unknown): Promise<unknown>;
  create_cloud_app(): WasmCloudApp;
}

interface ParseWorkerResult {
  bytes: Uint8Array;
}

interface ParseRequest {
  resolve: (value: ParseWorkerResult) => void;
  reject: (reason: Error) => void;
  timeoutId: number;
}

interface PointerDrag {
  pointerId: number;
  button: number;
  lastClientX: number;
  lastClientY: number;
  moved: boolean;
}

type Listener = () => void;

const WASM_MODULE_PATH = "./engine/pkg/hycad_app_cloud.js";
const PARSE_WORKER_PATH = "./workspace/parse_worker.js";
const FONT_LOADER_PATH = "./workspace/web/modules/cad_fonts.js";
const CAD_FONT_MANIFEST_PATH = "./engine/pkg/cad_fonts.json";

function errorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  return String(error);
}

function toBytes(value: unknown): Uint8Array {
  if (value instanceof Uint8Array) {
    return value;
  }
  if (value instanceof ArrayBuffer) {
    return new Uint8Array(value);
  }
  throw new Error("Worker returned an invalid geometry payload");
}

async function loadWasmModule(): Promise<WasmCloudModule> {
  const moduleUrl = new URL(WASM_MODULE_PATH, document.baseURI).href;
  const module = (await import(
    /* @vite-ignore */ moduleUrl
  )) as unknown as WasmCloudModule;
  await module.default();
  return module;
}

function initialSnapshot(runtime: CadRuntime): CadEngineSnapshot {
  return {
    status: "idle",
    message: "等待初始化",
    error: null,
    fileName: null,
    backend: "检测中",
    platform: runtime.getPlatform(),
    parallelMode: "main",
    theme: "dark",
    geometry: EMPTY_GEOMETRY_SUMMARY,
    render: EMPTY_RENDER_SUMMARY,
    layers: [],
    frameCount: 0,
    averageFrameMs: 0,
    errorCount: 0,
  };
}

/**
 * Stable application boundary around wasm-bindgen. It owns lifecycle, DTO
 * normalization, event-driven rendering, resize/DPR handling and parse-worker
 * fallback; React only observes immutable snapshots and issues commands.
 */
export class WasmCadEngine {
  private readonly listeners = new Set<Listener>();
  private readonly scheduler = new ViewRenderScheduler();
  private snapshot: CadEngineSnapshot;
  private app: WasmCloudApp | null = null;
  private canvas: HTMLCanvasElement | null = null;
  private resizeObserver: ResizeObserver | null = null;
  private parseWorker: Worker | null = null;
  private fontAbort: AbortController | null = null;
  private readonly parseRequests = new Map<number, ParseRequest>();
  private parseRequestId = 0;
  private pointerDrag: PointerDrag | null = null;
  private rendererWidth = 0;
  private rendererHeight = 0;
  private disposed = false;
  private disposeTimer: number | null = null;
  private initializeGeneration = 0;

  constructor(private readonly runtime: CadRuntime) {
    this.snapshot = initialSnapshot(runtime);
  }

  getSnapshot = (): CadEngineSnapshot => this.snapshot;

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  async initialize(canvas: HTMLCanvasElement): Promise<void> {
    // React StrictMode replays effects in development. Defer teardown by one
    // task and cancel it when the replayed setup arrives so the same expensive
    // GPU surface is retained across the intentional setup/cleanup replay.
    if (this.disposeTimer !== null) {
      window.clearTimeout(this.disposeTimer);
      this.disposeTimer = null;
    }
    if (this.disposed || this.app || this.snapshot.status === "initializing") {
      return;
    }

    const generation = ++this.initializeGeneration;
    this.canvas = canvas;
    this.patch({
      status: "initializing",
      message: "正在初始化 CAD 图形引擎…",
      error: null,
    });

    this.syncCanvasSize(false);

    let app: WasmCloudApp | null = null;
    try {
      const module = await loadWasmModule();
      app = module.create_cloud_app();
      await app.initialize(canvas, null);

      if (this.disposed || generation !== this.initializeGeneration) {
        app.free();
        return;
      }

      this.app = app;
      this.rendererWidth = canvas.width;
      this.rendererHeight = canvas.height;
      this.attachCanvasLifecycle(canvas);
      this.syncCanvasSize(true);
      this.patch({
        status: "ready",
        message: "图形引擎已就绪，可打开 DXF",
        backend: app.get_renderer_backend(),
        theme: this.readTheme(app),
      });
      this.refreshDocumentSnapshot();
      app.invalidate();
      this.requestRender("manual");
      void this.loadDeferredFonts(app);
    } catch (error) {
      app?.free();
      if (this.disposed || generation !== this.initializeGeneration) {
        return;
      }
      this.fail("图形引擎初始化失败", error);
    }
  }

  private async loadDeferredFonts(app: WasmCloudApp): Promise<void> {
    const controller = new AbortController();
    this.fontAbort = controller;
    try {
      const loaderUrl = new URL(FONT_LOADER_PATH, document.baseURI).href;
      const { loadDeferredCadFonts } = await import(/* @vite-ignore */ loaderUrl);
      if (controller.signal.aborted) return;
      await loadDeferredCadFonts(app, new URL(CAD_FONT_MANIFEST_PATH, document.baseURI), { signal: controller.signal });
      if (!controller.signal.aborted) this.requestRender("manual");
    } catch (error) {
      if (!controller.signal.aborted) console.warn("[cad-engine] Background CAD font load failed", error);
    } finally {
      this.fontAbort = null;
    }
  }

  async openDrawing(): Promise<void> {
    if (!this.app || this.snapshot.status === "loading") {
      return;
    }
    try {
      const selected = await this.runtime.openDxf();
      if (selected) {
        await this.loadDrawing(selected.name, selected.bytes);
      }
    } catch (error) {
      this.fail("无法打开文件", error, true);
    }
  }

  async loadDrawing(fileName: string, bytes: Uint8Array): Promise<void> {
    const app = this.app;
    if (!app) {
      throw new Error("CAD engine is not initialized");
    }
    if (!fileName.toLowerCase().endsWith(".dxf")) {
      this.fail("仅支持 DXF 文件", new Error(fileName), true);
      return;
    }

    this.patch({
      status: "loading",
      message: `正在解析 ${fileName}…`,
      error: null,
      fileName,
    });

    let workerFailure: Error | null = null;
    let usedWorker = false;
    try {
      try {
        const parsed = await this.parseInWorker(bytes, fileName);
        app.load_geometry_rkyv(parsed.bytes, fileName);
        usedWorker = true;
      } catch (error) {
        workerFailure =
          error instanceof Error ? error : new Error(String(error));
        await app.load_file(bytes, fileName);
      }

      this.refreshDocumentSnapshot();
      this.patch({
        status: "ready",
        message: usedWorker
          ? `${fileName} 已加载（Worker 解析）`
          : `${fileName} 已加载（主线程兼容解析）`,
        error: null,
        parallelMode: usedWorker ? "worker" : "main",
      });
      app.invalidate();
      this.requestRender("view");

      if (workerFailure) {
        console.info("[cad-engine] parse worker fallback", workerFailure);
      }
    } catch (error) {
      this.fail(`加载 ${fileName} 失败`, error, true);
    }
  }

  fitView(): void {
    this.runCommand("view", (app) => app.fit_view());
  }

  resetView(): void {
    this.runCommand("view", (app) => app.reset_view());
  }

  setTheme(theme: RenderTheme): void {
    const app = this.app;
    if (!app) {
      this.patch({ theme });
      return;
    }
    try {
      app.set_render_theme?.(theme);
      this.patch({
        theme,
        message: theme === "dark" ? "已切换深色主题" : "已切换浅色主题",
      });
      this.requestRender("view");
    } catch (error) {
      this.fail("主题切换失败", error, true);
    }
  }

  toggleLayerVisibility(layerName: string): void {
    this.runCommand("view", (app) => {
      app.toggle_layer_visibility(layerName);
      this.refreshDocumentSnapshot();
    });
  }

  toggleLayerLock(layerName: string): void {
    this.runCommand("selection", (app) => {
      app.toggle_layer_lock(layerName);
      this.refreshDocumentSnapshot();
    });
  }

  dispose(): void {
    if (this.disposed || this.disposeTimer !== null) {
      return;
    }
    this.disposeTimer = window.setTimeout(() => this.teardown(), 0);
  }

  private teardown(): void {
    this.disposeTimer = null;
    if (this.disposed) return;
    this.disposed = true;
    this.initializeGeneration += 1;
    this.scheduler.cancel();
    this.detachCanvasLifecycle();
    this.rejectParseRequests(new Error("CAD engine disposed"));
    this.parseWorker?.terminate();
    this.parseWorker = null;
    this.fontAbort?.abort();
    this.app?.free();
    this.app = null;
    this.canvas = null;
    this.rendererWidth = 0;
    this.rendererHeight = 0;
  }

  private patch(patch: Partial<CadEngineSnapshot>): void {
    this.snapshot = { ...this.snapshot, ...patch };
    for (const listener of this.listeners) {
      listener();
    }
  }

  private fail(prefix: string, error: unknown, recoverable = false): void {
    const detail = errorMessage(error);
    console.error(`[cad-engine] ${prefix}:`, error);
    this.patch({
      status: recoverable && this.app ? "ready" : "error",
      message: prefix,
      error: detail,
      errorCount: this.snapshot.errorCount + 1,
    });
  }

  private readTheme(app: WasmCloudApp): RenderTheme {
    return app.get_render_theme?.() === "light" ? "light" : "dark";
  }

  private runCommand(
    reason: RenderInvalidationReason,
    command: (app: WasmCloudApp) => void,
  ): void {
    if (!this.app) {
      return;
    }
    try {
      command(this.app);
      this.requestRender(reason);
    } catch (error) {
      this.fail("命令执行失败", error, true);
    }
  }

  private requestRender(reason: RenderInvalidationReason): void {
    this.scheduler.request(this.renderFrame, reason);
  }

  private readonly renderFrame = (): void => {
    const app = this.app;
    if (!app || this.disposed) {
      return;
    }

    const startedAt = performance.now();
    let errored = false;
    try {
      app.render();
    } catch (error) {
      errored = true;
      this.fail("渲染帧失败", error, true);
    }

    const frameMs = performance.now() - startedAt;
    const frameCount = this.snapshot.frameCount + 1;
    const averageFrameMs =
      (this.snapshot.averageFrameMs * this.snapshot.frameCount + frameMs) /
      frameCount;
    const shouldContinue = !errored && app.needs_render();

    if (frameCount % 6 === 0 || !shouldContinue || errored) {
      this.patch({
        frameCount,
        averageFrameMs,
        render: decodeRenderSummary(app.get_render_stats()),
      });
    } else {
      this.patch({ frameCount, averageFrameMs });
    }

    // A recoverable text frame leaves renderer.needs_render() true. Continue
    // until the atlas budget catches up or GPU text resources are rebuilt.
    if (shouldContinue) {
      this.scheduler.request(this.renderFrame, "manual");
    }
  };

  private refreshDocumentSnapshot(): void {
    const app = this.app;
    if (!app) {
      return;
    }
    this.patch({
      geometry: decodeGeometrySummary(app.get_geometry_info()),
      render: decodeRenderSummary(app.get_render_stats()),
      layers: decodeLayers(app.get_layers()),
      backend: app.get_renderer_backend(),
    });
  }

  private attachCanvasLifecycle(canvas: HTMLCanvasElement): void {
    if (typeof ResizeObserver !== "undefined") {
      this.resizeObserver = new ResizeObserver(() => this.syncCanvasSize(true));
      this.resizeObserver.observe(canvas);
    }
    window.addEventListener("resize", this.handleWindowResize);
    canvas.addEventListener("wheel", this.handleWheel, { passive: false });
    canvas.addEventListener("pointerdown", this.handlePointerDown);
    canvas.addEventListener("pointermove", this.handlePointerMove);
    canvas.addEventListener("pointerup", this.handlePointerUp);
    canvas.addEventListener("pointercancel", this.handlePointerCancel);
    canvas.addEventListener("dblclick", this.handleDoubleClick);
    canvas.addEventListener("contextmenu", this.preventContextMenu);
  }

  private detachCanvasLifecycle(): void {
    this.resizeObserver?.disconnect();
    this.resizeObserver = null;
    window.removeEventListener("resize", this.handleWindowResize);
    const canvas = this.canvas;
    if (!canvas) {
      return;
    }
    canvas.removeEventListener("wheel", this.handleWheel);
    canvas.removeEventListener("pointerdown", this.handlePointerDown);
    canvas.removeEventListener("pointermove", this.handlePointerMove);
    canvas.removeEventListener("pointerup", this.handlePointerUp);
    canvas.removeEventListener("pointercancel", this.handlePointerCancel);
    canvas.removeEventListener("dblclick", this.handleDoubleClick);
    canvas.removeEventListener("contextmenu", this.preventContextMenu);
  }

  private syncCanvasSize(resizeRenderer: boolean): void {
    const canvas = this.canvas;
    if (!canvas) {
      return;
    }
    const rect = canvas.getBoundingClientRect();
    const dpr = Math.max(1, window.devicePixelRatio || 1);
    const width = Math.max(1, Math.round(rect.width * dpr));
    const height = Math.max(1, Math.round(rect.height * dpr));
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    if (
      resizeRenderer &&
      this.app &&
      (width !== this.rendererWidth || height !== this.rendererHeight)
    ) {
      this.app.resize(width, height);
      this.rendererWidth = width;
      this.rendererHeight = height;
      this.requestRender("resize");
    }
  }

  private backingPoint(event: MouseEvent | PointerEvent): [number, number] {
    const canvas = this.canvas;
    if (!canvas) {
      return [0, 0];
    }
    const rect = canvas.getBoundingClientRect();
    const scaleX = rect.width > 0 ? canvas.width / rect.width : 1;
    const scaleY = rect.height > 0 ? canvas.height / rect.height : 1;
    return [
      (event.clientX - rect.left) * scaleX,
      (event.clientY - rect.top) * scaleY,
    ];
  }

  private readonly handleWindowResize = (): void => this.syncCanvasSize(true);

  private readonly handleWheel = (event: WheelEvent): void => {
    if (!this.app) return;
    event.preventDefault();
    const [x, y] = this.backingPoint(event);
    const normalizedDelta =
      event.deltaMode === WheelEvent.DOM_DELTA_LINE
        ? event.deltaY * 16
        : event.deltaMode === WheelEvent.DOM_DELTA_PAGE
          ? event.deltaY * 240
          : event.deltaY;
    this.runCommand("view", (app) =>
      app.handle_wheel_event(x, y, normalizedDelta),
    );
  };

  private readonly handlePointerDown = (event: PointerEvent): void => {
    if (!this.canvas || !this.app) return;
    this.canvas.focus({ preventScroll: true });
    this.canvas.setPointerCapture(event.pointerId);
    this.pointerDrag = {
      pointerId: event.pointerId,
      button: event.button,
      lastClientX: event.clientX,
      lastClientY: event.clientY,
      moved: false,
    };
  };

  private readonly handlePointerMove = (event: PointerEvent): void => {
    const drag = this.pointerDrag;
    const canvas = this.canvas;
    if (!drag || !canvas || drag.pointerId !== event.pointerId) return;
    if (drag.button !== 1 && drag.button !== 2) return;

    const rect = canvas.getBoundingClientRect();
    const scaleX = rect.width > 0 ? canvas.width / rect.width : 1;
    const scaleY = rect.height > 0 ? canvas.height / rect.height : 1;
    const dx = (event.clientX - drag.lastClientX) * scaleX;
    const dy = (event.clientY - drag.lastClientY) * scaleY;
    drag.lastClientX = event.clientX;
    drag.lastClientY = event.clientY;
    drag.moved ||= Math.abs(dx) + Math.abs(dy) > 0.5;
    this.runCommand("view", (app) => app.pan(dx, dy));
  };

  private readonly handlePointerUp = (event: PointerEvent): void => {
    const drag = this.pointerDrag;
    if (!drag || drag.pointerId !== event.pointerId) return;
    if (drag.button === 0 && !drag.moved) {
      const [x, y] = this.backingPoint(event);
      this.runCommand("selection", (app) => {
        app.handle_left_click(x, y);
      });
    }
    this.canvas?.releasePointerCapture(event.pointerId);
    this.pointerDrag = null;
  };

  private readonly handlePointerCancel = (): void => {
    this.pointerDrag = null;
  };

  private readonly handleDoubleClick = (): void => this.fitView();

  private readonly preventContextMenu = (event: Event): void => {
    event.preventDefault();
  };

  private getParseWorker(): Worker {
    if (this.parseWorker) {
      return this.parseWorker;
    }
    if (typeof Worker === "undefined") {
      throw new Error("Worker is unavailable");
    }

    const url = new URL(PARSE_WORKER_PATH, document.baseURI);
    const worker = new Worker(url, {
      type: "module",
      name: "hycad-dxf-parser",
    });
    worker.addEventListener("message", this.handleParseMessage);
    worker.addEventListener("error", this.handleParseError);
    worker.addEventListener("messageerror", this.handleParseMessageError);
    this.parseWorker = worker;
    return worker;
  }

  private parseInWorker(
    bytes: Uint8Array,
    fileName: string,
  ): Promise<ParseWorkerResult> {
    return new Promise((resolve, reject) => {
      let worker: Worker;
      try {
        worker = this.getParseWorker();
      } catch (error) {
        reject(error);
        return;
      }

      const id = ++this.parseRequestId;
      const sizeMb = bytes.byteLength / (1024 * 1024);
      const timeoutMs = Math.max(15_000, Math.min(120_000, sizeMb * 2_000));
      const timeoutId = window.setTimeout(() => {
        this.parseRequests.delete(id);
        reject(new Error("Worker parse timed out"));
      }, timeoutMs);
      this.parseRequests.set(id, { resolve, reject, timeoutId });

      const copy = bytes.slice();
      worker.postMessage(
        { type: "parse_dxf", id, filename: fileName, buffer: copy.buffer },
        [copy.buffer],
      );
    });
  }

  private readonly handleParseMessage = (event: MessageEvent): void => {
    const payload = event.data as Record<string, unknown>;
    const id = Number(payload?.id);
    const request = this.parseRequests.get(id);
    if (!request) return;
    window.clearTimeout(request.timeoutId);
    this.parseRequests.delete(id);
    if (payload.type === "parsed") {
      try {
        request.resolve({ bytes: toBytes(payload.bytes) });
      } catch (error) {
        request.reject(
          error instanceof Error ? error : new Error(String(error)),
        );
      }
    } else {
      request.reject(new Error(String(payload.error ?? "Worker parse failed")));
    }
  };

  private readonly handleParseError = (event: ErrorEvent): void => {
    this.rejectParseRequests(new Error(event.message || "Worker parse error"));
    this.parseWorker?.terminate();
    this.parseWorker = null;
  };

  private readonly handleParseMessageError = (): void => {
    this.rejectParseRequests(new Error("Worker response could not be decoded"));
  };

  private rejectParseRequests(error: Error): void {
    for (const request of this.parseRequests.values()) {
      window.clearTimeout(request.timeoutId);
      request.reject(error);
    }
    this.parseRequests.clear();
  }
}
