import { describe, expect, it, vi } from "vitest";

import { executeEditCommand, type WasmEditBridge } from "./editBridge";

function createBridgeMock(): WasmEditBridge {
  return {
    move_selection: vi.fn(async () => undefined),
    copy_selection: vi.fn(async () => undefined),
    rotate_selection: vi.fn(async () => undefined),
    scale_selection: vi.fn(async () => undefined),
    mirror_selection: vi.fn(async () => undefined),
    delete_selection: vi.fn(async () => undefined),
    trim_selection: vi.fn(async () => undefined),
    offset_selection: vi.fn(async () => undefined),
    fillet_entities: vi.fn(async () => undefined),
    chamfer_entities: vi.fn(async () => undefined)
  };
}

describe("edit bridge", () => {
  it("routes move/copy/rotate/scale/mirror/delete to wasm bridge", async () => {
    const bridge = createBridgeMock();

    await executeEditCommand(bridge, {
      command: "move",
      entityIds: [1],
      args: { dx: 4, dy: -2 }
    });
    await executeEditCommand(bridge, {
      command: "copy",
      entityIds: [1],
      args: { dx: 8, dy: 6 }
    });
    await executeEditCommand(bridge, {
      command: "rotate",
      entityIds: [1],
      args: { angleDeg: 45 }
    });
    await executeEditCommand(bridge, {
      command: "scale",
      entityIds: [1],
      args: { factor: 1.5 }
    });
    await executeEditCommand(bridge, {
      command: "mirror",
      entityIds: [1],
      args: { axis: "y" }
    });
    await executeEditCommand(bridge, {
      command: "delete",
      entityIds: [1],
      args: {}
    });

    expect(bridge.move_selection).toHaveBeenCalledWith(4, -2);
    expect(bridge.copy_selection).toHaveBeenCalledWith(8, 6);
    expect(bridge.rotate_selection).toHaveBeenCalledWith(45);
    expect(bridge.scale_selection).toHaveBeenCalledWith(1.5);
    expect(bridge.mirror_selection).toHaveBeenCalledWith("y");
    expect(bridge.delete_selection).toHaveBeenCalled();
  });

  it("routes trim/offset/fillet/chamfer", async () => {
    const bridge = createBridgeMock();

    await executeEditCommand(bridge, {
      command: "trim",
      entityIds: [1],
      args: {}
    });
    await executeEditCommand(bridge, {
      command: "offset",
      entityIds: [1],
      args: { distance: 5 }
    });
    await executeEditCommand(bridge, {
      command: "fillet",
      entityIds: [1],
      args: { radius: 2 }
    });
    await executeEditCommand(bridge, {
      command: "chamfer",
      entityIds: [1],
      args: { distance1: 3, distance2: 4 }
    });

    expect(bridge.trim_selection).toHaveBeenCalled();
    expect(bridge.offset_selection).toHaveBeenCalledWith(5);
    expect(bridge.fillet_entities).toHaveBeenCalledWith(2);
    expect(bridge.chamfer_entities).toHaveBeenCalledWith(3, 4);
  });
});
