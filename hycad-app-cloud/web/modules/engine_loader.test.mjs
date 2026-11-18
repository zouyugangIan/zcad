import assert from "node:assert/strict";
import test from "node:test";
import { createHash } from "node:crypto";
import { gzipSync } from "node:zlib";
import { loadCadEngine } from "./engine_loader.js";

const WASM_URL = "https://hycad.test/engine/pkg/hycad_app_cloud_bg.wasm";
const MANIFEST_URL = WASM_URL + ".manifest.json";
const raw = Uint8Array.from([0, 97, 115, 109, 1, 0, 0, 0]);
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const nativeSetTimeout = globalThis.setTimeout;

function fixture(parts = 2) {
  const size = Math.ceil(raw.length / parts);
  const encoded = [];
  const chunks = [];
  for (let start = 0; start < raw.length; start += size) {
    const bytes = raw.slice(start, start + size);
    const gzip = gzipSync(bytes);
    const url = `chunks/${hash(raw)}/${String(chunks.length).padStart(4, "0")}.wasm.gz`;
    encoded.push(gzip);
    chunks.push({ url, bytes: bytes.length, encoded_bytes: gzip.length, sha256: hash(bytes) });
  }
  const manifest = { version: 1, sha256: hash(raw), bytes: raw.length, compression: "gzip", chunks };
  return { manifest, encoded, urls: chunks.map((chunk) => new URL(chunk.url, MANIFEST_URL).href) };
}

function environment(t, respond, { storageFailure, shortTimeouts = false } = {}) {
  const descriptors = new Map(["fetch", "caches", "setTimeout", "clearTimeout", "DecompressionStream"].map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  const stored = new Map();
  const key = (request) => typeof request === "string" ? request : request.url;
  const cache = {
    async match(request) {
      if (storageFailure === "match") throw new Error("storage read denied");
      return stored.get(key(request))?.clone();
    },
    async put(request, response) {
      if (storageFailure === "put") throw new Error("quota exceeded");
      stored.set(key(request), response.clone());
    },
    async delete(request) { return stored.delete(key(request)); },
  };
  globalThis.caches = {
    async open() {
      if (storageFailure === "open") throw new Error("private browsing storage denied");
      return cache;
    },
  };
  globalThis.fetch = respond;
  if (shortTimeouts) {
    globalThis.setTimeout = (callback, ms, ...args) => nativeSetTimeout(callback, ms === 30_000 ? 5 : ms, ...args);
  }
  t.after(() => {
    for (const [key, descriptor] of descriptors) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else delete globalThis[key];
    }
  });
  return { stored, cache };
}

function initializer(onInit = () => {}) {
  return ({ module_or_path }) => {
    assert.deepEqual(new Uint8Array(module_or_path), raw);
    const module = new WebAssembly.Module(module_or_path);
    onInit();
    return module;
  };
}

function responseFor(f, counts, override = () => undefined) {
  return async (request, options) => {
    const actual = new URL(request);
    const retry = actual.searchParams.get("hycad_retry");
    actual.searchParams.delete("hycad_retry");
    const url = actual.href;
    counts.set(url, (counts.get(url) || 0) + 1);
    const changed = await override(url, options, counts.get(url), retry);
    if (changed !== undefined) return changed;
    if (url === MANIFEST_URL) return Response.json(f.manifest);
    const index = f.urls.indexOf(url);
    if (index < 0) throw new Error(`unexpected request ${url}`);
    return new Response(f.encoded[index], { headers: { "Content-Type": "application/gzip" } });
  };
}

test("verified chunks persist across loads without redownloading, with exact progress", async (t) => {
  const f = fixture();
  const counts = new Map();
  environment(t, responseFor(f, counts));
  const first = [];
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL, onProgress: (event) => first.push(event) });
  const second = [];
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL, onProgress: (event) => second.push(event) });
  assert.equal(counts.get(MANIFEST_URL), 2);
  for (const url of f.urls) assert.equal(counts.get(url), 1);
  assert.equal(first.at(-1).phase, "compile");
  assert.equal(first.at(-1).received, f.encoded.reduce((sum, bytes) => sum + bytes.length, 0));
  assert.equal(second.at(-1).cached, f.urls.length);
  assert.equal(second.at(-1).completed, f.urls.length);
  assert.ok(second.every((event) => event.received <= event.total));
});

test("a corrupted network chunk is retried alone and never initialized before validation", async (t) => {
  const f = fixture();
  const counts = new Map();
  environment(t, responseFor(f, counts, (url, _options, attempt) => {
    if (url === f.urls[1] && attempt === 1) return new Response(gzipSync(Uint8Array.from([1, 0, 0, 1])));
  }));
  let initialized = 0;
  await loadCadEngine(initializer(() => initialized++), { wasmUrl: WASM_URL });
  assert.equal(initialized, 1);
  assert.equal(counts.get(f.urls[0]), 1);
  assert.equal(counts.get(f.urls[1]), 2);
});

test("corrupted cached chunks are rejected and only their entries are replaced", async (t) => {
  const f = fixture();
  const counts = new Map();
  const { stored } = environment(t, responseFor(f, counts));
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL });
  stored.set(f.urls[1], new Response(gzipSync(Uint8Array.from([1, 0, 0, 1]))));
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL });
  assert.equal(counts.get(f.urls[0]), 1);
  assert.equal(counts.get(f.urls[1]), 2);
});

test("a chunk request timeout can retry without restarting healthy chunks", async (t) => {
  const f = fixture();
  const counts = new Map();
  environment(t, responseFor(f, counts, (url, options, attempt, retry) => {
    if (url === f.urls[1] && attempt === 1) return new Promise((_, reject) => {
      options.signal.addEventListener("abort", () => reject(options.signal.reason), { once: true });
    });
    if (url === f.urls[1]) {
      assert.equal(retry, "1");
      assert.equal(options.cache, "reload");
    }
  }), { shortTimeouts: true });
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL });
  assert.equal(counts.get(f.urls[0]), 1);
  assert.equal(counts.get(f.urls[1]), 2);
});

test("two stalled requests are recovered from the same-origin backup and cached under the original URL", async (t) => {
  const f = fixture();
  const chunk = f.manifest.chunks[1];
  chunk.recovery_url = chunk.url.replace(/([^/]+)$/, "recovery/$1");
  const recoveryUrl = new URL(chunk.recovery_url, MANIFEST_URL).href;
  const counts = new Map();
  environment(t, responseFor(f, counts, (url, options) => {
    if (url === f.urls[1]) return new Promise((_, reject) => {
      options.signal.addEventListener("abort", () => reject(options.signal.reason), { once: true });
    });
    if (url === recoveryUrl) return new Response(f.encoded[1]);
  }), { shortTimeouts: true });
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL });
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL });
  assert.equal(counts.get(f.urls[0]), 1);
  assert.equal(counts.get(f.urls[1]), 2);
  assert.equal(counts.get(recoveryUrl), 1);
  assert.equal(counts.has(WASM_URL), false);
});

test("a connection making progress can start the engine after three minutes", async (t) => {
  const f = fixture(1);
  const counts = new Map();
  const timers = new Map();
  let elapsed = 0;
  environment(t, responseFor(f, counts, (url) => {
    if (url !== f.urls[0]) return undefined;
    const encoded = f.encoded[0];
    const pieceBytes = Math.ceil(encoded.length / 14);
    let offset = 0;
    return new Response(new ReadableStream({
      pull(controller) {
        elapsed += 20_000;
        for (const [id, timer] of timers) {
          if (timer.deadline > elapsed) continue;
          timers.delete(id);
          timer.fire();
        }
        const piece = encoded.subarray(offset, offset + pieceBytes);
        controller.enqueue(piece);
        offset += piece.length;
        if (offset === encoded.length) controller.close();
      },
    }, { highWaterMark: 0 }));
  }));
  const nativeClearTimeout = globalThis.clearTimeout;
  globalThis.setTimeout = (callback, ms, ...args) => {
    if (ms !== 30_000 && ms < 180_000) return nativeSetTimeout(callback, ms, ...args);
    const id = Symbol("request timeout");
    timers.set(id, { deadline: elapsed + ms, fire: () => callback(...args) });
    return id;
  };
  globalThis.clearTimeout = (id) => {
    if (typeof id === "symbol") timers.delete(id);
    else nativeClearTimeout(id);
  };
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL });
  assert.equal(counts.get(f.urls[0]), 1);
  assert.ok(elapsed > 180_000);
  assert.equal(timers.size, 0);
});

test("a repeatedly stalled chunk switches to a verified full engine", async (t) => {
  const f = fixture();
  const counts = new Map();
  environment(t, responseFor(f, counts, (url, options) => {
    if (url === WASM_URL) return new Response(raw);
    if (url === f.urls[1]) return new Promise((_, reject) => {
      options.signal.addEventListener("abort", () => reject(options.signal.reason), { once: true });
    });
  }), { shortTimeouts: true });
  const progress = [];
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL, onProgress: (event) => progress.push(event) });
  assert.equal(counts.get(f.urls[1]), 3);
  assert.equal(counts.get(WASM_URL), 1);
  assert.ok(progress.some(({ phase, received }) => phase === "fallback" && received === raw.length));
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL });
  assert.equal(counts.get(f.urls[1]), 3);
  assert.equal(counts.get(WASM_URL), 1);
});

test("a wrong full engine digest after chunk failure blocks initialization", async (t) => {
  const f = fixture();
  const counts = new Map();
  const wrongEngine = raw.slice();
  wrongEngine[0] = 1;
  environment(t, responseFor(f, counts, (url) => {
    if (url === WASM_URL) return new Response(wrongEngine);
    if (url === f.urls[1]) return new Response(null, { status: 503 });
  }));
  let initialized = false;
  await assert.rejects(loadCadEngine(initializer(() => initialized = true), { wasmUrl: WASM_URL }), /raw fallback integrity check failed/);
  assert.equal(initialized, false);
});

for (const storageFailure of ["open", "match", "put"]) {
  test(`CacheStorage ${storageFailure} failure still permits a verified startup`, async (t) => {
    const f = fixture();
    const counts = new Map();
    environment(t, responseFor(f, counts), { storageFailure });
    await loadCadEngine(initializer(), { wasmUrl: WASM_URL });
    for (const url of f.urls) assert.equal(counts.get(url), 1);
  });
}

test("manifest 404 uses raw WASM and reports download progress", async (t) => {
  const counts = new Map();
  environment(t, async (request) => {
    const url = String(request);
    counts.set(url, (counts.get(url) || 0) + 1);
    return url === MANIFEST_URL ? new Response(null, { status: 404 }) : new Response(raw, { headers: { "Content-Length": String(raw.length) } });
  });
  const progress = [];
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL, onProgress: (event) => progress.push(event) });
  assert.equal(counts.get(WASM_URL), 1);
  assert.ok(progress.some((event) => event.phase === "download" && event.received === raw.length));
});

test("non-404 manifest errors are reported instead of silently redownloading raw WASM", async (t) => {
  let rawRequests = 0;
  environment(t, async (request) => {
    if (String(request) === WASM_URL) rawRequests++;
    return new Response(null, { status: 503 });
  });
  await assert.rejects(loadCadEngine(initializer(), { wasmUrl: WASM_URL }), /HTTP 503/);
  assert.equal(rawRequests, 0);
});

test("missing gzip support uses verified raw WASM", async (t) => {
  const f = fixture();
  const counts = new Map();
  environment(t, responseFor(f, counts, (url) => url === WASM_URL ? new Response(raw) : undefined));
  globalThis.DecompressionStream = undefined;
  await loadCadEngine(initializer(), { wasmUrl: WASM_URL });
  assert.equal(counts.get(WASM_URL), 1);
  for (const url of f.urls) assert.equal(counts.get(url), undefined);
});

test("invalid complete WASM digest prevents initialization even when every chunk is valid", async (t) => {
  const f = fixture();
  f.manifest.sha256 = "0".repeat(64);
  const counts = new Map();
  environment(t, responseFor(f, counts));
  let initialized = 0;
  await assert.rejects(loadCadEngine(initializer(() => initialized++), { wasmUrl: WASM_URL }), /integrity check failed after assembling/);
  assert.equal(initialized, 0);
});
