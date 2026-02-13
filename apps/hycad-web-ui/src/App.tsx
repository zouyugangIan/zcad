import React from "react";
import { createRuntime } from "./cad-runtime";

const runtime = createRuntime();

export function App() {
  const [platform] = React.useState(runtime.getPlatform());

  return (
    <main style={{ fontFamily: "Inter, system-ui, sans-serif", padding: 16 }}>
      <h1>HyCAD Unified Frontend</h1>
      <p>Platform: <strong>{platform}</strong></p>
      <p>Runtime adapter ready. Next steps: mount canvas + command domain.</p>
    </main>
  );
}
