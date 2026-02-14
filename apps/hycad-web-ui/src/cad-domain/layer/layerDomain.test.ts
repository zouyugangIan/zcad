import { describe, expect, it } from "vitest";

import {
  buildLayerRenderConfig,
  createInitialLayers,
  toggleLayerLock,
  toggleLayerVisibility,
  updateLayerColor,
  updateLayerLineweight
} from "./layerDomain";

describe("layer domain", () => {
  it("toggles visibility and lock states", () => {
    let layers = createInitialLayers();
    layers = toggleLayerVisibility(layers, "1");
    layers = toggleLayerLock(layers, "1");

    const dim = layers.find((layer) => layer.id === "1");
    expect(dim?.visible).toBe(false);
    expect(dim?.locked).toBe(true);
  });

  it("updates color and lineweight with bounds", () => {
    let layers = createInitialLayers();
    layers = updateLayerColor(layers, "0", "#ff00ff");
    layers = updateLayerLineweight(layers, "0", 9);

    const layer = layers.find((item) => item.id === "0");
    expect(layer?.color).toBe("#ff00ff");
    expect(layer?.lineweight).toBe(2);
  });

  it("builds renderer-facing layer config", () => {
    const layers = toggleLayerVisibility(createInitialLayers(), "2");
    const config = buildLayerRenderConfig(layers);

    expect(config.visibleLayerIds).not.toContain("2");
    expect(config.lineweightByLayer["0"]).toBeGreaterThan(0);
    expect(config.colorByLayer["1"]).toBe("#4ea1ff");
  });
});
