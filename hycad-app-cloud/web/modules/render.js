function clamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

export function computeRenderHealthSnapshot(input = {}) {
  const recoveryErrors = Number(input.recoveryErrors || 0);
  const recoveryLatencyMs = Number(input.recoveryLatencyMs || 0);
  const loafCount30s = Number(input.loafCount30s || 0);
  const glyphMissRate = Number(input.glyphMissRate || 0);
  const blackFrameRate = Number(input.blackFrameRate || 0);
  const commandFailureRate = Number(input.commandFailureRate || 0);
  const fpsLow1 = Number(input.fpsLow1 || 0);

  let score = 100;
  score -= clamp(recoveryErrors * 4, 0, 20);
  score -= clamp(recoveryLatencyMs / 100, 0, 20);
  score -= clamp(loafCount30s * 1.5, 0, 20);
  score -= clamp(glyphMissRate * 200, 0, 20);
  score -= clamp(blackFrameRate * 2, 0, 10);
  score -= clamp(commandFailureRate * 2, 0, 10);
  if (fpsLow1 > 0 && fpsLow1 < 24) {
    score -= clamp((24 - fpsLow1) * 1.2, 0, 12);
  }

  score = clamp(Math.round(score), 0, 100);

  return {
    score,
    blackFrameRate: Number(blackFrameRate.toFixed(2)),
    recoveryLatencyMs: Number(recoveryLatencyMs.toFixed(1)),
    loafCount30s,
    commandFailureRate: Number(commandFailureRate.toFixed(2)),
  };
}
