import { clientToCanvasPoint } from "./input.js";
import { normalizeWasmValue } from "./wasm_value.js";

const byId = id => document.getElementById(id);
const options = (select, items, value) => {
  select.replaceChildren(...items.map(([key, label]) => new Option(label, key)));
  if (value != null && items.some(([key]) => key === value)) select.value = value;
};

export function createWorkspaceTools({app, commands, busy, updateLayers, notify, toWorld, toScreen, dimensions}) {
  const canvas = byId("cad-canvas");
  const overlay = byId("event-overlay");
  const query = commands.query;
  const run = (name, params) => commands.execute(name, params);
  const viewport = byId("viewport-picker");
  const lock = byId("viewport-lock");
  const scale = byId("viewport-scale");
  let current, views = [], lastSpace;
  function activate(handle) {
    if (busy()) return;
    if (handle === "+") run("mview", {option:"fit"});
    else if (handle) run("mspace", {handle});
    else run("pspace");
    updateLayers();
  }
  viewport.onchange = () => activate(viewport.value);
  lock.onclick = () => current && run("viewport.set", {handle:current.handle, locked:!current.locked});
  scale.onchange = () => current && run("viewport.set", {handle:current.handle, scale:scale.value});
  function refresh(space, disabled) {
    const {active, views: entries} = space.viewports;
    const context = [space.current,active].join("/");
    if (lastSpace !== undefined && lastSpace !== context) {
      cancelGrip();
      queueMicrotask(updateLayers);
    }
    lastSpace = context;
    views = entries;
    current = views.find(v => v.handle === active);
    const paper = space.current !== "Model";
    viewport.hidden = !paper;
    viewport.disabled = disabled;
    scale.hidden = lock.hidden = !current;
    for (const id of ["properties-button", "quick-select-button"]) byId(id).disabled = disabled;
    if (!paper) return;
    const entriesKey = JSON.stringify(views.map(v => v.handle));
    if (viewport.dataset.key !== entriesKey) {
      options(viewport, [["","Paper space"],...views.map((v,i) => [v.handle,`Model · VP ${v.id || i+1}`]), ["+", "+ Fit viewport"]]);
      viewport.dataset.key = entriesKey;
    }
    viewport.value = active || "";
    viewport.classList.toggle("in-model", !!current);
    if (!current) return;
    lock.textContent = current.locked ? "Unlock" : "Lock";
    lock.disabled = disabled;
    lock.setAttribute("aria-pressed", String(current.locked));
    scale.disabled = disabled || current.locked;
    const ratio = Number((1/current.scale).toPrecision(6));
    const scales = Array.from(new Set([ratio, 1, 2, 5, 10, 20, 25, 50, 100, 200, 500]));
    options(scale, scales.map(n => [String(1/n), "1:" + n]), String(1/ratio));
  }

  function doubleClick(event) {
    if (!busy() && app.selection_grips().some(g => g.kind === "Dimension")) {
      properties();
      return true;
    }
    if (!views.length || busy()) return false;
    const p = clientToCanvasPoint(canvas, event.clientX, event.clientY);
    const handle = app.viewport_at_pixel(p.x,p.y);
    if (!handle && !current) return false;
    activate(handle);
    return true;
  }

  const props = byId("properties-dialog");
  const fields = byId("property-fields");
  const propStatus = byId("property-status");
  function properties() {
    if (busy()) return;
    cancelGrip();
    const data = query("properties");
    const objects = data.objects ?? [];
    const revision = app.drawing_revision();
    fields.replaceChildren();
    propStatus.textContent = objects.length ? "" : "Select objects first or use Quick Select.";
    byId("apply-properties").disabled = !objects.length;
    byId("property-title").textContent = objects.length
      ? `Properties · ${objects.length} ${objects.every(o=>o.type === objects[0].type) ? objects[0].type : "objects"}`
      : "Properties";
    const read = (object, key) => object[key] ?? object.geometry?.[key];
    const common = key => {
      const first = read(objects[0],key);
      return objects.every(o => read(o,key) === first) ? first : undefined;
    };
    const add = (key,label,type="text", choices) => {
      const row = document.createElement("label");
      row.textContent = label;
      const input = document.createElement(choices ? "select" : "input");
      input.name = key;
      const value = common(key);
      if (choices) {
        options(input, [["", "Varies"], ...choices.map(v => Array.isArray(v) ? v : [v,v])], value == null ? null : String(value));
      } else {
        input.type = type;
        input.placeholder = "Varies";
        input.value = value ?? "";
        if (type === "number") {
          input.step = "any";
          if (!["angle", "textRotation"].includes(key)) input.min = "0.000000000001";
          if (key === "arrowSize" || key === "precision") input.min = "0";
          if (key === "precision") { input.max = "8"; input.step = "1"; }
        }
      }
      input.dataset.original = input.value;
      row.append(input);
      fields.append(row);
      return input;
    };
    if (objects.length) {
      add("layer", "Layer", "text", app.get_layers().map(l => l.name));
      add("color", "Color · name, ACI or R,G,B");
      add("linetype","Linetype");
      add("ltscale","Linetype scale","number");
      add("lineweight","Lineweight · mm");
      add("transparency","Transparency · 0–90 or ByLayer");
      const kind = common("type")?.toLowerCase();
      if (kind === "line") {
        add("length","Length","number");
        add("angle","Angle · degrees","number");
      }
      if (kind === "circle" || kind === "arc") add("radius","Radius","number");
      if (kind === "dimension") {
        add("dimStyle", "Dimension style", "text", query("dimstyle.list").styles);
        add("textOverride", "Text override · <> keeps the value");
        add("dimScale", "Overall scale", "number");
        add("precision", "Decimal places", "number");
        add("textHeight", "Text height", "number");
        add("arrowSize", "Arrow size", "number");
        add("textRotation", "Text angle · degrees", "number");
        add("textMove", "Moving text", "text", [
          ["0","Move line with text"], ["1","Add a leader"], ["2","Move freely"]
        ]);
        if (objects.length === 1) {
          const m = objects[0];
          propStatus.textContent = `Measurement ${Number(m.geometry.measurement.toPrecision(10))} · ${m.associations} associated points`;
        }
        const home = document.createElement("button");
        home.className = "btn";
        home.type = "button";
        home.textContent = "Restore automatic text position";
        home.onclick = () => {
          if (app.drawing_revision() !== revision) { propStatus.textContent = "Drawing changed. Reopen Properties."; return; }
          const outcome = run("dimtedit", {mode:"home"});
          if (outcome?.success) props.close();
          else propStatus.textContent = outcome?.message || "Cannot reset text.";
        };
        fields.append(home);
      }
      if (kind === "text" || kind === "mtext") {
        add("height","Text height","number");
        if (objects.length === 1) {
          add("text", "Text");
          const input = fields.querySelector('[name="text"]');
          input.dataset.original = input.value = objects[0].geometry?.value ?? input.value;
        }
      }
    }
    props.querySelector("form").onsubmit = event => {
      event.preventDefault();
      if (app.drawing_revision() !== revision) {
        propStatus.textContent = "Drawing changed. Reopen Properties.";
        return;
      }
      const patch = {};
      for (const input of fields.querySelectorAll("[name]")) {
        if (!input.name || input.value === input.dataset.original || (!input.value && !["text","textOverride"].includes(input.name))) continue;
        patch[input.name] = input.type === "number" ? input.valueAsNumber : input.name === "textMove" ? Number(input.value) : input.value;
      }
      if (Object.keys(patch).length) {
        const outcome = run("properties.set", patch);
        if (!outcome?.success) {
          propStatus.textContent = outcome?.message || "Check the values and try again.";
          return;
        }
        notify(outcome.result?.message || `Updated ${outcome.result.changed} objects`, "success");
      }
      props.close();
    };
    props.showModal();
  }
  const quick = byId("quick-select-dialog");
  const form = quick.querySelector("form");
  const f = form.elements;
  const result = byId("quick-match-count");
  const args = () => {
    const values = Object.fromEntries(new FormData(form));
    values.type = values.kind;
    delete values.kind;
    if (!values.property) {
      delete values.property;
      delete values.operator;
      delete values.value;
    }
    return values;
  };
  let timer;
  function preview() {
    clearTimeout(timer);
    const filtered = !!f.property.value;
    f.operator.disabled = f.value.disabled = !filtered;
    f.value.required = filtered;
    if (filtered && !f.value.value) {
      result.textContent = "Enter a comparison value.";
      return;
    }
    try {
      const count = query("qselect", {...args(), preview:true});
      result.textContent = `${count.matched} of ${count.scanned} match · ${count.selected} will be selected`;
    } catch (e) { result.textContent = e.message; }
  }
  function filters(keepType) {
    const info = query("qselect.info",{applyTo:f.applyTo.value, type:keepType ? f.kind.value : ""});
    if (!keepType) options(f.kind, [["", "All types"],...info.types.map(t => [t.type, `${t.type} (${t.count})`])]);
    options(f.property, [["","All properties"], ...info.properties.filter(p=>p !== "type").map(p => [p,p])],f.property.value);
    preview();
  }
  function quickSelect() {
    if (busy()) return;
    cancelGrip();
    props.close();
    form.reset();
    f.applyTo.options[1].disabled = !normalizeWasmValue(app.get_selection()).count;
    quick.showModal();
    try { filters(false); } catch (error) { result.textContent = error.message; }
  }
  form.onchange = event => {
    try {
      if (event.target === f.applyTo || event.target === f.kind) filters(event.target === f.kind);
      else preview();
    } catch (error) { result.textContent = error.message; }
  };
  f.value.oninput = () => { clearTimeout(timer); timer = setTimeout(preview,180); };
  quick.onclose = () => clearTimeout(timer);
  form.onsubmit = event => {
    event.preventDefault();
    const outcome = run("qselect",args());
    if (outcome?.success) {
      quick.close();
      notify(outcome.result.message, "info");
    } else result.textContent = outcome?.message || "Selection failed.";
  };
  byId("properties-button").onclick = properties;
  byId("quick-select-button").onclick = byId("property-filter").onclick = quickSelect;
  byId("property-similar").onclick = () => {
    const outcome = run("selectsimilar", {});
    if (outcome?.success) { props.close(); notify(outcome.result.message,"info"); }
    else propStatus.textContent = outcome?.message || "Select a reference object.";
  };

  // Controls use backing pixels from the same camera as the drawing. A drag
  // and a click followed by a destination click have the same commit path.
  const layer = byId("grip-layer");
  const ghost = byId("grip-ghost");
  let grips = [], hot, down, signature, dwell, gripFrame, latest;
  function cancelGrip() {
    clearTimeout(dwell);
    if (hot) app.reset_tracking();
    if (hot?.kind === "Dimension") dimensions.clear();
    cancelAnimationFrame(gripFrame);
    gripFrame = latest = null;
    hot = down = null;
    ghost.hidden = true;
    layer.classList.remove("armed");
  }
  function paintGrips() {
    const next = busy() ? [] : app.selection_grips();
    const key = JSON.stringify([canvas.width,canvas.height,next]);
    if (signature === key) return;
    signature = key;
    cancelGrip();
    grips = next;
    layer.replaceChildren(...grips.map(g => {
      const marker = document.createElement("i");
      marker.dataset.role = g.role;
      marker.style.left = 100*g.x/canvas.width + "%";
      marker.style.top = 100*g.y/canvas.height + "%";
      return marker;
    }));
  }
  const point = e => clientToCanvasPoint(canvas,e.clientX,e.clientY);
  function gripTarget(p, shift) {
    const raw = toWorld(p.x,p.y);
    return app.drafting_cursor(raw.x,raw.y,shift,...hot.world);
  }
  function place(e) {
    const p = point(e), grip = hot;
    if (!grip || grip.revision !== app.drawing_revision() || busy() ||
        p.x < 0 || p.x > canvas.width || p.y < 0 || p.y > canvas.height) return cancelGrip();
    const target = gripTarget(p, e.shiftKey);
    cancelGrip();
    const outcome = run("grip.stretch", {handle:grip.handle, index:grip.index, to:[target.x,target.y]});
    if (!outcome?.success) notify(outcome?.message || "Cannot move this grip.", "error");
  }
  overlay.addEventListener("mousedown", e => {
    if (e.button !== 0 || (e.shiftKey && !hot) || e.ctrlKey || e.metaKey || busy()) { cancelGrip(); return; }
    const p = point(e), r = canvas.getBoundingClientRect();
    if (!hot) {
      const distance = g => Math.hypot((g.x-p.x)*r.width/canvas.width, (g.y-p.y)*r.height/canvas.height);
      const hit = grips.filter(g => distance(g) <= 7).sort((a,b) => distance(a) - distance(b))[0];
      if (!hit) return;
      hot = {...hit, revision:app.drawing_revision()};
      down = [e.clientX,e.clientY];
      layer.classList.add("armed");
    } else down = null;
    e.preventDefault();
    e.stopImmediatePropagation();
  }, true);
  function previewGrip(e) {
    if (!hot) return;
    clearTimeout(dwell);
    if (busy()) return cancelGrip();
    const cursor = gripTarget(point(e),e.shiftKey);
    const p = toScreen(cursor.x,cursor.y);
    ghost.hidden = false;
    ghost.style.left = 100*p.x/canvas.width + "%";
    ghost.style.top = 100*p.y/canvas.height + "%";
    ghost.classList.toggle("snapped",cursor.found);
    if (cursor.waitMs) dwell = setTimeout(() => previewGrip(e), cursor.waitMs);
    if (hot.kind !== "Dimension") return;
    latest = {target: cursor, screen: p};
    if (!gripFrame) gripFrame = requestAnimationFrame(() => {
      gripFrame = null;
      if (!hot || busy() || hot.revision !== app.drawing_revision()) { cancelGrip(); return; }
      const {target, screen} = latest;
      if (screen.x < 0 || screen.y < 0 || screen.x > canvas.width || screen.y > canvas.height) {
        dimensions.clear();
        return;
      }
      dimensions.grip(hot, target, screen);
    });
  }
  window.addEventListener("mousemove",previewGrip);
  window.addEventListener("mouseup", e => {
    if (!hot || e.button !== 0) return;
    e.stopImmediatePropagation();
    if (!down || Math.hypot(e.clientX-down[0],e.clientY-down[1]) > 3) place(e);
    else down = null;
  }, true);
  window.addEventListener("blur",cancelGrip);
  overlay.addEventListener("wheel",cancelGrip);
  window.addEventListener("keydown", e => {
    if (e.key === "Escape" && hot) {
      e.preventDefault(); e.stopImmediatePropagation(); cancelGrip(); return;
    }
    if (busy() || e.isComposing || document.querySelector("dialog[open]") || !(e.ctrlKey || e.metaKey)) return;
    if (e.key === "1") { e.preventDefault(); properties(); }
    if (e.key.toLowerCase() === "r" && views.length) {
      e.preventDefault();
      activate(views[(views.indexOf(current)+1)%views.length].handle);
    }
  }, true);
  return { refresh, doubleClick, properties, quickSelect, paintGrips, cancelGrip };
}
