import { createRuntime } from "./cad-runtime";

createRuntime();

const LEGACY_COMPAT_SRC =
  "/legacy/index.html?compat=1&source=unified-shell&window=v2026.2-v2026.3";

export function App() {
  return (
    <main className="unified-shell" aria-label="HyCAD Unified Shell">
      <iframe
        data-testid="legacy-ui-frame"
        title="HyCAD Cloud UI"
        src={LEGACY_COMPAT_SRC}
        className="legacy-frame"
      />
    </main>
  );
}
