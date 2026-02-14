export type CanonicalCommand =
  | "line"
  | "circle"
  | "arc"
  | "rectangle"
  | "polyline"
  | "pan"
  | "zoom"
  | "fit"
  | "undo"
  | "redo"
  | "regen"
  | "select"
  | "distance"
  | "move"
  | "copy"
  | "rotate"
  | "scale"
  | "mirror"
  | "delete"
  | "trim"
  | "offset"
  | "fillet"
  | "chamfer"
  | "snap"
  | "unknown";

const COMMAND_ALIASES: Record<string, CanonicalCommand> = {
  l: "line",
  line: "line",
  c: "circle",
  circle: "circle",
  a: "arc",
  arc: "arc",
  rec: "rectangle",
  rect: "rectangle",
  rectangle: "rectangle",
  pl: "polyline",
  polyline: "polyline",
  z: "zoom",
  zoom: "zoom",
  ze: "fit",
  fit: "fit",
  u: "undo",
  undo: "undo",
  r: "redo",
  redo: "redo",
  regen: "regen",
  sel: "select",
  select: "select",
  d: "distance",
  dist: "distance",
  distance: "distance",
  m: "move",
  move: "move",
  co: "copy",
  copy: "copy",
  ro: "rotate",
  rotate: "rotate",
  sc: "scale",
  scale: "scale",
  mi: "mirror",
  mirror: "mirror",
  del: "delete",
  erase: "delete",
  delete: "delete",
  tr: "trim",
  trim: "trim",
  o: "offset",
  offset: "offset",
  f: "fillet",
  fillet: "fillet",
  cha: "chamfer",
  chamfer: "chamfer",
  snap: "snap"
};

export function resolveAlias(rawInput: string): CanonicalCommand {
  const key = rawInput.trim().toLowerCase();
  if (!key) {
    return "unknown";
  }
  return COMMAND_ALIASES[key] ?? "unknown";
}

export function commandAliases(): Record<string, CanonicalCommand> {
  return { ...COMMAND_ALIASES };
}
