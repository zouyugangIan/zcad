// Presentation only. Both the preview vectors and the repair choices come
// from the same model-space scan. The browser never sends edited coordinates.
const byId = id => document.getElementById(id);
const names = { gap: "Gap", overshoot: "Overshoot", undershoot: "Undershoot", angle: "Off axis" };
const number = value => Number(value.toPrecision(7)).toString();

export function createCleanup({app, commands, toScreen, flushNavigation}) {
  const dialog = byId("cleanup-dialog");
  const form = dialog.querySelector("form");
  const fields = form.elements;
  const canvas = byId("cad-canvas");
  const status = byId("cleanup-status");
  const list = byId("cleanup-list");
  const svg = byId("cleanup-overlay");
  const options = byId("cleanup-options");
  const choice = byId("cleanup-choice");
  const apply = byId("cleanup-apply");
  const reset = byId("cleanup-reset");
  const rows = [];
  let active, params, initial, changedView = false;

  function restore() {
    if (changedView) commands.execute("view.review", initial);
    changedView = false;
    svg.replaceChildren();
  }

  function vector(tag, kind, attrs) {
    const element = document.createElementNS(svg.namespaceURI, tag);
    element.setAttribute("class", kind);
    for (const [key, value] of Object.entries(attrs)) element.setAttribute(key, value);
    svg.append(element);
  }

  function preview() {
    if (!dialog.open || !active) return;
    const {edits} = active.issue.options[active.option];
    const {from, to} = edits[0];
    const r = canvas.getBoundingClientRect();
    const panel = dialog.querySelector("section").getBoundingClientRect();
    const narrow = matchMedia("(max-width:760px)").matches;
    const w = narrow ? r.width : Math.max(80, panel.left - r.left);
    const h = narrow ? Math.max(80, panel.top - r.top) : r.height;
    const span = Math.hypot(to.x - from.x, to.y - from.y);
    const height = Math.max(1e-8, 7 * span * r.height / Math.min(w, h));
    // Keep the issue in the uncovered part of the real canvas, including
    // when the view is twisted or the backing store uses fractional scaling.
    const angle = -initial.twist * Math.PI / 180;
    const x = (r.width - w) * height / (2 * r.height);
    const y = (h - r.height) * height / (2 * r.height);
    const center = [(from.x + to.x) / 2 + x*Math.cos(angle) - y*Math.sin(angle),
                    (from.y + to.y) / 2 + x*Math.sin(angle) + y*Math.cos(angle)];
    if (!commands.execute("view.review", { center, height })?.success) return;
    changedView = true;
    Object.assign(svg.style, {left:r.left+"px", top:r.top+"px", width:r.width+"px", height:r.height+"px"});
    const screen = p => {
      const q = toScreen(p.x,p.y);
      return { x: q.x*r.width/canvas.width, y: q.y*r.height/canvas.height };
    };
    svg.replaceChildren();
    for (const edit of edits) {
      const a = screen(edit.base);
      for (const [key, kind] of [["from","before"],["to","after"]]) {
        const b = screen(edit[key]);
        vector("line", kind, {x1:a.x, y1:a.y, x2:b.x, y2:b.y});
        vector("circle", kind, {cx:b.x, cy:b.y, r:6});
      }
    }
    byId("cleanup-change").textContent = edits.map(e => "#" + e.handle + "  Δx " +
      number(e.to.x-e.from.x) + "   Δy " + number(e.to.y-e.from.y)).join("  ·  ");
  }

  function update() {
    let n = 0;
    for (const row of rows) {
      row.node.classList.toggle("active", row === active);
      row.node.classList.toggle("kept", row.kept);
      row.check.checked = row.chosen;
      row.button.setAttribute("aria-pressed", String(row === active));
      row.measure.textContent = row.kept ? "Kept" : number(row.issue.measure) + (row.issue.kind === "angle" ? "°" : "");
      if (row.chosen) n++;
    }
    reset.disabled = apply.disabled = !n;
    apply.textContent = n ? "Apply checked (" + n + ")" : "Apply checked";
    options.hidden = !active;
  }

  function focus(row) {
    active = row;
    choice.replaceChildren(...row.issue.options.map((opt,i) => new Option(opt.label, i)));
    choice.selectedIndex = row.option;
    update();
    row.node.scrollIntoView({block:"nearest"});
    preview();
  }

  function add(issue) {
    const node = document.createElement("div");
    const button = document.createElement("button");
    const check = document.createElement("input");
    const measure = document.createElement("span");
    const info = document.createElement("small");
    const row = {node,button,check,measure,issue,chosen:false,kept:false,option:0};
    info.textContent = "#" + issue.options[0].edits[0].handle + " · " + issue.layer;
    info.title = info.textContent;
    check.type = "checkbox";
    check.setAttribute("aria-label", "Apply " + names[issue.kind] + " " + info.textContent);
    check.onchange = () => { row.chosen = check.checked; row.kept = false; focus(row); };
    button.type = "button";
    button.append(names[issue.kind],info,measure);
    button.onclick = () => focus(row);
    node.append(check,button);
    rows.push(row);
    list.append(node);
  }

  function clear() {
    active = params = null;
    rows.length = 0;
    list.replaceChildren();
    restore();
    update();
  }

  function scan(message = "") {
    clear();
    const kinds = new FormData(form).getAll("kind");
    if (!kinds.length) { status.textContent = "Choose issue types to check."; return; }
    params = {kinds, tolerance: fields.tolerance.valueAsNumber, angle: fields.angle.valueAsNumber,
      selectionOnly: fields.scope.value === "selection", expectedRevision:Number(app.drawing_revision())};
    try {
      const result = commands.query("geometrycleanup", params);
      status.textContent = message + result.scanned + " checked · " + result.skipped + " skipped · " +
        result.issues.length + (result.truncated ? "+ issues. Showing the first 500." : " issues");
      for (const issue of result.issues) add(issue);
      if (rows.length) focus(rows[0]);
    } catch (error) { status.textContent = error.message; }
  }

  form.oninput = () => { clear(); status.textContent = "Scan to update the preview."; };
  form.onsubmit = e => { e.preventDefault(); scan(); };
  choice.onchange = () => { active.option = choice.selectedIndex; active.kept = false; update(); preview(); };
  reset.onclick = () => { for (const row of rows) row.chosen = false; update(); };
  function next() {
    const index = rows.indexOf(active);
    for (let step = 1; step <= rows.length; ++step) {
      const row = rows[(index+step)%rows.length];
      if (!row.kept) return focus(row);
    }
    active = null;
    restore();
    update();
    status.textContent = "All issues kept as drawn. Scan again to review.";
  }
  byId("cleanup-next").onclick = next;
  byId("cleanup-skip").onclick = () => { active.kept = true; active.chosen = false; next(); };
  apply.onclick = () => {
    const fixes = rows.filter(row => row.chosen).map(row => ({id:row.issue.id,option:row.option}));
    if (!params || !fixes.length) return;
    const out = commands.execute("geometrycleanup", {...params,fixes});
    if (!out?.success) { status.textContent = out?.message || "Scan again before applying."; return; }
    scan(out.result.fixed + " repaired in one undo step. ");
  };
  dialog.onclose = () => { window.removeEventListener("resize", preview); clear(); };
  return () => {
    flushNavigation();
    initial = commands.query("view.get");
    const selected = app.clipboard_info().selected > 0;
    fields.scope.options[1].disabled = !selected;
    fields.scope.value = selected ? "selection" : "space";
    dialog.showModal();
    window.addEventListener("resize",preview);
    if (form.checkValidity()) scan();
    else status.textContent = "Enter valid tolerances to scan.";
  };
}
