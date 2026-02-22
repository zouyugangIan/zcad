import type { CapabilityMatrix } from "../../cad-domain/capability/capabilityMatrix";
import type { RenderHealth } from "../../cad-domain/view/renderHealth";

interface HudPanelProps {
  capability: CapabilityMatrix;
  health: RenderHealth;
  parallelMode: "threads" | "worker" | "main";
}

function fpsColor(fps: number): string {
  if (fps >= 55) return "success";
  if (fps >= 30) return "warning";
  return "danger";
}

function errorColor(rate: number): string {
  if (rate <= 0.01) return "success";
  if (rate <= 0.05) return "warning";
  return "danger";
}

export function HudPanel({ capability, health, parallelMode }: HudPanelProps) {
  const fpsPercent = Math.min((health.fps / 60) * 100, 100);
  const errorPercent = Math.min(health.errorRate * 100, 100);

  return (
    <section className="panel" aria-label="hud-panel">
      <h3>Performance</h3>

      <div className="hud-grid">
        <div className="hud-item">
          <span className="hud-label">FPS</span>
          <span className={`hud-value ${fpsColor(health.fps)}`}>
            {health.fps.toFixed(1)}
          </span>
          <div className="hud-bar-track">
            <div
              className={`hud-bar-fill ${fpsColor(health.fps)}`}
              style={{ width: `${fpsPercent}%` }}
            />
          </div>
        </div>

        <div className="hud-item">
          <span className="hud-label">Render</span>
          <span className="hud-value accent">
            {health.renderMs.toFixed(1)}
            <span style={{ fontSize: 11, fontWeight: 400, marginLeft: 2 }}>ms</span>
          </span>
        </div>

        <div className="hud-item">
          <span className="hud-label">Error Rate</span>
          <span className={`hud-value ${errorColor(health.errorRate)}`}>
            {(health.errorRate * 100).toFixed(2)}%
          </span>
          <div className="hud-bar-track">
            <div
              className={`hud-bar-fill ${errorColor(health.errorRate)}`}
              style={{ width: `${errorPercent}%` }}
            />
          </div>
        </div>

        <div className="hud-item">
          <span className="hud-label">Parallel</span>
          <span className="hud-value">{parallelMode}</span>
        </div>
      </div>

      <div className="cap-row">
        <span className="cap-tag">
          <span className={`dot ${capability.webgpu ? "on" : "off"}`} />
          WebGPU
        </span>
        <span className="cap-tag">
          <span className={`dot ${capability.wasmThreads ? "on" : "off"}`} />
          WASM Threads
        </span>
      </div>
    </section>
  );
}
