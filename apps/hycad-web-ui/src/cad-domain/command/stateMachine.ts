import { resolveAlias, type CanonicalCommand } from "./aliases";

export type CommandStage = "idle" | "collect" | "execute";

export interface CommandState {
  stage: CommandStage;
  active: CanonicalCommand | null;
  prompt: string;
  transcript: string[];
}

const COLLECT_REQUIRED = new Set<CanonicalCommand>([
  "line",
  "circle",
  "arc",
  "rectangle",
  "polyline",
  "move",
  "copy",
  "rotate",
  "scale",
  "mirror",
  "trim",
  "offset",
  "fillet",
  "chamfer"
]);

const PROMPTS: Record<CanonicalCommand, string> = {
  line: "LINE: Specify first point",
  circle: "CIRCLE: Specify center point",
  arc: "ARC: Specify center point",
  rectangle: "RECTANGLE: Specify first corner",
  polyline: "POLYLINE: Specify first point",
  pan: "PAN: drag viewport",
  zoom: "ZOOM: specify factor",
  fit: "FIT: zoom extents",
  undo: "UNDO",
  redo: "REDO",
  regen: "REGEN",
  select: "SELECT: choose entity",
  distance: "DIST: specify start and end",
  move: "MOVE: select base point",
  copy: "COPY: select base point",
  rotate: "ROTATE: select base point",
  scale: "SCALE: select base point",
  mirror: "MIRROR: select mirror line",
  delete: "DELETE: confirm selection",
  trim: "TRIM: select cutting edges",
  offset: "OFFSET: specify distance",
  fillet: "FILLET: specify radius",
  chamfer: "CHAMFER: specify distances",
  snap: "SNAP: toggle mode",
  unknown: "Command:"
};

export function createInitialCommandState(): CommandState {
  return {
    stage: "idle",
    active: null,
    prompt: "Command:",
    transcript: []
  };
}

export function advanceCommandState(
  previous: CommandState,
  input: string
): CommandState {
  const trimmed = input.trim();
  if (!trimmed) {
    return previous;
  }

  if (trimmed.toLowerCase() === "esc") {
    return {
      ...previous,
      stage: "idle",
      active: null,
      prompt: "Command:",
      transcript: [...previous.transcript, "ESC"]
    };
  }

  if (previous.stage === "collect" && previous.active) {
    return {
      ...previous,
      stage: "execute",
      prompt: PROMPTS[previous.active],
      transcript: [...previous.transcript, `${previous.active} ${trimmed}`]
    };
  }

  const command = resolveAlias(trimmed.split(/\s+/)[0] ?? "");

  if (command === "unknown") {
    return {
      ...previous,
      stage: "idle",
      active: null,
      prompt: "Unknown command",
      transcript: [...previous.transcript, trimmed]
    };
  }

  if (COLLECT_REQUIRED.has(command)) {
    return {
      ...previous,
      stage: "collect",
      active: command,
      prompt: PROMPTS[command],
      transcript: [...previous.transcript, command]
    };
  }

  return {
    ...previous,
    stage: "execute",
    active: command,
    prompt: PROMPTS[command],
    transcript: [...previous.transcript, command]
  };
}
