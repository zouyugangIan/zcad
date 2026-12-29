const keys = {F8:"ortho", F9:"snap", F10:"polar", F11:"otrack"};

export function createDraftingUI({app, settings, commands, busy}) {
  const dialog = document.getElementById("drafting-dialog");
  const form = dialog.querySelector("form");
  const f = form.elements;
  const choices = document.getElementById("snap-choices");
  const toggles = document.querySelectorAll("[data-draft]");
  const message = form.querySelector("[role=status]");
  const hint = message.textContent;
  let offBit;
  const toggle = name => {
    if (busy()) return;
    app.reset_tracking();
    commands.execute(name);
  };
  for (const button of toggles) button.onclick = () => toggle(button.dataset.draft);
  const checks = () => choices.querySelectorAll("input");
  document.getElementById("snap-all").onclick = () => { for (const c of checks()) c.checked = true; };
  document.getElementById("snap-none").onclick = () => { for (const c of checks()) c.checked = false; };

  function show() {
    const s = settings();
    offBit = s.offBit;
    choices.replaceChildren(...s.choices.map(([bit,name]) => {
      const label = document.createElement("label");
      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = !!(s.osmode & bit);
      box.value = bit;
      label.append(box,name);
      return label;
    }));
    for (const key of ["enabled","tracking","hatch","snap"]) f[key].checked = s[key];
    f.direction.value = s.ortho ? "ortho" : s.polar ? "polar" : "";
    f.polarang.value = Number(s.polarang.toPrecision(12));
    f.aperture.value = s.aperture;
    f.dx.value = s.snapunit[0];
    f.dy.value = s.snapunit[1];
    message.textContent = hint;
    dialog.showModal();
  }

  form.onsubmit = event => {
    event.preventDefault();
    let osmode = f.enabled.checked ? 0 : offBit;
    for (const c of checks()) if (c.checked) osmode |= Number(c.value);
    const result = commands.execute("dsettings", {
      osmode, ortho:f.direction.value === "ortho", polar:f.direction.value === "polar",
      polarang:f.polarang.valueAsNumber, aperture:f.aperture.valueAsNumber,
      tracking:f.tracking.checked, hatch:f.hatch.checked, snap:f.snap.checked,
      snapunit:[f.dx.valueAsNumber,f.dy.valueAsNumber],
    });
    if (result?.success) dialog.close();
    else message.textContent = result?.message || "Check drafting settings.";
  };

  function refresh() {
    const s = settings();
    for (const button of toggles) {
      const name = button.dataset.draft;
      const active = s[name === "otrack" ? "tracking" : name];
      button.setAttribute("aria-pressed",String(active));
      button.classList.toggle("active",active);
      button.disabled = busy();
    }
  }
  function shortcut(e) {
    if (!Object.hasOwn(keys,e.key) || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return false;
    e.preventDefault();
    if (!e.repeat) toggle(keys[e.key]);
    return true;
  }
  return {show,refresh,shortcut};
}

// Tracking paths are computed in drawing coordinates. Convert the endpoints
// independently for twisted views, device pixel ratios and floating viewports.
export function drawTracking(ctx, cursor, toScreen) {
  if (!ctx || !(cursor.track || cursor.acquired.length)) return;
  const screen = p => toScreen(p.x,p.y);
  ctx.save();
  ctx.lineWidth = 1.5;
  ctx.strokeStyle = "#51da9e";
  ctx.beginPath();
  for (const point of cursor.acquired) {
    const {x,y} = screen(point);
    ctx.moveTo(x-6,y); ctx.lineTo(x+6,y);
    ctx.moveTo(x,y-6); ctx.lineTo(x,y+6);
  }
  ctx.stroke();
  if (cursor.track) {
    const tip = screen(cursor.track.point);
    ctx.setLineDash([6,4]);
    ctx.beginPath();
    for (const path of cursor.track.paths) {
      const p = screen(path.from);
      ctx.moveTo(p.x,p.y);
      ctx.lineTo(tip.x,tip.y);
    }
    ctx.stroke();
  }
  ctx.restore();
}
