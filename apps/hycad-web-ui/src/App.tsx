import React from "react";
import { createRuntime } from "./cad-runtime";

const runtime = createRuntime();

export function App() {
  const [platform] = React.useState(runtime.getPlatform());

  return (
    <main className="app-stage">
      <section className="app-card" aria-label="runtime-overview">
        <span className="badge">Unified Runtime Ready</span>
        <h1>HyCAD Unified Frontend</h1>
        <p className="app-description">
          Web 与 Tauri 共享同一套前端壳层，统一设计语言并持续收敛交互体验。
        </p>
        <div className="app-kv">
          <span>Current Platform</span>
          <strong>{platform}</strong>
        </div>
        <ul className="app-highlights">
          <li>整合 CAD runtime adapter，保证跨平台行为一致。</li>
          <li>沉浸式深色视觉基调，突出绘图区域信息优先级。</li>
          <li>为后续命令域、图层面板与 HUD 预留统一风格容器。</li>
        </ul>
      </section>
    </main>
  );
}
