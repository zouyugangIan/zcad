import { normalizeWasmValue } from "./wasm_value.js";

// Presentation adapter only. The Rust runtime owns command names, arguments,
// prompts, selection stages, geometry and history.
export function createCommandUI({ getApp, onState, onMessage, onCommit, onChange, onRegenerate }) {
  const aliases = new Map();

  function refresh() {
    const app = getApp();
    if (app) onState(normalizeWasmValue(app.get_command_state()));
  }

  function consume(raw) {
    const outcome = normalizeWasmValue(raw);
    refresh();
    if (outcome?.success === false) {
      onMessage(outcome.message || outcome.error || "Command failed", "error");
    } else {
      for (const message of outcome?.logs || []) onMessage(message, "info");
      if (outcome?.kind === "committed") onCommit();
      if (outcome?.regenerated) onRegenerate?.();
    }
    onChange();
    return outcome;
  }

  function call(action) {
    try { return consume(action(getApp())); }
    catch (error) {
      refresh();
      onMessage(String(error), "error");
      onChange();
      return null;
    }
  }

  return {
    initialize() {
      aliases.clear();
      for (const command of normalizeWasmValue(getApp().get_command_catalog())) {
        aliases.set(command.id, command.id);
        for (const alias of command.aliases) aliases.set(alias.toLowerCase(), command.id);
      }
      refresh();
    },
    resolve(name) { return aliases.get(String(name).toLowerCase()); },
    start(name) {
      const app = getApp();
      const state = normalizeWasmValue(app.get_command_state());
      if (state.active && state.command === aliases.get(String(name).toLowerCase())) return;
      return call((app) => app.start_command(name));
    },
    text(text) { return call((app) => app.parse_command(text)); },
    query(name, params = {}) {
      const outcome = normalizeWasmValue(getApp().execute_command(name, params));
      if (!outcome?.success) throw Error(outcome?.message || "Query failed");
      return outcome.result;
    },
    execute(name, params = {}) { return call((app) => app.execute_command(name, params)); },
    choose(id, modifier) { return call((app) => app.choose_pick(id, modifier)); },
    point(point, shift = false) { return call((app) => app.command_point(point.x, point.y, shift)); },
    window(a, b, crossing) { return call((app) => app.command_window(a.x, a.y, b.x, b.y, crossing)); },
    cancel() {
      return call((app) => {
        app.cancel_command();
        return { success: true, kind: "cancelled", logs: ["*Cancel*"] };
      });
    },
    refresh,
  };
}
