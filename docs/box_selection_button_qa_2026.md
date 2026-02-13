# Box Selection & Button QA Checklist (2026)

## Scope

- Frontend selection interaction (`window` / `crossing` box select + point select)
- Selection preview worker consistency (no stale preview overwrite)
- Command buttons (`shortcut-btn`, `ribbon-btn`) active-state and command dispatch behavior
- Undo/Redo toolbar state synchronization

## Environment

- App: `hycad-app-cloud/index.html`
- Browser: latest Chrome/Edge with WebGPU enabled
- Input devices: mouse (required), keyboard
- Test file: any DXF with 20+ entities on multiple layers (recommended: include dense and sparse regions)

## Preflight

1. Open app and load DXF.
2. Confirm bottom status updates and render loop is active.
3. Ensure at least one entity is visible and selectable.

## Test Matrix

### T1 Window/Crossing semantics

1. Left-drag **left→right** over several entities.
2. Verify blue solid rectangle and only fully enclosed entities selected.
3. Left-drag **right→left** across same area.
4. Verify green dashed rectangle and intersecting entities selected.

**Expected**
- Selection count differs correctly between two directions.
- No disappearing entities, no stale highlight after mouse release.

### T2 Modifier behavior

1. Do one replace selection.
2. Hold `Shift` and drag a second box.
3. Hold `Ctrl` and drag over part of current selection.

**Expected**
- `Shift` adds to selection.
- `Ctrl` toggles selected state.
- Status text includes mode + modifier and remains consistent.

### T3 Release outside overlay (critical)

1. Start box drag inside canvas.
2. Move cursor outside overlay/window and release left mouse.

**Expected**
- Box selection exits cleanly (no stuck rectangle state).
- Preselect highlights are cleared.
- Next click/drag behaves normally.

### T4 Window blur during drag (critical)

1. Start box drag.
2. Alt+Tab (or switch browser tab/window) before releasing.
3. Return and continue interacting.

**Expected**
- No sticky prehighlight/box state after returning.
- New drag starts from clean state.

### T5 Worker preview race resistance

1. Perform rapid zig-zag box drags repeatedly.
2. End with a clean mouse release and no active drag.

**Expected**
- Final prehighlight matches latest drag only.
- No delayed stale preview appears after drag ends.

### T6 Button command parity

1. Start `LINE` via shortcut button.
2. Click `LINE` ribbon button again while command active.
3. Trigger `ESC` via button and via keyboard.

**Expected**
- Re-clicking same command does not create duplicate command session.
- Both ESC paths cancel command and clear selection state.

### T7 Active button state/ARIA

1. Start different commands from both shortcut/ribbon groups.
2. Inspect active classes and `aria-pressed` in DevTools.

**Expected**
- Only matching command buttons have `.active` and `aria-pressed="true"`.
- Non-active buttons have `aria-pressed="false"`.

### T8 Undo/Redo state sync

1. Before drawing, verify Undo/Redo disabled.
2. Create a new entity; verify Undo enabled.
3. Undo once; verify Redo enabled.
4. Redo once; verify state updates again.

**Expected**
- `undo-btn`/`redo-btn` disabled states follow actual command stack.
- State remains correct after file load and command completion/cancel.

## Quick Regression Console Snippets

```js
// active command buttons
({
  shortcuts: [...document.querySelectorAll('.shortcut-btn.active')].map(b => b.dataset.cmd),
  ribbon: [...document.querySelectorAll('.ribbon-btn.active')].map(b => b.dataset.cmd),
})
```

```js
// undo/redo accessibility/state
({
  undo: {
    disabled: document.getElementById('undo-btn')?.disabled,
    aria: document.getElementById('undo-btn')?.getAttribute('aria-disabled')
  },
  redo: {
    disabled: document.getElementById('redo-btn')?.disabled,
    aria: document.getElementById('redo-btn')?.getAttribute('aria-disabled')
  }
})
```

## Fail Fast Criteria

- Any sticky box rectangle/prehighlight after release or blur
- Any stale preview applied after drag end
- Undo/Redo button state diverges from actual action availability
- Same command button click causes duplicate command session

## Release Gate Recommendation (2026)

- Must pass T1~T8 on at least one medium and one large DXF.
- Critical fail if T3/T4/T5 fails.

