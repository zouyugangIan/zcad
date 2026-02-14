export type EditCommand =
  | "move"
  | "copy"
  | "rotate"
  | "scale"
  | "mirror"
  | "delete"
  | "trim"
  | "offset"
  | "fillet"
  | "chamfer";

export interface EditCommandPayload {
  command: EditCommand;
  entityIds: number[];
  args: Record<string, number | string | boolean>;
}

export interface WasmEditBridge {
  move_selection(dx: number, dy: number): Promise<void>;
  copy_selection(dx: number, dy: number): Promise<void>;
  rotate_selection(angleDeg: number): Promise<void>;
  scale_selection(factor: number): Promise<void>;
  mirror_selection(axis: "x" | "y"): Promise<void>;
  delete_selection(): Promise<void>;
  trim_selection(): Promise<void>;
  offset_selection(distance: number): Promise<void>;
  fillet_entities(radius: number): Promise<void>;
  chamfer_entities(distance1: number, distance2: number): Promise<void>;
}

export async function executeEditCommand(
  bridge: WasmEditBridge,
  payload: EditCommandPayload
): Promise<string> {
  switch (payload.command) {
    case "move": {
      const dx = Number(payload.args.dx ?? 0);
      const dy = Number(payload.args.dy ?? 0);
      await bridge.move_selection(dx, dy);
      return `move(${dx},${dy})`;
    }
    case "copy": {
      const dx = Number(payload.args.dx ?? 0);
      const dy = Number(payload.args.dy ?? 0);
      await bridge.copy_selection(dx, dy);
      return `copy(${dx},${dy})`;
    }
    case "rotate": {
      const angle = Number(payload.args.angleDeg ?? 0);
      await bridge.rotate_selection(angle);
      return `rotate(${angle})`;
    }
    case "scale": {
      const factor = Number(payload.args.factor ?? 1);
      await bridge.scale_selection(factor);
      return `scale(${factor})`;
    }
    case "mirror": {
      const axis = payload.args.axis === "y" ? "y" : "x";
      await bridge.mirror_selection(axis);
      return `mirror(${axis})`;
    }
    case "delete":
      await bridge.delete_selection();
      return "delete";
    case "trim":
      await bridge.trim_selection();
      return "trim";
    case "offset": {
      const distance = Number(payload.args.distance ?? 0);
      await bridge.offset_selection(distance);
      return `offset(${distance})`;
    }
    case "fillet": {
      const radius = Number(payload.args.radius ?? 0);
      await bridge.fillet_entities(radius);
      return `fillet(${radius})`;
    }
    case "chamfer": {
      const d1 = Number(payload.args.distance1 ?? 0);
      const d2 = Number(payload.args.distance2 ?? 0);
      await bridge.chamfer_entities(d1, d2);
      return `chamfer(${d1},${d2})`;
    }
    default:
      return "noop";
  }
}
