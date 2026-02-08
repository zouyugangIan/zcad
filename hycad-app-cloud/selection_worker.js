const workerState = {
  entities: [],
  index: null,
  visited: null,
  visitToken: 1,
};

function normalizeMode(mode) {
  return mode === "crossing" ? "crossing" : "window";
}

function normalizeRect(rect) {
  const x1 = Number(rect?.x1 ?? 0);
  const y1 = Number(rect?.y1 ?? 0);
  const x2 = Number(rect?.x2 ?? 0);
  const y2 = Number(rect?.y2 ?? 0);
  return {
    minX: Math.min(x1, x2),
    minY: Math.min(y1, y2),
    maxX: Math.max(x1, x2),
    maxY: Math.max(y1, y2),
  };
}

function intersects(entity, rect) {
  return !(
    entity.max_x < rect.minX ||
    entity.min_x > rect.maxX ||
    entity.max_y < rect.minY ||
    entity.min_y > rect.maxY
  );
}

function contained(entity, rect) {
  return (
    entity.min_x >= rect.minX &&
    entity.max_x <= rect.maxX &&
    entity.min_y >= rect.minY &&
    entity.max_y <= rect.maxY
  );
}

function filterByRect(rect, mode) {
  const ids = [];
  if (!workerState.entities.length) {
    return ids;
  }

  const candidates = queryCandidateIndices(rect);

  if (mode === "crossing") {
    for (const idx of candidates) {
      const entity = workerState.entities[idx];
      if (intersects(entity, rect)) {
        ids.push(entity.id);
      }
    }
  } else {
    for (const idx of candidates) {
      const entity = workerState.entities[idx];
      if (contained(entity, rect)) {
        ids.push(entity.id);
      }
    }
  }

  return ids;
}

function replaceEntitiesFromObjectArray(entities) {
  if (!Array.isArray(entities)) {
    workerState.entities = [];
    return;
  }

  workerState.entities = entities.filter((entry) => {
    return (
      entry &&
      typeof entry.id === "string" &&
      Number.isFinite(entry.min_x) &&
      Number.isFinite(entry.min_y) &&
      Number.isFinite(entry.max_x) &&
      Number.isFinite(entry.max_y)
    );
  });

  buildSpatialIndex();
}

function replaceEntitiesFromPacked(ids, bounds) {
  if (!Array.isArray(ids)) {
    workerState.entities = [];
    return;
  }

  const packed = bounds instanceof Float64Array
    ? bounds
    : bounds instanceof ArrayBuffer
      ? new Float64Array(bounds)
      : null;

  if (!packed || packed.length < ids.length * 4) {
    workerState.entities = [];
    return;
  }

  const entities = new Array(ids.length);
  for (let i = 0; i < ids.length; i += 1) {
    entities[i] = {
      id: ids[i],
      min_x: packed[i * 4 + 0],
      min_y: packed[i * 4 + 1],
      max_x: packed[i * 4 + 2],
      max_y: packed[i * 4 + 3],
    };
  }
  workerState.entities = entities;
  buildSpatialIndex();
}

function replaceEntities(payload) {
  if (Array.isArray(payload.entities)) {
    replaceEntitiesFromObjectArray(payload.entities);
    return;
  }

  if (Array.isArray(payload.ids) && (payload.bounds instanceof ArrayBuffer || payload.bounds instanceof Float64Array)) {
    replaceEntitiesFromPacked(payload.ids, payload.bounds);
    return;
  }

  workerState.entities = [];
  workerState.index = null;
  workerState.visited = null;
  workerState.visitToken = 1;
}

function nextVisitToken() {
  workerState.visitToken += 1;
  if (workerState.visitToken >= 0xfffffff0) {
    if (workerState.visited) {
      workerState.visited.fill(0);
    }
    workerState.visitToken = 1;
  }
  return workerState.visitToken;
}

function buildSpatialIndex() {
  const entities = workerState.entities;
  const count = entities.length;
  if (!count) {
    workerState.index = null;
    workerState.visited = null;
    workerState.visitToken = 1;
    return;
  }

  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;

  for (const entity of entities) {
    if (entity.min_x < minX) minX = entity.min_x;
    if (entity.min_y < minY) minY = entity.min_y;
    if (entity.max_x > maxX) maxX = entity.max_x;
    if (entity.max_y > maxY) maxY = entity.max_y;
  }

  if (!Number.isFinite(minX) || !Number.isFinite(minY) || !Number.isFinite(maxX) || !Number.isFinite(maxY)) {
    workerState.index = null;
    workerState.visited = new Uint32Array(count);
    workerState.visitToken = 1;
    return;
  }

  const extentX = Math.max(maxX - minX, 1e-9);
  const extentY = Math.max(maxY - minY, 1e-9);
  const targetCells = Math.max(16, Math.min(64, Math.ceil(Math.sqrt(count / 48))));
  const cellWidth = extentX / targetCells;
  const cellHeight = extentY / targetCells;
  const buckets = new Map();
  const overflow = [];
  const maxSpanPerAxis = 12;

  for (let i = 0; i < count; i += 1) {
    const entity = entities[i];
    const sx = Math.max(0, Math.min(targetCells - 1, Math.floor((entity.min_x - minX) / cellWidth)));
    const ex = Math.max(0, Math.min(targetCells - 1, Math.floor((entity.max_x - minX) / cellWidth)));
    const sy = Math.max(0, Math.min(targetCells - 1, Math.floor((entity.min_y - minY) / cellHeight)));
    const ey = Math.max(0, Math.min(targetCells - 1, Math.floor((entity.max_y - minY) / cellHeight)));

    if (ex - sx + 1 > maxSpanPerAxis || ey - sy + 1 > maxSpanPerAxis) {
      overflow.push(i);
      continue;
    }

    for (let cx = sx; cx <= ex; cx += 1) {
      for (let cy = sy; cy <= ey; cy += 1) {
        const key = `${cx}:${cy}`;
        let bucket = buckets.get(key);
        if (!bucket) {
          bucket = [];
          buckets.set(key, bucket);
        }
        bucket.push(i);
      }
    }
  }

  workerState.index = {
    minX,
    minY,
    maxX,
    maxY,
    cells: targetCells,
    cellWidth,
    cellHeight,
    buckets,
    overflow,
  };
  workerState.visited = new Uint32Array(count);
  workerState.visitToken = 1;
}

function queryCandidateIndices(rect) {
  const entities = workerState.entities;
  const count = entities.length;
  if (!count) {
    return [];
  }

  const index = workerState.index;
  if (!index || !workerState.visited) {
    const all = new Array(count);
    for (let i = 0; i < count; i += 1) {
      all[i] = i;
    }
    return all;
  }

  const startX = Math.max(0, Math.min(index.cells - 1, Math.floor((rect.minX - index.minX) / index.cellWidth)));
  const endX = Math.max(0, Math.min(index.cells - 1, Math.floor((rect.maxX - index.minX) / index.cellWidth)));
  const startY = Math.max(0, Math.min(index.cells - 1, Math.floor((rect.minY - index.minY) / index.cellHeight)));
  const endY = Math.max(0, Math.min(index.cells - 1, Math.floor((rect.maxY - index.minY) / index.cellHeight)));

  const token = nextVisitToken();
  const result = [];
  const visited = workerState.visited;

  for (let cx = startX; cx <= endX; cx += 1) {
    for (let cy = startY; cy <= endY; cy += 1) {
      const bucket = index.buckets.get(`${cx}:${cy}`);
      if (!bucket) {
        continue;
      }

      for (let i = 0; i < bucket.length; i += 1) {
        const idx = bucket[i];
        if (visited[idx] === token) {
          continue;
        }
        visited[idx] = token;
        result.push(idx);
      }
    }
  }

  for (let i = 0; i < index.overflow.length; i += 1) {
    const idx = index.overflow[i];
    if (visited[idx] === token) {
      continue;
    }
    visited[idx] = token;
    result.push(idx);
  }

  return result;
}

self.onmessage = (event) => {
  const payload = event.data || {};
  const type = payload.type;

  if (type === "init" || type === "update") {
    replaceEntities(payload);
    self.postMessage({
      type: "ready",
      count: workerState.entities.length,
      version: payload.version || 0,
      request_id: payload.request_id || 0,
    });
    return;
  }

  if (type === "cancel") {
    self.postMessage({
      type: "cancelled",
      generation: payload.generation || 0,
    });
    return;
  }

  if (type === "preview" || type === "commit") {
    const mode = normalizeMode(payload.mode);
    const rect = normalizeRect(payload.rect || payload);
    const start = self.performance && self.performance.now ? self.performance.now() : Date.now();
    const ids = filterByRect(rect, mode);
    const end = self.performance && self.performance.now ? self.performance.now() : Date.now();

    self.postMessage({
      type: type === "preview" ? "preview_result" : "commit_result",
      generation: payload.generation || 0,
      mode,
      count: ids.length,
      ids,
      elapsed_ms: Math.max(0, end - start),
    });
  }
};
