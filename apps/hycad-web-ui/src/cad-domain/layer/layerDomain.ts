export interface LayerState {
  id: string;
  name: string;
  visible: boolean;
  locked: boolean;
  color: string;
  lineweight: number;
}

export function createInitialLayers(): LayerState[] {
  return [
    {
      id: "0",
      name: "0",
      visible: true,
      locked: false,
      color: "#ffffff",
      lineweight: 0.25
    },
    {
      id: "1",
      name: "DIM",
      visible: true,
      locked: false,
      color: "#4ea1ff",
      lineweight: 0.18
    },
    {
      id: "2",
      name: "HIDDEN",
      visible: true,
      locked: true,
      color: "#ffaa33",
      lineweight: 0.13
    }
  ];
}

function updateLayer(
  layers: LayerState[],
  layerId: string,
  updater: (layer: LayerState) => LayerState
): LayerState[] {
  return layers.map((layer) => (layer.id === layerId ? updater(layer) : layer));
}

export function toggleLayerVisibility(
  layers: LayerState[],
  layerId: string
): LayerState[] {
  return updateLayer(layers, layerId, (layer) => ({
    ...layer,
    visible: !layer.visible
  }));
}

export function toggleLayerLock(layers: LayerState[], layerId: string): LayerState[] {
  return updateLayer(layers, layerId, (layer) => ({
    ...layer,
    locked: !layer.locked
  }));
}

export function updateLayerColor(
  layers: LayerState[],
  layerId: string,
  color: string
): LayerState[] {
  const normalized = color.trim();
  if (!normalized) {
    return layers;
  }

  return updateLayer(layers, layerId, (layer) => ({
    ...layer,
    color: normalized
  }));
}

export function updateLayerLineweight(
  layers: LayerState[],
  layerId: string,
  lineweight: number
): LayerState[] {
  const clamped = Math.max(0.0, Math.min(2.0, lineweight));

  return updateLayer(layers, layerId, (layer) => ({
    ...layer,
    lineweight: clamped
  }));
}

export interface LayerRenderConfig {
  visibleLayerIds: string[];
  lineweightByLayer: Record<string, number>;
  colorByLayer: Record<string, string>;
}

export function buildLayerRenderConfig(layers: LayerState[]): LayerRenderConfig {
  const visibleLayerIds = layers.filter((layer) => layer.visible).map((layer) => layer.id);
  const lineweightByLayer = Object.fromEntries(
    layers.map((layer) => [layer.id, layer.lineweight])
  );
  const colorByLayer = Object.fromEntries(layers.map((layer) => [layer.id, layer.color]));

  return {
    visibleLayerIds,
    lineweightByLayer,
    colorByLayer
  };
}
