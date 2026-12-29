import { normalizeWasmValue } from "./wasm_value.js";

const byId = id => document.getElementById(id);
const number = n => Number(n.toPrecision(5)).toString();

// The sample is already laid out by the dimension engine. Fit its paths
// inside the dialog, keeping measurement and fit rules out of the UI.
function showSample(svg, sample) {
  const group = svg.querySelector("g");
  group.replaceChildren();
  for (const [paths, filled] of [[sample.lines, false], [sample.fills, true]]) {
    const path = document.createElementNS(svg.namespaceURI, "path");
    path.setAttribute("d", paths.filter(p => p.length >= 2).map(points =>
      "M" + points.map(p => p.x + "," + p.y).join("L") + (filled ? "Z" : "")
    ).join(" "));
    path.setAttribute("vector-effect", "non-scaling-stroke");
    path.setAttribute("fill", filled ? "currentColor" : "none");
    path.setAttribute("stroke", filled ? "none" : "currentColor");
    group.append(path);
  }
  const {x, y, width, height} = group.getBBox();
  const pad = Math.max(width / 35, height / 8, 1e-10);
  svg.setAttribute("viewBox", [x - pad, -y - height - pad, width + pad*2, height + pad*2].join(" "));
}

function styleDialog(app, commands, notify) {
  const dialog = byId("dimension-dialog");
  const form = dialog.querySelector("form");
  const field = name => form.elements.namedItem(name);
  const status = byId("dimension-status");
  const svg = form.querySelector("svg");
  const caption = form.querySelector("figcaption");
  const controls = [...form.querySelectorAll("#dimension-settings [name], .dimension-flags [name]")];
  const arrows = [...field("arrowBlock").options].map(o => [o.text, o.value]);
  let initial, current, revision, scheduled;
  const query = (name, params = {}) => {
    const result = normalizeWasmValue(app.execute_command(name, params));
    if (!result?.success) throw Error(result?.message || "Cannot read dimension style.");
    return result.result;
  };
  function changes() {
    const fields = {};
    for (const input of controls) {
      const value = input.type === "checkbox" ? input.checked
        : input.name === "arrowBlock" ? input.value : Number(input.value);
      if (value !== current.style[input.name]) fields[input.name] = value;
    }
    if ("arrowBlock" in fields) {
      fields.arrowBlock1 = fields.arrowBlock2 = "";
      fields.tickSize = 0;
    }
    return fields;
  }
  function refresh() {
    if (!dialog.open || !form.checkValidity()) return false;
    try {
      const sample = query("dimstyle.preview", {name: field("style").value, fields: changes()});
      showSample(svg, sample);
      caption.textContent = `Text ${number(sample.textHeight)}  ·  Arrows ${number(sample.arrowSize)}  ·  ${number(sample.screenHeight)} px at current zoom`;
      caption.classList.toggle("small-text", sample.screenHeight < 6);
      status.textContent = field("copy").value.trim() ? "Creates a new style." :
        Object.keys(changes()).length ? "Edits this shared style. Use a copy to keep it." : "";
      return true;
    } catch (error) {
      status.textContent = error.message;
      return false;
    }
  }
  function load() {
    const name = field("style").value;
    current = query("dimstyle.list", {name});
    const arrow = field("arrowBlock");
    arrow.replaceChildren(...arrows.map(([label, key]) => new Option(label, key)));
    const value = current.style.arrowBlock;
    if (!arrows.some(([, key]) => key === value)) arrow.add(new Option(value, value));
    for (const input of controls) {
      if (input.type === "checkbox") input.checked = current.style[input.name];
      else input.value = current.style[input.name];
    }
    refresh();
  }
  field("style").onchange = load;
  form.oninput = () => {
    cancelAnimationFrame(scheduled);
    scheduled = requestAnimationFrame(refresh);
  };
  dialog.querySelector("[data-close]").onclick = () => dialog.close();
  dialog.onclose = () => cancelAnimationFrame(scheduled);
  form.onsubmit = event => {
    event.preventDefault();
    if (app.drawing_revision() !== revision) {
      status.textContent = "Drawing changed. Reopen dimension styles.";
      return;
    }
    if (!refresh()) return;
    const base = field("style").value;
    const copy = field("copy").value.trim();
    if (copy && initial.styles.some(n => n.toLowerCase() === copy.toLowerCase())) {
      status.textContent = "A style with that name already exists.";
      return;
    }
    const fields = changes();
    if (copy || base !== initial.current || Object.keys(fields).length) {
      const outcome = commands.execute("dimstyle", {name: copy || base, from: base, current: true, ...fields});
      if (!outcome?.success) {
        status.textContent = outcome?.message || "Cannot apply style.";
        return;
      }
    }
    const layer = field("dimLayer").value;
    const inherit = field("inherit").value;
    if (layer !== initial.dimLayer && !commands.execute("setvar", {name: "DIMLAYER", value: layer})?.success) return;
    if (Number(inherit) !== Number(initial.inherit) &&
        !commands.execute("setvar", {name: "DIMCONTINUEMODE", value: Number(inherit)})?.success) return;
    dialog.close();
    notify(`Current dimension style · ${copy || base}`, "success");
  };
  return () => {
    try {
      form.reset();
      initial = query("dimstyle.list");
      revision = app.drawing_revision();
      field("style").replaceChildren(...initial.styles.map(n => new Option(n, n)));
      field("style").value = initial.current;
      if (!field("style").value) field("style").selectedIndex = 0;
      const names = app.get_layers().filter(l => !l.locked && !l.frozen).map(l => l.name);
      if (initial.dimLayer !== "." && !names.includes(initial.dimLayer)) names.push(initial.dimLayer);
      field("dimLayer").replaceChildren(new Option("Current drawing layer", "."), ...names.map(n => new Option(n,n)));
      field("dimLayer").value = initial.dimLayer;
      field("inherit").value = initial.inherit ? "1" : "0";
      dialog.showModal();
      load();
    } catch (error) {
      if (dialog.open) dialog.close();
      notify(error.message, "error");
    }
  };
}

export function createDimensionTools({ app, commands, dispatch, notify, schedule, refreshPointer }) {
  const input = byId("command-input");
  const smart = byId("smart-dimension");
  const menu = byId("dimension-menu");
  const more = byId("dimension-more");
  const style = styleDialog(app, commands, notify);
  const options = byId("dimension-options");
  const readout = byId("dimension-readout");
  const canvas = byId("cad-canvas");
  let active = false;
  let showing = false;
  function start(cmd) {
    dispatch(cmd);
    input.focus({preventScroll: true});
  }
  smart.onclick = () => start(smart.dataset.cmd);
  menu.addEventListener("beforetoggle", e => {
    if (e.newState !== "open") return;
    const r = more.getBoundingClientRect();
    menu.style.left = Math.max(6, Math.min(r.right - 248, innerWidth - 254)) + "px";
    menu.style.top = r.bottom + 4 + "px";
    menu.style.maxHeight = Math.max(80, innerHeight - r.bottom - 12) + "px";
    byId("dimension-style").disabled = !!app.is_command_in_progress();
  });
  menu.addEventListener("click", event => {
    const button = event.target.closest("button");
    if (!button) return;
    menu.hidePopover();
    if (button.dataset.cmd) start(button.dataset.cmd);
    else style();
  });
  function state(view) {
    active = !!view.dimensioning;
    const prompt = view.input;
    options.replaceChildren();
    options.hidden = !active || !prompt?.keywords?.length;
    options.parentElement.classList.toggle("dimensioning", !options.hidden);
    if (!active || !prompt) return;
    const title = byId("command-prompt");
    title.title = view.prompt;
    title.textContent = `${view.command.toUpperCase()} · ${prompt.message}${prompt.default ? " <" + prompt.default + ">" : ""}`;
    for (const key of prompt.keywords) {
      const button = document.createElement("button");
      const token = key.replace(/[^A-Z0-9]/g, "");
      const shortcut = document.createElement("kbd");
      shortcut.textContent = token;
      button.type = "button";
      button.append(shortcut, key[0].toUpperCase() + key.slice(1).replace(/[A-Z]/g, c => c.toLowerCase()));
      button.setAttribute("aria-pressed", String(prompt.default === key));
      button.onclick = () => {
        input.value = "";
        commands.text(key.includes(" ") ? token : key);
        input.focus({preventScroll: true});
        refreshPointer();
      };
      options.append(button);
    }
  }
  function show(result, p) {
    if (!result) { clear(); return false; }
    const [kind, value, layer] = readout.children;
    kind.textContent = result.kind;
    value.textContent = result.count === 1 ? result.value : result.count + " dimensions";
    layer.textContent = result.layer;
    readout.hidden = false;
    showing = true;
    readout.style.left = (p.x * 100 / canvas.width) + "%";
    readout.style.top = (p.y * 100 / canvas.height) + "%";
    readout.classList.toggle("flip-x", p.x > canvas.width * 0.62);
    readout.classList.toggle("flip-y", p.y > canvas.height * 0.8);
    schedule();
    return true;
  }
  function clear() {
    if (!showing) return;
    showing = false;
    readout.hidden = true;
    app.clear_dimension_preview();
    schedule();
  }
  function preview(cursor, point) {
    if (!active) return false;
    return show(app.dimension_preview(cursor.x, cursor.y), point);
  }
  function grip(grip, target, point) {
    show(app.dimension_grip_preview(grip.handle, grip.index, target.x, target.y), point);
  }
  return { state, style, preview, grip, clear };
}
