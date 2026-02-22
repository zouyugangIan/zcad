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
}

export function LayerPanel({ layers }: LayerPanelProps) {
  return (
    <section className="panel" aria-label="layer-panel">
      <h3>Layers</h3>
      <div className="layer-list">
        {layers.map((layer) => (
          <div key={layer.id} className="layer-row">
            <span
              className="layer-color-dot"
              style={{ background: layer.color }}
              aria-label={`颜色: ${layer.color}`}
            />
            <span className="layer-name">{layer.name}</span>
            <span className="layer-icons">
              {layer.visible ? (
                <Eye className="active" aria-label="可见" />
              ) : (
                <EyeOff className="hidden" aria-label="隐藏" />
              )}
              {layer.locked ? (
                <Lock className="active" aria-label="已锁定" />
              ) : (
                <Unlock className="hidden" aria-label="未锁定" />
              )}
            </span>
            <span className="layer-weight">{layer.lineweight}mm</span>
          </div>
        ))}
      </div>
    </section>
  );
}
