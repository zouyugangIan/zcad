import { useEffect } from "react";

const CLOUD_SHELL_SRC =
  "./cloud-shell/index.html?compat=1&source=unified-shell&window=v2026.2-v2026.3";

export function App() {
  useEffect(() => {
    if (typeof window === "undefined") {
      return;
    }

    const current = `${window.location.pathname}${window.location.search}`;
    if (
      current.includes("/cloud-shell/index.html") &&
      current.includes("compat=1")
    ) {
      return;
    }

    window.location.replace(CLOUD_SHELL_SRC);
  }, []);

  return (
    <main className="unified-shell" aria-label="HyCAD Unified Shell Redirect">
      <section className="panel" aria-label="unified-bootstrap-status">
        <h3>Unified Runtime</h3>
        <div className="hud-grid">
          <div className="hud-item hud-item-wide">
            <span className="hud-label">Boot</span>
            <span className="hud-value accent">
              Loading shared CAD runtime...
            </span>
          </div>
        </div>
      </section>
    </main>
  );
}
