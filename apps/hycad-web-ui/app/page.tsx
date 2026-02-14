"use client";

import { useMemo, useState } from "react";

import { createRuntime } from "../src/cad-runtime";
import { detectCapabilityMatrix } from "../src/cad-domain/capability/capabilityMatrix";
import { resolveParallelMode } from "../src/cad-domain/capability/parallelMode";
import { processCommandInput } from "../src/cad-domain/command/processCommandInput";
import { createInitialCommandState } from "../src/cad-domain/command/stateMachine";
import { executeEditCommand, type WasmEditBridge } from "../src/cad-domain/edit/editBridge";
import {
  buildLayerRenderConfig,
  createInitialLayers,
  toggleLayerLock,
  toggleLayerVisibility,
  updateLayerColor,
  updateLayerLineweight
} from "../src/cad-domain/layer/layerDomain";
import { resolveOverlayMode } from "../src/cad-domain/selection/overlayPolicy";
import {
  applyPointSelection,
  createInitialSelectionState,
  setOverlayEnabled,
  setPreviewSelection
} from "../src/cad-domain/selection/selectionDomain";
import { SelectionWorkerClient } from "../src/cad-domain/selection/selectionWorkerClient";
import {
  buildCssFontFamily,
  compareTextExportParity
} from "../src/cad-domain/text/textConsistency";
import {
  applyPan,
  applyZoom,
  createInitialViewStateMachine,
  fitView,
  zoomPrevious,
  zoomWindow
} from "../src/cad-domain/view/viewCommands";
import { createRenderHealth, reportFrame } from "../src/cad-domain/view/renderHealth";
import { createInitialCadDomainState, reduceCadDomain } from "../src/cad-domain/store";
import { LayerPanel } from "../src/components/LayerPanel/LayerPanel";
import { HudPanel } from "../src/components/HudPanel/HudPanel";
import { exportDiagnostics } from "../src/platform/diagnostics";
import { FileAdapter } from "../src/platform/fileAdapter";

const mockEditBridge: WasmEditBridge = {
  move_selection: async () => undefined,
  copy_selection: async () => undefined,
  rotate_selection: async () => undefined,
  scale_selection: async () => undefined,
  mirror_selection: async () => undefined,
  delete_selection: async () => undefined,
  trim_selection: async () => undefined,
  offset_selection: async () => undefined,
  fillet_entities: async () => undefined,
  chamfer_entities: async () => undefined
};

export default function HomePage() {
  const runtime = useMemo(() => createRuntime(), []);
  const fileAdapter = useMemo(() => new FileAdapter(runtime), [runtime]);
  const selectionWorker = useMemo(() => new SelectionWorkerClient(null), []);

  const [domainState, setDomainState] = useState(createInitialCadDomainState());
  const [commandInput, setCommandInput] = useState("");
  const [layers, setLayers] = useState(createInitialLayers());
  const [selectionState, setSelectionState] = useState(createInitialSelectionState());
  const [viewState, setViewState] = useState(createInitialViewStateMachine());
  const [renderHealth, setRenderHealth] = useState(createRenderHealth());
  const [workerTelemetry, setWorkerTelemetry] = useState(selectionWorker.getTelemetry());
  const [fileName, setFileName] = useState<string>("(none)");
  const [editLog, setEditLog] = useState<string>("(none)");
  const [exportLog, setExportLog] = useState<string>("(none)");

  const capabilities = useMemo(
    () => detectCapabilityMatrix(runtime.getPlatform()),
    [runtime]
  );
  const parallelMode = useMemo(
    () => resolveParallelMode(capabilities),
    [capabilities]
  );
  const overlayMode = useMemo(
    () => resolveOverlayMode({
      capability: capabilities,
      entityCount: 25_000,
      userEnabled: selectionState.overlayEnabled
    }),
    [capabilities, selectionState.overlayEnabled]
  );
  const layerConfig = useMemo(() => buildLayerRenderConfig(layers), [layers]);

  const onRunCommand = () => {
    const result = processCommandInput(domainState.command, commandInput);
    setDomainState((prev) =>
      reduceCadDomain(prev, { type: "command.set", payload: result.state })
    );
    setCommandInput("");
  };

  const onOpenMock = () => {
    setFileName("sample.dxf");
  };

  const onSaveDxf = async () => {
    const payload = new TextEncoder().encode("0\nSECTION\n2\nENTITIES\n0\nENDSEC\n0\nEOF\n");
    await fileAdapter.saveDxf("drawing.dxf", payload);
    setExportLog("saved drawing.dxf");
  };

  const onExport = async (format: "svg" | "png" | "pdf") => {
    const payload = new TextEncoder().encode(`<export format=\"${format}\"/>`);
    if (format === "svg") {
      await fileAdapter.saveSvg("drawing.svg", payload);
    } else if (format === "png") {
      await fileAdapter.savePng("drawing.png", payload);
    } else {
      await fileAdapter.savePdf("drawing.pdf", payload);
    }
    setExportLog(`exported ${format}`);
  };

  const onExecuteEdit = async (command: "move" | "trim" | "offset") => {
    const result = await executeEditCommand(mockEditBridge, {
      command,
      entityIds: selectionState.selectedIds,
      args:
        command === "move"
          ? { dx: 10, dy: 5 }
          : command === "offset"
            ? { distance: 2 }
            : {}
    });
    setEditLog(result);
  };

  const onRunSelectionWorker = async () => {
    const result = await selectionWorker.run({ ids: [101, 102, 110, 120], query: "10" });
    setSelectionState((prev) => setPreviewSelection(prev, result.ids));
    setWorkerTelemetry(selectionWorker.getTelemetry());
  };

  const onDiagnostics = async () => {
    await exportDiagnostics(
      runtime,
      {
        schema_version: "2026.2",
        build_id: "ui@0.2.0"
      },
      ["diagnostics exported"],
      {
        overlayMode,
        parallelMode,
        selectedCount: selectionState.selectedIds.length,
        workerTelemetry
      }
    );
    setExportLog("diagnostics exported");
  };

  const fontFamily = buildCssFontFamily("Noto Sans CJK SC", ["Inter"]);
  const parity = compareTextExportParity("A\r\nB", "A\nB");

  return (
    <main style={{ fontFamily }}>
      <h1>HyCAD Unified Frontend 2026</h1>
      <p>
        <span className="badge">Next 16 + Tauri v2</span>
      </p>

      <section className="panel" style={{ marginBottom: 12 }}>
        <h3>Runtime</h3>
        <div className="kv">
          <span>Platform</span>
          <strong data-testid="platform-value">{runtime.getPlatform()}</strong>
          <span>Parallel Mode</span>
          <span data-testid="parallel-mode">{parallelMode}</span>
          <span>Overlay Mode</span>
          <span data-testid="overlay-mode">{overlayMode}</span>
          <span>Text Parity</span>
          <span>{String(parity.equal)}</span>
          <span>Visible Layers</span>
          <span data-testid="visible-layer-count">{layerConfig.visibleLayerIds.length}</span>
        </div>
      </section>

      <section className="panel" style={{ marginBottom: 12 }}>
        <h3>File + Export</h3>
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
          <button data-testid="btn-open-mock" onClick={onOpenMock}>Open Mock DXF</button>
          <button data-testid="btn-save-dxf" onClick={onSaveDxf}>Save DXF</button>
          <button data-testid="btn-export-svg" onClick={() => onExport("svg")}>Export SVG</button>
          <button data-testid="btn-export-png" onClick={() => onExport("png")}>Export PNG</button>
          <button data-testid="btn-export-pdf" onClick={() => onExport("pdf")}>Export PDF</button>
          <button data-testid="btn-export-diagnostics" onClick={onDiagnostics}>Export Diagnostics</button>
        </div>
        <p data-testid="file-name">Current File: {fileName}</p>
        <p data-testid="export-log">Export Log: {exportLog}</p>
      </section>

      <section className="panel" style={{ marginBottom: 12 }}>
        <h3>Layer / Selection / Edit</h3>
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
          <button data-testid="btn-layer-toggle" onClick={() => setLayers((prev) => toggleLayerVisibility(prev, "1"))}>
            Toggle DIM Visibility
          </button>
          <button data-testid="btn-layer-lock" onClick={() => setLayers((prev) => toggleLayerLock(prev, "1"))}>
            Toggle DIM Lock
          </button>
          <button data-testid="btn-layer-color" onClick={() => setLayers((prev) => updateLayerColor(prev, "1", "#00ffaa"))}>
            Set DIM Color
          </button>
          <button data-testid="btn-layer-lineweight" onClick={() => setLayers((prev) => updateLayerLineweight(prev, "1", 0.35))}>
            Set DIM Lineweight
          </button>
          <button data-testid="btn-select-101" onClick={() => setSelectionState((prev) => applyPointSelection(prev, 101, "toggle"))}>
            Toggle Select #101
          </button>
          <button
            data-testid="btn-overlay-toggle"
            onClick={() => setSelectionState((prev) => setOverlayEnabled(prev, !prev.overlayEnabled))}
          >
            Toggle Overlay
          </button>
          <button data-testid="btn-selection-worker" onClick={onRunSelectionWorker}>
            Run Selection Worker
          </button>
          <button data-testid="btn-edit-move" onClick={() => onExecuteEdit("move")}>Move</button>
          <button data-testid="btn-edit-trim" onClick={() => onExecuteEdit("trim")}>Trim</button>
          <button data-testid="btn-edit-offset" onClick={() => onExecuteEdit("offset")}>Offset</button>
        </div>
        <p data-testid="selection-count">Selection Count: {selectionState.selectedIds.length}</p>
        <p data-testid="selection-preview-count">Preview Count: {selectionState.previewIds.length}</p>
        <p data-testid="selection-worker-mode">Worker Mode: {workerTelemetry.mode}</p>
        <p data-testid="selection-worker-dispatched">Worker Jobs: {workerTelemetry.dispatchedJobs}</p>
        <p data-testid="selection-worker-fallback">Fallback Jobs: {workerTelemetry.fallbackJobs}</p>
        <p data-testid="edit-log">Edit Log: {editLog}</p>
      </section>

      <section className="panel" style={{ marginBottom: 12 }}>
        <h3>View + Command</h3>
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
          <button data-testid="btn-pan" onClick={() => setViewState((prev) => applyPan(prev, 5, -3))}>Pan</button>
          <button data-testid="btn-zoom" onClick={() => setViewState((prev) => applyZoom(prev, 1.2))}>Zoom</button>
          <button data-testid="btn-fit" onClick={() => setViewState((prev) => fitView(prev))}>Fit</button>
          <button data-testid="btn-zoom-window" onClick={() => setViewState((prev) => zoomWindow(prev, 200, 120))}>Zoom Window</button>
          <button data-testid="btn-zoom-previous" onClick={() => setViewState((prev) => zoomPrevious(prev))}>Zoom Previous</button>
          <button
            data-testid="btn-frame"
            onClick={() => setRenderHealth((prev) => reportFrame(prev, 16 + Math.random() * 4, false))}
          >
            Simulate Frame
          </button>
        </div>
        <p data-testid="view-zoom">View Zoom: {viewState.current.zoom.toFixed(4)}</p>

        <div style={{ display: "flex", gap: 8 }}>
          <input
            data-testid="command-input"
            value={commandInput}
            placeholder={domainState.command.prompt || createInitialCommandState().prompt}
            onChange={(event) => setCommandInput(event.target.value)}
            style={{
              flex: 1,
              padding: 8,
              background: "#0e1116",
              color: "#e6edf3",
              border: "1px solid #30363d"
            }}
          />
          <button data-testid="btn-command-run" onClick={onRunCommand}>Run</button>
        </div>
        <p data-testid="command-stage">Stage: {domainState.command.stage}</p>
        <p data-testid="command-prompt">Prompt: {domainState.command.prompt}</p>
      </section>

      <LayerPanel layers={layers} />
      <HudPanel capability={capabilities} health={renderHealth} parallelMode={parallelMode} />
    </main>
  );
}
