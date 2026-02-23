#!/usr/bin/env python3
from __future__ import annotations

import json
import sys
from pathlib import Path

ALLOWED_PHASES = {"canary", "10", "50", "100"}
MAX_BLACK_FRAME_RATE = 0.002
MAX_COMMAND_FAILURE_DELTA = 0.01
MAX_RECOVERY_LATENCY_MS_P95 = 120.0
MIN_SELECTION_REPLAY_CONSISTENCY = 0.99995


def fail(message: str) -> None:
    print(f"[canary-gate] {message}")
    sys.exit(1)


def to_float(value: object, field: str) -> float:
    if not isinstance(value, (int, float)):
        fail(f"{field} must be numeric")
    return float(value)


def main() -> None:
    if len(sys.argv) != 2:
        fail("usage: check_release_slo_canary_gate.py <metrics-json>")

    metrics_path = Path(sys.argv[1])
    if not metrics_path.exists():
        fail(f"missing metrics file: {metrics_path}")

    payload = json.loads(metrics_path.read_text(encoding="utf-8"))
    if not isinstance(payload, dict):
        fail("metrics payload must be an object")

    phase = payload.get("phase")
    if not isinstance(phase, str) or phase not in ALLOWED_PHASES:
        fail(f"invalid phase: {phase!r}; allowed={sorted(ALLOWED_PHASES)}")

    budget_remaining_ratio = to_float(
        payload.get("budget_remaining_ratio"),
        "budget_remaining_ratio",
    )
    if budget_remaining_ratio <= 0:
        fail(
            f"release.canary_blocked: budget exhausted (phase={phase}, budget_remaining_ratio={budget_remaining_ratio:.4f})"
        )

    slo = payload.get("slo")
    if not isinstance(slo, dict):
        fail("slo must be an object")

    black_frame_rate = to_float(slo.get("black_frame_rate"), "slo.black_frame_rate")
    command_failure_rate = to_float(
        slo.get("command_failure_rate"),
        "slo.command_failure_rate",
    )
    command_failure_rate_baseline = to_float(
        slo.get("command_failure_rate_baseline"),
        "slo.command_failure_rate_baseline",
    )
    recovery_latency_ms_p95 = to_float(
        slo.get("recovery_latency_ms_p95"),
        "slo.recovery_latency_ms_p95",
    )
    selection_replay_consistency = to_float(
        slo.get("selection_replay_consistency"),
        "slo.selection_replay_consistency",
    )

    if black_frame_rate > MAX_BLACK_FRAME_RATE:
        fail(
            "release.canary_blocked: "
            f"slo=black_frame_rate value={black_frame_rate:.6f} "
            f"limit={MAX_BLACK_FRAME_RATE:.6f} phase={phase} budget_remaining={budget_remaining_ratio:.4f}"
        )

    command_limit = command_failure_rate_baseline + MAX_COMMAND_FAILURE_DELTA
    if command_failure_rate > command_limit:
        fail(
            "release.canary_blocked: "
            f"slo=command_failure_rate value={command_failure_rate:.6f} "
            f"limit={command_limit:.6f} phase={phase} budget_remaining={budget_remaining_ratio:.4f}"
        )

    if recovery_latency_ms_p95 > MAX_RECOVERY_LATENCY_MS_P95:
        fail(
            "release.canary_blocked: "
            f"slo=recovery_latency_ms value={recovery_latency_ms_p95:.2f} "
            f"limit={MAX_RECOVERY_LATENCY_MS_P95:.2f} phase={phase} budget_remaining={budget_remaining_ratio:.4f}"
        )

    if selection_replay_consistency < MIN_SELECTION_REPLAY_CONSISTENCY:
        fail(
            "release.canary_blocked: "
            f"slo=selection_replay_consistency value={selection_replay_consistency:.6f} "
            f"limit={MIN_SELECTION_REPLAY_CONSISTENCY:.6f} phase={phase} budget_remaining={budget_remaining_ratio:.4f}"
        )

    print(
        "[canary-gate] OK "
        f"phase={phase} budget_remaining_ratio={budget_remaining_ratio:.4f} "
        f"black_frame_rate={black_frame_rate:.6f} "
        f"command_failure_rate={command_failure_rate:.6f} "
        f"recovery_latency_ms_p95={recovery_latency_ms_p95:.2f} "
        f"selection_replay_consistency={selection_replay_consistency:.6f}"
    )


if __name__ == "__main__":
    main()
