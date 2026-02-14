export interface RenderHealth {
  fps: number;
  renderMs: number;
  errorRate: number;
  frameCount: number;
  errorCount: number;
}

export function createRenderHealth(): RenderHealth {
  return {
    fps: 0,
    renderMs: 0,
    errorRate: 0,
    frameCount: 0,
    errorCount: 0
  };
}

export function reportFrame(
  state: RenderHealth,
  frameMs: number,
  errored: boolean
): RenderHealth {
  const frameCount = state.frameCount + 1;
  const errorCount = state.errorCount + (errored ? 1 : 0);
  const avgRenderMs =
    (state.renderMs * state.frameCount + frameMs) / Math.max(1, frameCount);

  return {
    fps: avgRenderMs > 0 ? 1000 / avgRenderMs : 0,
    renderMs: avgRenderMs,
    errorRate: errorCount / frameCount,
    frameCount,
    errorCount
  };
}
