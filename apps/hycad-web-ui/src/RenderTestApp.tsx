import {
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import {
  ArrowLeft,
  FileText,
  FolderOpen,
  Maximize2,
  Moon,
  RotateCcw,
  Sun,
} from "lucide-react";
import { WasmCadEngine } from "./cad-engine/WasmCadEngine";
import { createRuntime } from "./cad-runtime";
import { LayerPanel } from "./components/LayerPanel/LayerPanel";

const COMMAND_WORKSPACE_SRC =
  "./workspace/index.html?source=render-test-return";

function formatNumber(value: number): string {
  return new Intl.NumberFormat("zh-CN").format(value);
}

export function RenderTestApp() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const runtime = useMemo(() => createRuntime(), []);
  const [engine] = useState(() => new WasmCadEngine(runtime));
  const snapshot = useSyncExternalStore(
    engine.subscribe,
    engine.getSnapshot,
    engine.getSnapshot,
  );

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    void engine.initialize(canvas);
    return () => engine.dispose();
  }, [engine]);

  useEffect(() => {
    document.documentElement.dataset.theme = snapshot.theme;
  }, [snapshot.theme]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "o") {
        event.preventDefault();
        void engine.openDrawing();
      }
      if (event.key === "Home") {
        event.preventDefault();
        engine.fitView();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [engine]);

  const ready = snapshot.status === "ready";
  const busy =
    snapshot.status === "initializing" || snapshot.status === "loading";
  const text = snapshot.render.text;

  return (
    <main
      className="cad-shell"
      data-testid="render-test-shell"
      onDragOver={(event) => event.preventDefault()}
      onDrop={(event) => {
        event.preventDefault();
        const file = event.dataTransfer.files[0];
        if (!file) return;
        void file
          .arrayBuffer()
          .then((buffer) =>
            engine.loadDrawing(file.name, new Uint8Array(buffer)),
          );
      }}
    >
      <header className="app-bar">
        <a
          className="brand"
          href={COMMAND_WORKSPACE_SRC}
          aria-label="返回 HyCAD 命令工作区"
        >
          <span className="brand-mark" aria-hidden="true">
            H
          </span>
          <span>
            <strong>HyCAD</strong>
            <small>Render Diagnostics</small>
          </span>
        </a>

        <nav className="toolbar" aria-label="图纸工具">
          <button
            type="button"
            className="tool-button primary"
            onClick={() => void engine.openDrawing()}
            disabled={!ready || busy}
          >
            <FolderOpen aria-hidden="true" />
            打开 DXF
          </button>
          <button
            type="button"
            className="tool-button"
            onClick={() => engine.fitView()}
            disabled={!ready}
          >
            <Maximize2 aria-hidden="true" />
            全图
          </button>
          <button
            type="button"
            className="tool-button"
            onClick={() => engine.resetView()}
            disabled={!ready}
          >
            <RotateCcw aria-hidden="true" />
            重置
          </button>
        </nav>

        <div className="app-actions">
          <span className={`backend-badge ${snapshot.status}`}>
            <span className="status-dot" aria-hidden="true" />
            {snapshot.backend}
          </span>
          <button
            type="button"
            className="tool-button icon-only"
            aria-label={
              snapshot.theme === "dark" ? "切换浅色主题" : "切换深色主题"
            }
            onClick={() =>
              engine.setTheme(snapshot.theme === "dark" ? "light" : "dark")
            }
            disabled={!ready}
          >
            {snapshot.theme === "dark" ? (
              <Sun aria-hidden="true" />
            ) : (
              <Moon aria-hidden="true" />
            )}
          </button>
          {snapshot.platform === "web" ? (
            <a
              className="tool-button workspace-link"
              href={COMMAND_WORKSPACE_SRC}
              title="返回命令工作区"
            >
              <ArrowLeft aria-hidden="true" />
              命令工作区
            </a>
          ) : null}
        </div>
      </header>

      <section className="workspace">
        <div className="viewport-shell" data-testid="cad-viewport">
          <canvas
            ref={canvasRef}
            id="cad-canvas"
            tabIndex={0}
            aria-label="CAD 图形视口；滚轮缩放，中键或右键拖动平移，双击显示全图"
          />

          {!snapshot.fileName && snapshot.status === "ready" ? (
            <div className="empty-state">
              <span className="empty-icon">
                <FileText aria-hidden="true" />
              </span>
              <h1>打开一份 DXF 开始工作</h1>
              <p>支持拖放文件；滚轮缩放，中键或右键拖动平移。</p>
              <button
                type="button"
                className="tool-button primary large"
                onClick={() => void engine.openDrawing()}
              >
                <FolderOpen aria-hidden="true" />
                选择 DXF 文件
              </button>
            </div>
          ) : null}

          {busy ? (
            <div className="loading-state" role="status" aria-live="polite">
              <span className="spinner" aria-hidden="true" />
              <strong>{snapshot.message}</strong>
              <small>正在准备 GPU、字体与图形资源</small>
            </div>
          ) : null}

          <div className="viewport-hud" aria-label="视口信息">
            <span>{snapshot.fileName ?? "未打开图纸"}</span>
            <span>{formatNumber(snapshot.geometry.entityCount)} 实体</span>
            <span data-testid="viewport-zoom">
              {snapshot.render.zoom.toFixed(3)}×
            </span>
          </div>
        </div>

        <aside className="inspector" aria-label="图纸检查器">
          <section className="panel overview-panel">
            <div className="panel-heading">
              <h3>运行状态</h3>
              <span className="panel-count">{snapshot.platform}</span>
            </div>
            <div className="metric-grid">
              <div className="metric">
                <span>实体</span>
                <strong>{formatNumber(snapshot.geometry.entityCount)}</strong>
              </div>
              <div className="metric">
                <span>文字</span>
                <strong>{formatNumber(snapshot.geometry.textCount)}</strong>
              </div>
              <div className="metric">
                <span>图层</span>
                <strong>{formatNumber(snapshot.geometry.layerCount)}</strong>
              </div>
              <div className="metric">
                <span>解析</span>
                <strong>
                  {snapshot.parallelMode === "worker" ? "Worker" : "Main"}
                </strong>
              </div>
            </div>
          </section>

          <section
            className={`panel text-health ${text.pending ? "recovering" : ""}`}
            aria-label="文字渲染状态"
            data-testid="text-health"
          >
            <div className="panel-heading">
              <h3>文字渲染</h3>
              <span
                className={`health-pill ${text.pending ? "warning" : "healthy"}`}
                data-testid="text-health-status"
              >
                {text.pending ? "恢复中" : "正常"}
              </span>
            </div>
            <div className="text-stat-line">
              <span>本帧输出</span>
              <strong data-testid="text-rendered">
                {text.rendered} / {text.candidates}
              </strong>
            </div>
            <div className="text-stat-line">
              <span>Atlas 拒绝</span>
              <strong data-testid="text-atlas-rejected">
                {text.atlasRejected}
              </strong>
            </div>
            <div className="text-stat-line">
              <span>资源重建</span>
              <strong data-testid="text-gpu-rebuilds">
                {text.gpuRebuilds}
              </strong>
            </div>
            <p className="panel-note">
              缩放后若字形图集繁忙，引擎会持续补帧并自动恢复，不再停留在无文字帧。
            </p>
          </section>

          <LayerPanel
            layers={snapshot.layers}
            disabled={!ready}
            onToggleVisibility={(name) => engine.toggleLayerVisibility(name)}
            onToggleLock={(name) => engine.toggleLayerLock(name)}
          />
        </aside>
      </section>

      <footer className="status-bar" aria-live="polite">
        <span
          className={snapshot.error ? "status-error" : ""}
          data-testid="engine-status"
        >
          {snapshot.error
            ? `${snapshot.message}：${snapshot.error}`
            : snapshot.message}
        </span>
        <span>
          {snapshot.render.viewportWidth} × {snapshot.render.viewportHeight}
          {snapshot.frameCount > 0
            ? ` · ${snapshot.averageFrameMs.toFixed(1)} ms`
            : ""}
        </span>
      </footer>
    </main>
  );
}
