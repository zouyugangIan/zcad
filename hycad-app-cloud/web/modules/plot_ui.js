import { clientToCanvasPoint } from "./input.js";

// The modal and PDF consume one immutable plot. Never download a previously
// valid sheet after an invalid scale, area or margin has been entered.
export function createPlotUI({app, toWorld, filename, flushNavigation}) {
  const dialog = document.getElementById("plot-preview");
  const form = dialog.querySelector("form");
  const f = form.elements;
  const options = document.getElementById("model-options");
  const pick = document.getElementById("plot-pick");
  const download = form.querySelector('[value="download"]');
  const image = form.querySelector("img");
  const status = form.querySelector("[role=status]");
  const canvas = document.getElementById("cad-canvas");
  const picker = document.getElementById("plot-window");
  const rectangle = picker.querySelector("i");
  let model, name, corners, plot, url, timer, revision;

  function clear() {
    clearTimeout(timer);
    download.disabled = image.hidden = true;
    image.removeAttribute("src");
    if (url) URL.revokeObjectURL(url);
    plot?.free();
    plot = url = undefined;
  }

  function preview() {
    clear();
    if (!dialog.open) return;
    f.orientation.disabled = !f.sheet.value;
    f.units.disabled = !model || f.scale.value !== "custom";
    f.units.parentElement.hidden = f.units.disabled;
    pick.hidden = !model || f.area.value !== "window";
    pick.textContent = corners ? "Pick another window" : "Pick window";
    if (!pick.hidden && !corners) {
      status.textContent = "Pick a window on the drawing first.";
      return;
    }
    if (!form.checkValidity()) {
      status.textContent = "Check the margin and scale.";
      return;
    }
    try {
      const landscape = f.orientation.value === "Landscape";
      revision = app.drawing_revision();
      plot = model ? app.plot_model({
        area: pick.hidden ? f.area.value : {window:corners},
        paper:f.sheet.value, landscape, margin:f.margin.valueAsNumber,
        unitsPerMm: f.units.disabled ? Number(f.scale.value) || null : f.units.valueAsNumber,
        monochrome:f.monochrome.checked, lineweights:f.lineweights.checked,
      }) : app.plot_preview(f.sheet.value, landscape);
      url = URL.createObjectURL(new Blob([plot.svg()], {type:"image/svg+xml"}));
      image.src = url;
      image.hidden = false;
      download.disabled = false;
      const detail = model ? "1 mm = " + Number(plot.units_per_mm().toPrecision(7)) + " drawing units" : "Layout margins apply";
      status.textContent = name + " · " + detail + ". Print at actual size.";
    } catch (error) {
      clear();
      status.textContent = String(error);
    }
  }
  form.oninput = event => {
    if (event.target.type !== "number") return;
    clear();
    status.textContent = "Updating preview…";
    timer = setTimeout(preview, 180);
  };
  form.onchange = event => { if (event.target.type !== "number" || !plot) preview(); };
  form.onsubmit = event => {
    if (event.submitter !== download) return;
    event.preventDefault();
    if (!plot || download.disabled) return;
    if (revision !== app.drawing_revision()) { preview(); return; }
    try {
      const link = document.createElement("a");
      const file = URL.createObjectURL(new Blob([plot.pdf()], {type:"application/pdf"}));
      link.href = file;
      link.download = filename(model ? undefined : name);
      link.click();
      setTimeout(() => URL.revokeObjectURL(file), 30000);
      dialog.close();
    } catch (error) { status.textContent = String(error); }
  };
  dialog.onclose = clear;

  // A second modal covers the actual canvas without sending any command
  // points, selection gestures or zoom events to the drawing.
  let rect, start;
  function finishPick() {
    start = null;
    rectangle.hidden = true;
    dialog.classList.remove("picking");
    picker.close();
    preview();
    pick.focus();
  }
  pick.onclick = () => {
    rect = canvas.getBoundingClientRect();
    for (const key of ["left","top","width","height"]) picker.style[key] = rect[key] + "px";
    dialog.classList.add("picking");
    picker.showModal();
  };
  picker.oncancel = e => { e.preventDefault(); finishPick(); };
  window.addEventListener("resize", () => { if (picker.open) finishPick(); });
  const local = e => ({
    x: Math.max(0, Math.min(rect.width, e.clientX - rect.left)),
    y: Math.max(0, Math.min(rect.height, e.clientY - rect.top)),
  });
  const world = p => {
    const {x,y} = clientToCanvasPoint(canvas, rect.left+p.x, rect.top+p.y, rect);
    const v = toWorld(x,y);
    return [v.x,v.y];
  };
  picker.onpointerdown = e => {
    if (!e.isPrimary || e.button !== 0 || e.clientX < rect.left || e.clientX > rect.right ||
        e.clientY < rect.top || e.clientY > rect.bottom) return;
    start = local(e);
    picker.setPointerCapture(e.pointerId);
  };
  picker.onpointermove = e => {
    if (!start || !e.isPrimary) return;
    const p = local(e);
    rectangle.hidden = false;
    rectangle.style.left = Math.min(start.x,p.x) + "px";
    rectangle.style.top = Math.min(start.y,p.y) + "px";
    rectangle.style.width = Math.abs(start.x-p.x) + "px";
    rectangle.style.height = Math.abs(start.y-p.y) + "px";
  };
  picker.onpointerup = e => {
    if (!start || !e.isPrimary) return;
    const p = local(e);
    if (Math.abs(start.x-p.x) >= 3 && Math.abs(start.y-p.y) >= 3) {
      corners = [world(start),world(p)];
    }
    finishPick();
  };
  picker.onpointercancel = finishPick;

  return () => {
    flushNavigation();
    name = app.drawing_spaces().current;
    model = name === "Model";
    form.reset();
    corners = null;
    options.hidden = options.disabled = !model;
    for (const option of f.sheet.options) {
      option.hidden = option.disabled = model ? !option.value : !["","A3","A4"].includes(option.value);
    }
    f.sheet.value = model ? "A4" : "";
    dialog.showModal();
    preview();
  };
}
