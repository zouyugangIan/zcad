function parseBoolean(value, fallback) {
  if (value == null || value === "") {
    return fallback;
  }
  const normalized = String(value).trim().toLowerCase();
  if (normalized === "1" || normalized === "true" || normalized === "on" || normalized === "yes") {
    return true;
  }
  if (normalized === "0" || normalized === "false" || normalized === "off" || normalized === "no") {
    return false;
  }
  return fallback;
}

export function createFeatureFlagRegistry(options = {}) {
  const storageKey = options.storageKey || "hycad.feature_flags";
  const definitions = options.definitions || {};
  const onChanged = typeof options.onChanged === "function" ? options.onChanged : null;

  let persisted = {};
  try {
    persisted = JSON.parse(localStorage.getItem(storageKey) || "{}");
  } catch (_error) {
    persisted = {};
  }

  const params = new URLSearchParams(window.location.search);
  const state = {};

  for (const [name, def] of Object.entries(definitions)) {
    const fallback = parseBoolean(persisted[name], !!def.defaultValue);
    const queryKey = def.queryKey || `ff_${name}`;
    state[name] = parseBoolean(params.get(queryKey), fallback);
  }

  function persist() {
    try {
      localStorage.setItem(storageKey, JSON.stringify(state));
    } catch (_error) {
      // Ignore private mode / quota errors.
    }
  }

  function apply(name, enabled, reason = "manual") {
    if (!(name in definitions)) {
      return { ...state };
    }
    state[name] = !!enabled;

    if (onChanged) {
      onChanged({
        name,
        enabled: state[name],
        reason,
        definition: definitions[name],
        state,
      });
    }

    persist();
    return { ...state };
  }

  function rollback(keys = []) {
    const names = keys.length ? keys : Object.keys(definitions);
    for (const name of names) {
      const def = definitions[name];
      if (!def || !def.rollbackValueDefined) {
        continue;
      }
      apply(name, !!def.rollbackValue, "rollback");
    }
    return { ...state };
  }

  return {
    definitions,
    get(name) {
      return !!state[name];
    },
    getAll() {
      return { ...state };
    },
    apply,
    rollback,
  };
}
