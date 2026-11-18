const CACHE_NAME = "hycad-engine-chunks-v1";
const REQUEST_IDLE_TIMEOUT_MS = 30_000;
const OVERALL_TIMEOUT_MS = 180_000;
const CACHE_TIMEOUT_MS = 1_000;
const CHUNK_ATTEMPTS = 3;
const CONCURRENCY = 5;
const MAX_WASM_BYTES = 128 * 1024 * 1024;

function abortError(signal) {
  return signal.reason instanceof Error
    ? signal.reason
    : new Error("Engine download was cancelled");
}

function checkSignal(signal) {
  if (signal.aborted) throw abortError(signal);
}

function withSignal(promise, signal) {
  checkSignal(signal);
  return new Promise((resolve, reject) => {
    const aborted = () => reject(abortError(signal));
    signal.addEventListener("abort", aborted, { once: true });
    Promise.resolve(promise).then(resolve, reject).finally(() => {
      signal.removeEventListener("abort", aborted);
    });
  });
}

async function optionalCache(action) {
  let timer;
  try {
    return await Promise.race([
      Promise.resolve().then(action),
      new Promise((resolve) => { timer = setTimeout(() => resolve(null), CACHE_TIMEOUT_MS); }),
    ]);
  } catch {
    // Private browsing, quota limits and unavailable storage must not prevent CAD.
    return null;
  } finally {
    clearTimeout(timer);
  }
}

async function sha256(bytes) {
  if (!globalThis.crypto?.subtle) throw new Error("Secure Web Crypto is required to verify the CAD engine");
  const digest = await globalThis.crypto.subtle.digest("SHA-256", bytes);
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

async function fetchBytes(url, { signal, onBytes, allow404 = false, onResponse } = {}) {
  const request = new AbortController();
  const parentAborted = () => request.abort(abortError(signal));
  signal.addEventListener("abort", parentAborted, { once: true });
  let timer;
  const resetIdleTimeout = () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      request.abort(new Error("Engine download stalled for 30 seconds; retry to reuse downloaded chunks"));
    }, REQUEST_IDLE_TIMEOUT_MS);
  };
  resetIdleTimeout();
  let reader;
  const requestAborted = () => { if (reader) void reader.cancel(abortError(request.signal)).catch(() => {}); };
  request.signal.addEventListener("abort", requestAborted, { once: true });
  try {
    checkSignal(signal);
    return await withSignal((async () => {
      const response = await fetch(url, { signal: request.signal, cache: "no-cache" });
      checkSignal(request.signal);
      if (response.status === 404 && allow404) return null;
      if (!response.ok) throw new Error(`Engine download failed: HTTP ${response.status} (${new URL(url).pathname})`);
      resetIdleTimeout();
      onResponse?.(response);
      if (!response.body?.getReader) {
        const bytes = new Uint8Array(await response.arrayBuffer());
        checkSignal(request.signal);
        onBytes?.(bytes.length);
        return bytes;
      }
      reader = response.body.getReader();
      const chunks = [];
      let length = 0;
      while (true) {
        const { done, value } = await reader.read();
        checkSignal(request.signal);
        if (done) break;
        if (value.byteLength > 0) resetIdleTimeout();
        chunks.push(value);
        length += value.byteLength;
        onBytes?.(length);
      }
      const bytes = new Uint8Array(length);
      let offset = 0;
      for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.byteLength; }
      return bytes;
    })(), request.signal);
  } finally {
    clearTimeout(timer);
    signal.removeEventListener("abort", parentAborted);
    request.signal.removeEventListener("abort", requestAborted);
    try { reader?.releaseLock(); } catch { /* An aborted read may still be settling. */ }
  }
}

function validateManifest(manifest, manifestUrl, wasmUrl) {
  const hash = /^[a-f\d]{64}$/i;
  if (manifest?.version !== 1 || manifest.compression !== "gzip" || !hash.test(manifest.sha256) ||
      !Number.isSafeInteger(manifest.bytes) || manifest.bytes <= 0 || manifest.bytes > MAX_WASM_BYTES ||
      !Array.isArray(manifest.chunks) || manifest.chunks.length === 0 || manifest.chunks.length > 1024) {
    throw new Error("Invalid CAD engine chunk manifest");
  }
  let rawSize = 0;
  let encodedSize = 0;
  const chunks = manifest.chunks.map((chunk) => {
    const url = new URL(chunk.url, manifestUrl);
    if (typeof chunk.url !== "string" || url.origin !== wasmUrl.origin ||
        !Number.isSafeInteger(chunk.bytes) || chunk.bytes <= 0 ||
        !Number.isSafeInteger(chunk.encoded_bytes) || chunk.encoded_bytes <= 0 ||
        !hash.test(chunk.sha256)) throw new Error("Invalid CAD engine chunk entry");
    rawSize += chunk.bytes;
    encodedSize += chunk.encoded_bytes;
    return { ...chunk, url: url.href };
  });
  if (rawSize !== manifest.bytes || !Number.isSafeInteger(encodedSize)) {
    throw new Error("CAD engine chunk sizes do not match the manifest");
  }
  return { ...manifest, chunks, encodedSize };
}

async function decompressChunk(encoded, chunk) {
  if (encoded.byteLength !== chunk.encoded_bytes) throw new Error("CAD engine compressed chunk size mismatch");
  const stream = new Response(encoded).body.pipeThrough(new DecompressionStream("gzip"));
  const bytes = new Uint8Array(await new Response(stream).arrayBuffer());
  if (bytes.byteLength !== chunk.bytes || await sha256(bytes) !== chunk.sha256.toLowerCase()) {
    throw new Error("CAD engine chunk integrity check failed");
  }
  return bytes;
}

async function downloadChunks(manifest, signal, onProgress) {
  const cache = await optionalCache(() => globalThis.caches?.open(CACHE_NAME));
  const received = manifest.chunks.map(() => 0);
  const complete = manifest.chunks.map(() => false);
  const cached = manifest.chunks.map(() => false);
  const output = new Array(manifest.chunks.length);
  const progress = () => {
    if (!signal.aborted) onProgress?.({
      phase: "download",
      received: received.reduce((sum, bytes) => sum + bytes, 0),
      total: manifest.encodedSize,
      completed: complete.filter(Boolean).length,
      chunks: manifest.chunks.length,
      cached: cached.filter(Boolean).length,
    });
  };
  progress();
  let next = 0;
  async function loadChunk(index) {
    const chunk = manifest.chunks[index];
    const existing = cache ? await optionalCache(() => cache.match(chunk.url)) : null;
    if (existing) {
      try {
        const encoded = new Uint8Array(await withSignal(existing.arrayBuffer(), signal));
        const bytes = await withSignal(decompressChunk(encoded, chunk), signal);
        received[index] = encoded.length;
        complete[index] = true;
        cached[index] = true;
        progress();
        return bytes;
      } catch (error) {
        checkSignal(signal);
        await optionalCache(() => cache.delete(chunk.url));
      }
    }
    let lastError;
    for (let attempt = 0; attempt < CHUNK_ATTEMPTS; attempt += 1) {
      checkSignal(signal);
      received[index] = 0;
      progress();
      try {
        const encoded = await fetchBytes(chunk.url, {
          signal,
          onBytes: (bytes) => { received[index] = Math.min(bytes, chunk.encoded_bytes); progress(); },
        });
        const bytes = await withSignal(decompressChunk(encoded, chunk), signal);
        checkSignal(signal);
        if (cache) await optionalCache(() => cache.put(chunk.url, new Response(encoded, {
          headers: { "Content-Type": "application/gzip" },
        })));
        checkSignal(signal);
        received[index] = encoded.length;
        complete[index] = true;
        progress();
        return bytes;
      } catch (error) {
        checkSignal(signal);
        lastError = error;
      }
    }
    throw new Error(`Could not load CAD engine chunk ${index + 1}/${manifest.chunks.length}: ${lastError?.message || lastError}`);
  }
  await Promise.all(Array.from({ length: Math.min(CONCURRENCY, manifest.chunks.length) }, async () => {
    while (next < manifest.chunks.length) {
      checkSignal(signal);
      const index = next++;
      output[index] = await loadChunk(index);
    }
  }));
  const raw = new Uint8Array(manifest.bytes);
  let offset = 0;
  for (const chunk of output) { raw.set(chunk, offset); offset += chunk.length; }
  if (await withSignal(sha256(raw), signal) !== manifest.sha256.toLowerCase()) {
    throw new Error("CAD engine integrity check failed after assembling all chunks");
  }
  return { raw, cached: cached.filter(Boolean).length };
}

/** One verified engine loader shared by the workspace and its DXF parser worker. */
export async function loadCadEngine(init, { wasmUrl, onProgress } = {}) {
  const url = new URL(wasmUrl, globalThis.location?.href || import.meta.url);
  const manifestUrl = new URL(url);
  manifestUrl.pathname += ".manifest.json";
  const controller = new AbortController();
  const timer = setTimeout(() => {
    controller.abort(new Error("CAD engine loading exceeded 180 seconds; retry to reuse verified cached chunks"));
  }, OVERALL_TIMEOUT_MS);
  try {
    const metadata = await fetchBytes(manifestUrl.href, { signal: controller.signal, allow404: true });
    const manifest = metadata === null ? null : validateManifest(JSON.parse(new TextDecoder().decode(metadata)), manifestUrl, url);
    let raw;
    let cached = 0;
    if (manifest && typeof DecompressionStream === "function") {
      ({ raw, cached } = await downloadChunks(manifest, controller.signal, onProgress));
    } else {
      let total = manifest?.bytes || 0;
      raw = await fetchBytes(url.href, {
        signal: controller.signal,
        onResponse(response) {
          // Streams expose decoded bytes, so a compressed HTTP Content-Length is not a valid total.
          if (!total && !response.headers.get("content-encoding")) total = Number(response.headers.get("content-length")) || 0;
        },
        onBytes: (received) => onProgress?.({ phase: "download", received, total, completed: 0, chunks: 1, cached: 0 }),
      });
      if (manifest && (raw.length !== manifest.bytes || await withSignal(sha256(raw), controller.signal) !== manifest.sha256.toLowerCase())) {
        throw new Error("CAD engine raw fallback integrity check failed");
      }
    }
    checkSignal(controller.signal);
    onProgress?.({ phase: "compile", received: manifest?.encodedSize || raw.length, total: manifest?.encodedSize || raw.length, completed: manifest?.chunks.length || 1, chunks: manifest?.chunks.length || 1, cached });
    return await withSignal(Promise.resolve().then(() => init({ module_or_path: raw.buffer })), controller.signal);
  } catch (error) {
    controller.abort(error);
    throw error;
  } finally {
    clearTimeout(timer);
  }
}
