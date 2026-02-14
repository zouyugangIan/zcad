"use client";

export default function HomePage() {
  return (
    <main
      style={{
        width: "100vw",
        height: "100vh",
        overflow: "hidden",
        background: "#1e1e1e"
      }}
    >
      <iframe
        data-testid="legacy-ui-frame"
        title="HyCAD Legacy Cloud UI"
        src="/legacy/index.html"
        style={{
          width: "100%",
          height: "100%",
          border: "none",
          background: "#1e1e1e"
        }}
      />
    </main>
  );
}
