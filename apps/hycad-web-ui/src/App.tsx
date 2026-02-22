import React from "react";
import { createRuntime } from "./cad-runtime";

const runtime = createRuntime();

export function App() {
  const [platform] = React.useState(runtime.getPlatform());

  return (
    <main className="unified-shell" aria-label="HyCAD Unified Shell">
      <header className="shell-header" aria-label="shell-header">
        <div className="shell-brand">
          <span className="brand-mark" aria-hidden="true">
            C
          </span>
          <div>
            <p className="brand-title">HyCAD Unified Frontend</p>
            <p className="brand-subtitle">
              高性能 CAD 工作区（Web + Desktop 统一壳）
            </p>
          </div>
        </div>
        <div className="shell-meta" aria-label="shell-meta">
          <span className="shell-chip">React 19 + Vite 7</span>
          <span className="shell-chip shell-chip-accent">
            Platform: {platform}
          </span>
        </div>
      </header>

      <section className="shell-workspace" aria-label="workspace">
        <iframe
          data-testid="legacy-ui-frame"
          title="HyCAD Legacy Cloud UI"
          src="/legacy/index.html"
          className="legacy-frame"
        />
      </section>
    </main>
  );
}
