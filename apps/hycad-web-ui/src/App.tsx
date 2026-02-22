import { createRuntime } from "./cad-runtime";

createRuntime();

export function App() {
  return (
    <main className="unified-shell" aria-label="HyCAD Unified Shell">
      <iframe
        data-testid="legacy-ui-frame"
        title="HyCAD Cloud UI"
        src="/legacy/index.html"
        className="legacy-frame"
      />
    </main>
  );
}
