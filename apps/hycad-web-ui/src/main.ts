export const COMMAND_WORKSPACE_SRC =
  "./workspace/index.html?source=canonical-workspace";
export const RENDER_TEST_SURFACE = "render-test";

function isRenderTestSurface(): boolean {
  return (
    new URLSearchParams(window.location.search).get("surface") ===
    RENDER_TEST_SURFACE
  );
}

if (isRenderTestSurface()) {
  void import("./render-test-main").then(({ mountRenderTest }) => {
    mountRenderTest();
  });
} else {
  window.location.replace(COMMAND_WORKSPACE_SRC);
}
