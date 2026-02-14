import { Fragment } from "react";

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
      <div className="kv">
        {layers.map((layer) => (
          <Fragment key={layer.id}>
            <span>{layer.name}</span>
            <span>
              {layer.visible ? "👁" : "🚫"} {layer.locked ? "🔒" : "🔓"} {layer.color} / {layer.lineweight}mm
            </span>
          </Fragment>
        ))}
      </div>
    </section>
  );
}
