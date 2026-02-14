"use client";

export default function HomePage() {
  return (
    <main className="unified-shell" aria-label="HyCAD Unified Shell">
      <header className="shell-header" aria-label="shell-header">
        <div className="shell-brand">
          <span className="brand-mark" aria-hidden="true">⌘</span>
          <div>
            <p className="brand-title">HyCAD Unified Frontend</p>
            <p className="brand-subtitle">一致化入口 · 更清晰的信息层级 · 更沉浸的 CAD 工作区</p>
          </div>
        </div>
        <div className="shell-meta" aria-label="shell-meta">
          <span className="shell-chip">Next 16 + React 19</span>
          <span className="shell-chip shell-chip-accent">Cloud Runtime</span>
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
