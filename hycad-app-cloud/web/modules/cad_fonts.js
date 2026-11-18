import { fetchVerifiedAsset } from "./engine_loader.js";
import { normalizeWasmValue } from "./wasm_value.js";

const MAX_FONT_BYTES = 25 * 1024 * 1024;

/** Fetch bundled drawing fonts after the workspace can accept commands. */
export async function loadDeferredCadFonts(app, manifestUrl, { signal = new AbortController().signal } = {}) {
  const stats = normalizeWasmValue(app.get_text_cache_stats());
  if (stats?.font_probe?.ready) return;

  const response = await fetch(manifestUrl, { signal, cache: "no-cache", priority: "low" });
  if (!response.ok) throw new Error(`CAD font manifest returned HTTP ${response.status}`);
  const { version, fonts } = await response.json();
  if (version !== 1 || !Array.isArray(fonts)) throw new Error("Invalid CAD font manifest");

  for (const font of fonts) {
    const url = new URL(font.url, manifestUrl);
    if (url.origin !== new URL(manifestUrl).origin || !/^[a-f\d]{64}$/.test(font.sha256) ||
        !Number.isSafeInteger(font.bytes) || font.bytes <= 0 || font.bytes > MAX_FONT_BYTES ||
        typeof font.family !== "string" || !font.family) throw new Error("Invalid CAD font manifest entry");

    const options = { bytes: font.bytes, sha256: font.sha256, signal, priority: "low" };
    const bytes = await fetchVerifiedAsset(url.href, { ...options, cache: "default" }).catch((error) => {
      if (signal.aborted) throw error;
      url.searchParams.set("hycad_retry", "1");
      return fetchVerifiedAsset(url.href, { ...options, cache: "reload" });
    });
    if (signal.aborted) return;
    if (!app.load_runtime_font_data(bytes, font.family)) throw new Error(`CAD font registration failed: ${font.family}`);
  }
}
