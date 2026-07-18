import { Eye, EyeOff, Lock, Unlock } from "lucide-react";

export interface LayerItem {
  id: string;
  name: string;
  visible: boolean;
  locked: boolean;
  color: string;
  lineweight: number;
}

interface LayerPanelProps {
  layers: LayerItem[];
  disabled?: boolean;
  onToggleVisibility?: (layerName: string) => void;
  onToggleLock?: (layerName: string) => void;
}

export function LayerPanel({
  layers,
  disabled = false,
  onToggleVisibility,
  onToggleLock,
}: LayerPanelProps) {
  return (
    <section className="panel" aria-label="layer-panel">
      <div className="panel-heading">
        <h3>图层</h3>
        <span className="panel-count">{layers.length}</span>
      </div>
      <div className="layer-list">
        {layers.length === 0 ? (
          <p className="panel-empty">打开图纸后显示图层</p>
        ) : null}
        {layers.map((layer) => (
          <div key={layer.id} className="layer-row">
            <svg
              className="layer-color-dot"
              viewBox="0 0 10 10"
              role="img"
              aria-label={`颜色: ${layer.color}`}
            >
              <circle cx="5" cy="5" r="4" fill={layer.color} />
            </svg>
            <span className="layer-name">{layer.name}</span>
            <span className="layer-icons">
              <button
                type="button"
                className="icon-button"
                aria-label={`${layer.name}：${layer.visible ? "隐藏" : "显示"}`}
                aria-pressed={layer.visible}
                disabled={disabled}
                onClick={() => onToggleVisibility?.(layer.name)}
              >
                {layer.visible ? (
                  <Eye className="active" aria-hidden="true" />
                ) : (
                  <EyeOff className="hidden" aria-hidden="true" />
                )}
              </button>
              <button
                type="button"
                className="icon-button"
                aria-label={`${layer.name}：${layer.locked ? "解锁" : "锁定"}`}
                aria-pressed={layer.locked}
                disabled={disabled}
                onClick={() => onToggleLock?.(layer.name)}
              >
                {layer.locked ? (
                  <Lock className="active" aria-hidden="true" />
                ) : (
                  <Unlock className="hidden" aria-hidden="true" />
                )}
              </button>
            </span>
            <span className="layer-weight">{layer.lineweight.toFixed(2)} mm</span>
          </div>
        ))}
      </div>
    </section>
  );
}
