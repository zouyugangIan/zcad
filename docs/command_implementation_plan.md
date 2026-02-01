# CAD Command Implementation Plan

## Phase 1 (Foundation - in progress)
- Wire Modify buttons to command engine: Move/Copy/Rotate/Scale/Mirror/Erase.
- Use CommandManager for execution so undo/redo stays consistent.
- Selection flow: pre-selection or single-click selection, then base point and target/angle.
- Numeric input support: rotate in degrees, scale by factor; `@dx,dy` for relative input.
- Preserve selection highlights after transform; copy/mirror-copy can select new entities.
Status: completed.

## Phase 2 (Advanced Editing)
- Trim/Extend/Offset/Fillet/Chamfer with robust geometric intersection logic.
- Multi-entity selection during command (window/crossing) and selection filters.
- Real-time preview for all modify commands (rubber-band + ghosted geometry).
- Constraint aids: ortho, polar tracking, angle locks, snap priority rules.
Status: Trim/Offset/Fillet/Chamfer command flows implemented with line-based geometry; undo/redo wired through CommandManager.

## JS Performance Guardrails
- Throttle mousemove processing to rAF; heavy `screen_to_world`/snap work runs once per frame.
- Coalesce wheel zoom per frame; avoid per-event WASM calls.
- Render loop remains dirty-flag driven to avoid idle GPU/CPU use.

## Beyond CAD Touches
- Fast command restart and repeat (last command memory).
- Intelligent prompts: context-aware hints (valid input, next step suggestions).
- Live precision modes for large drawings (draft during drag, refine on settle).
