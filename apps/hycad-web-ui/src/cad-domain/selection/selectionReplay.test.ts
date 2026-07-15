import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

import {
  createSelectionControllerState,
  reduceSelectionController,
  type SelectionControllerEvent
} from "./selectionController";

interface ReplayFixture {
  schema_version: string;
  profile: string;
  description: string;
  steps: SelectionControllerEvent[];
}

function loadReplayFixture(): ReplayFixture {
  const path = resolve(
    process.cwd(),
    "tests/replay/selection_stress_replay_2026.json",
  );
  const raw = readFileSync(path, "utf-8");
  return JSON.parse(raw) as ReplayFixture;
}

describe("selection stress replay fixture", () => {
  it("replays stress scenario without stale or dangling preview state", () => {
    const fixture = loadReplayFixture();
    expect(fixture.schema_version).toBe("selection_replay.v1");
    expect(fixture.steps.length).toBeGreaterThan(8);

    let state = createSelectionControllerState(undefined, { clearOnNoHit: true });
    for (const step of fixture.steps) {
      state = reduceSelectionController(state, step);
    }

    expect(state.phase).toBe("idle");
    expect(state.selection.previewIds).toEqual([]);
    expect(state.selection.selectedIds).toEqual(["id-777"]);
  });
});
