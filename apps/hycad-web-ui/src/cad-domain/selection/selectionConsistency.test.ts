import { describe, expect, it } from "vitest";

import {
  createSelectionControllerState,
  reduceSelectionController,
  type SelectionControllerState
} from "./selectionController";
import type { SelectionEntityId, SelectionModifier } from "./selectionDomain";

interface ReplayOperation {
  kind: "pick" | "box";
  modifier: SelectionModifier;
  ids: SelectionEntityId[];
  clearOnNoHit: boolean;
}

function createRng(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state * 1664525 + 1013904223) >>> 0;
    return state / 0x100000000;
  };
}

function randomModifier(rng: () => number): SelectionModifier {
  const value = rng();
  if (value < 0.34) {
    return "replace";
  }
  if (value < 0.67) {
    return "add";
  }
  return "toggle";
}

function randomIds(
  rng: () => number,
  pool: readonly SelectionEntityId[],
  maxLen: number
): SelectionEntityId[] {
  const count = Math.floor(rng() * (maxLen + 1));
  const ids: SelectionEntityId[] = [];
  for (let index = 0; index < count; index += 1) {
    ids.push(pool[Math.floor(rng() * pool.length)] ?? pool[0]);
  }
  return ids;
}

function generateReplay(seed: number, length: number): ReplayOperation[] {
  const rng = createRng(seed);
  const pool = Array.from({ length: 24 }, (_, index) => `id-${String(index + 1).padStart(2, "0")}`);
  const replay: ReplayOperation[] = [];
  for (let step = 0; step < length; step += 1) {
    const kind = rng() < 0.55 ? "pick" : "box";
    const modifier = randomModifier(rng);
    const ids = kind === "pick" ? randomIds(rng, pool, 1) : randomIds(rng, pool, 8);
    replay.push({
      kind,
      modifier,
      ids,
      clearOnNoHit: rng() < 0.4
    });
  }
  return replay;
}

function applyModel(
  selected: Set<SelectionEntityId>,
  ids: SelectionEntityId[],
  modifier: SelectionModifier
): Set<SelectionEntityId> {
  const deduped = [...new Set(ids)];
  const next = new Set(selected);
  if (modifier === "replace") {
    return new Set(deduped);
  }
  if (modifier === "add") {
    for (const id of deduped) {
      next.add(id);
    }
    return next;
  }
  for (const id of deduped) {
    if (next.has(id)) {
      next.delete(id);
    } else {
      next.add(id);
    }
  }
  return next;
}

function replayController(operations: readonly ReplayOperation[]): SelectionControllerState {
  let state = createSelectionControllerState();
  let generation = 0;

  for (const operation of operations) {
    generation += 1;
    if (operation.kind === "pick") {
      if (operation.ids.length > 0) {
        state = reduceSelectionController(state, {
          type: "pick",
          entityId: operation.ids[0]!,
          modifier: operation.modifier
        });
      } else {
        state = reduceSelectionController(state, {
          type: "drag.commit",
          ids: [],
          generation,
          modifier: operation.modifier,
          clearOnNoHit: operation.clearOnNoHit
        });
      }
      state = reduceSelectionController(state, { type: "settle" });
      continue;
    }

    state = reduceSelectionController(state, {
      type: "drag.start",
      mode: generation % 2 === 0 ? "window" : "crossing",
      modifier: operation.modifier
    });
    state = reduceSelectionController(state, {
      type: "drag.preview",
      ids: operation.ids,
      generation
    });
    state = reduceSelectionController(state, {
      type: "drag.commit",
      ids: operation.ids,
      generation,
      modifier: operation.modifier,
      clearOnNoHit: operation.clearOnNoHit
    });
    state = reduceSelectionController(state, { type: "settle" });
  }

  return state;
}

function replayModel(operations: readonly ReplayOperation[]): SelectionEntityId[] {
  let selected = new Set<SelectionEntityId>();
  for (const operation of operations) {
    if (operation.ids.length === 0) {
      if (operation.modifier === "replace" && operation.clearOnNoHit) {
        selected = new Set();
      }
      continue;
    }
    selected = applyModel(selected, operation.ids, operation.modifier);
  }
  return [...selected].sort((left, right) => left.localeCompare(right));
}

describe("selection consistency replay", () => {
  it("is deterministic across random modifier + pick/box sequences", () => {
    const seeds = [7, 42, 314159, 20260222];
    for (const seed of seeds) {
      const replay = generateReplay(seed, 240);
      const first = replayController(replay);
      const second = replayController(replay);
      const model = replayModel(replay);

      expect(first.selection.selectedIds).toEqual(second.selection.selectedIds);
      expect(first.selection.selectedIds).toEqual(model);
      expect(first.selection.previewIds).toEqual([]);
      expect(first.phase).toBe("idle");
    }
  });
});
