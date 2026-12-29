// Only layer names and command parameters cross the host boundary. Layer
// identity, property validation, state restoration and history stay in Rust.
export function createLayerManager({ app, commands, notify }) {
  const byId = id => document.getElementById(id);
  const dialog = byId("manage-layers");
  const edit = byId("layer-edit");
  const states = byId("layer-states");
  const f = edit.elements;
  const g = states.elements;
  const status = byId("layer-manager-status");
  let revision, info, layer, pending;
  const flags = ["on", "frozen", "locked", "plot"];

  function resetConfirmation() {
    if (!pending) return;
    pending.button.textContent = pending.label;
    pending = null;
  }
  dialog.addEventListener("input", resetConfirmation);
  function confirmed(button, message) {
    if (pending?.button === button) {
      resetConfirmation();
      return true;
    }
    resetConfirmation();
    pending = {button, label:button.textContent};
    button.textContent = "Confirm";
    status.textContent = message;
    return false;
  }
  function showLayer() {
    resetConfirmation();
    layer = info.layers.find(l => l.name === f.layer.value);
    const protectedName = !layer || ["0","defpoints"].includes(layer.name.toLowerCase()) || layer.name.includes("|");
    f.layerName.value = layer?.name ?? "";
    f.layerName.readOnly = !!layer && protectedName;
    f.description.value = layer?.description ?? "";
    f.color.value = layer?.color ?? "";
    for (const key of flags) f[key].checked = layer?.[key] ?? ["on","plot"].includes(key);
    f.current.checked = !!layer?.current;
    f.current.disabled = !!layer?.current;
    f.frozen.disabled = !!layer?.current;
    byId("delete-layer").disabled = protectedName || layer.current || layer.used;
    byId("isolate-layer").disabled = !layer;
    edit.querySelector("[type=submit]").textContent = layer ? "Apply" : "Create layer";
    status.textContent = !layer ? "Enter a new layer name." :
      layer.used ? "This layer is in use. Only empty, non-current layers can be deleted." : "";
  }
  function showState() {
    resetConfirmation();
    g.stateName.value = g.state.value;
    for (const id of ["rename-state","remove-state","restore-state"]) byId(id).disabled = !g.state.value;
  }
  function reload(name, state) {
    info = commands.query("layer");
    revision = Number(app.drawing_revision());
    f.layer.replaceChildren(...info.layers.map(l => new Option(l.name + (l.current ? " · Current" : ""), l.name)),
      new Option("+ New layer",""));
    f.layer.value = info.layers.some(l => l.name === name) ? name : info.layers.find(l => l.current)?.name ?? "0";
    g.state.replaceChildren(new Option("New state",""), ...info.states.map(n => new Option(n,n)));
    if (info.states.includes(state)) g.state.value = state;
    showLayer();
    showState();
  }
  function submit(command, args, message, name = layer?.name, state = g.state.value) {
    resetConfirmation();
    const outcome = commands.execute(command, {...args, expectedRevision:revision});
    if (!outcome?.success) {
      status.textContent = outcome?.message || "Could not update layers.";
      return false;
    }
    reload(name,state);
    status.textContent = outcome.kind === "no_change" ? "Already up to date." : message;
    return true;
  }
  edit.onsubmit = event => {
    event.preventDefault();
    const name = f.layerName.value.trim();
    const patch = {name:layer?.name ?? name};
    if (layer && name !== layer.name) patch.newName = name;
    if (f.current.checked && f.frozen.checked) {
      status.textContent = "A current layer cannot be frozen.";
      return;
    }
    if (!layer?.current && f.current.checked) patch.current = true;
    if (f.color.value.trim() && f.color.value !== layer?.color) patch.color = f.color.value.trim();
    if (f.description.value !== layer?.description) patch.description = f.description.value;
    for (const key of flags) if (f[key].checked !== layer?.[key]) patch[key] = f[key].checked;
    submit(layer ? "layer.set" : "layer.new",patch,"Layer saved · " + name,name);
  };
  f.layer.onchange = showLayer;
  g.state.onchange = showState;
  byId("new-layer").onclick = () => { f.layer.value = ""; showLayer(); f.layerName.focus(); };
  byId("delete-layer").onclick = event => {
    if (layer && confirmed(event.currentTarget,"Delete empty layer “" + layer.name + "”?")) {
      submit("layer.delete",{name:layer.name},"Unused layer deleted.");
    }
  };
  byId("isolate-layer").onclick = () => {
    if (layer && submit("layiso",{names:[layer.name]},"Layer isolated.")) dialog.close();
  };
  states.onsubmit = event => {
    event.preventDefault();
    const name = g.stateName.value.trim();
    const existing = info.states.find(n => n.toLowerCase() === name.toLowerCase());
    if (existing && !confirmed(states.querySelector("[type=submit]"),"Overwrite the saved settings for “" + existing + "”?")) return;
    submit("layerstate.save",{name:existing ?? name},"State saved with this drawing.",layer?.name,existing ?? name);
  };
  byId("rename-state").onclick = () => {
    const to = g.stateName.value.trim();
    submit("layerstate.rename",{from:g.state.value,to},"State renamed.",layer?.name,to);
  };
  byId("remove-state").onclick = event => {
    if (confirmed(event.currentTarget,"Delete state “" + g.state.value + "”?")) {
      submit("layerstate.delete",{name:g.state.value},"State deleted.",layer?.name,"");
    }
  };
  byId("restore-state").onclick = () => {
    const properties = new FormData(states).getAll("property");
    if (!properties.length) { status.textContent = "Choose at least one property to restore."; return; }
    submit("layerstate.restore",{name:g.state.value,properties},"Layer settings restored. New layers are unchanged.");
  };
  function show(name, focusState = false) {
    try {
      reload(name);
      dialog.showModal();
      if (focusState) g.stateName.focus();
      else f.layer.focus();
    } catch (error) { notify(error.message,"error"); }
  }
  function isolate(restore) {
    const outcome = commands.execute(restore ? "layuniso" : "layiso");
    if (outcome?.success) notify(restore ? "Layer visibility restored" : "Selection layers isolated", "success");
    else notify(outcome?.message || "Select objects on the layers to isolate.", "info");
  }
  return {show, isolate};
}

// Imported names are data. Avoid inserting them into HTML or inline handlers.
export function renderLayers(list, layers, current, weights, actions) {
  const fragment = document.createDocumentFragment();
  const button = (className, title, text, click) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = className;
    b.title = title;
    b.setAttribute("aria-label", title);
    b.textContent = text;
    b.onclick = click;
    return b;
  };
  const options = document.createElement("select");
  options.className = "layer-lineweight-select";
  options.append(...weights.map(w => new Option(w.label, w.value)));
  for (const layer of layers) {
    const {name,visible,locked,color} = layer;
    const selected = name === current;
    const row = document.createElement("div");
    row.className = "layer-item";
    row.classList.toggle("current-layer", selected);
    row.classList.toggle("hidden-layer", !visible);
    row.dataset.layerName = name;
    const dot = button("layer-color-swatch", "Color: " + color + " (Click to change)", "", () => actions.color(name,color));
    dot.style.backgroundColor = color;
    const label = button("layer-name" + (selected ? " current" : ""), name, name, () => actions.edit(name));
    label.setAttribute("aria-label", "Edit layer " + name);
    const info = document.createElement("div");
    info.className = "layer-info";
    info.append(label);
    const weight = options.cloneNode(true);
    weight.value = String(layer.lineweight_dxf ?? -3);
    weight.title = "Lineweight: " + layer.lineweight;
    weight.setAttribute("aria-label","Lineweight for " + name);
    weight.onchange = () => actions.weight(name, weight.value);
    const count = document.createElement("span");
    count.className = "layer-entity-count";
    count.textContent = layer.entity_count ?? 0;
    row.append(
      button("layer-icon-btn current-btn" + (selected ? " current" : ""), selected ? "Current layer" : "Set as current layer", selected ? "●" : "○", () => actions.current(name)),
      button("layer-icon-btn " + (visible ? "on" : "off"),visible ? "Click to hide" : "Click to show",visible ? "👁" : "👁‍🗨", () => actions.visible(name)),
      button("layer-icon-btn" + (locked ? " locked" : ""), locked ? "Locked" : "Unlocked", locked ? "🔒" : "🔓", () => actions.lock(name)),
      dot,info,weight,count);
    fragment.append(row);
  }
  list.replaceChildren(fragment);
}
