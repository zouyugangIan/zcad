import type { CapabilityMatrix } from "../../cad-domain/capability/capabilityMatrix";
import type { RenderHealth } from "../../cad-domain/view/renderHealth";

interface HudPanelProps {
  capability: CapabilityMatrix;
  health: RenderHealth;
  parallelMode: "threads" | "worker" | "main";
}

export function HudPanel({ capability, health, parallelMode }: HudPanelProps) {
  return (
    <section className="panel" aria-label="hud-panel">
      <h3>HUD</h3>
      <div className="kv">
        <span>Parallel Mode</span>
        <span>{parallelMode}</span>
        <span>FPS</span>
        <span>{health.fps.toFixed(2)}</span>
        <span>Render(ms)</span>
        <span>{health.renderMs.toFixed(2)}</span>
        <span>Error Rate</span>
        <span>{(health.errorRate * 100).toFixed(2)}%</span>
        <span>WebGPU</span>
        <span>{String(capability.webgpu)}</span>
        <span>Threads</span>
        <span>{String(capability.wasmThreads)}</span>
      </div>
    </section>
  );
}
