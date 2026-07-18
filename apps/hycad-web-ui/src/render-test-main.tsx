import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { RenderTestApp } from "./RenderTestApp";
import "./styles.css";

function loadDiagnosticFonts(): void {
  const link = document.createElement("link");
  link.rel = "stylesheet";
  link.href = new URL("./ui-fonts/fontsource.css", document.baseURI).href;
  link.dataset.hycadDiagnosticFonts = "true";
  document.head.append(link);
}

export function mountRenderTest(): void {
  const container = document.getElementById("root");
  if (!container) {
    throw new Error("Missing #root mount element");
  }

  loadDiagnosticFonts();
  createRoot(container).render(
    <StrictMode>
      <RenderTestApp />
    </StrictMode>,
  );
}
