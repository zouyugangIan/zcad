# ZCAD Unified UI Command Mapping (2026)

> Last updated: 2026-02-20  
> Scope: Web UI + egui Desktop UI  
> Goal: consistent semantic outcomes for core commands

## 1. Unified Core Command Contract

| Command | Web UI Trigger | egui Trigger | Core Semantic |
| --- | --- | --- | --- |
| Save | toolbar/ribbon save action | `File -> Save` | Request save flow (`FileSaveDialog` or equivalent) |
| Save As | export/save-as UI flow | `File -> Save As...` | Request explicit save destination |
| Undo | `Ctrl/Cmd+Z`, toolbar | `Edit -> Undo` | Revert last command |
| Redo | `Ctrl+Y` or `Cmd+Shift+Z`, toolbar | `Edit -> Redo` | Reapply last undone command |
| Select All | command input (`SELECTALL`) / shortcut | `Edit -> Select All` | Select all selectable entities |
| Delete | keyboard Delete / selection action | property panel delete | Delete current selection |
| Cancel | `Esc` | `Esc` | Cancel active command and clear transient state |
| Point Select | canvas click | viewport click (`MouseDown`) | Hit-test and update selection set |

## 2. Event Flow Contract

1. UI layer emits typed UI event (`UIEvent`) only.  
2. Adapter layer maps UI event to command or direct app action.  
3. Core command execution returns explicit success/failure result.  
4. UI consumes result and renders deterministic feedback message.

## 3. Non-Negotiable Rules

- Command failure must always produce user-visible feedback.
- No platform-specific silent fallback for core command semantics.
- Mouse point selection must flow through the same selection policy as command-based selection.
- Delete must consume the exact current selection snapshot used for rendering.
