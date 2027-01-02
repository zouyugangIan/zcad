import { clientToCanvasPoint } from "./input.js";

export function createSelectionCycling({app, canvas, overlay, commands, schedule, busy, flushNavigation}) {
  const badge = document.getElementById("overlap-badge");
  const dialog = document.getElementById("overlap-picker");
  const list = dialog.querySelector("section");
  const title = dialog.querySelector("strong");
  let pointer, mode = 0, highlighted = -1;
  let items = [];

  function clear() {
    badge.hidden = true;
    pointer = null;
    if (dialog.open) dialog.close();
  }

  function hover(event, point) {
    badge.hidden = true;
    if (event.buttons || busy() || dialog.open) return;
    pointer = {clientX:event.clientX, clientY:event.clientY};
    if (!mode || !app.overlap_at(point.x, point.y)) return;
    badge.style.left = Math.min(innerWidth-40,event.clientX+16) + "px";
    badge.style.top = Math.min(innerHeight-30,event.clientY+12) + "px";
    badge.hidden = false;
  }

  function highlight(index, focus) {
    if (!dialog.open) return;
    if (index !== highlighted) {
      highlighted = index;
      for (const [i,button] of Array.from(list.children).entries()) {
        button.classList.toggle("preview", i === index);
        button.tabIndex = i === index ? 0 : -1;
      }
      app.set_preview_selection_ids([items[index].id], "window");
      schedule();
    }
    if (focus) list.children[index].focus({preventScroll:true});
    list.children[index].scrollIntoView({block:"nearest"});
  }

  function show(point, event, modifier, force = false) {
    if (busy() || !force && mode !== 2 || dialog.open) return false;
    const data = app.pick_choices(point.x, point.y);
    if (!data?.choices?.length) return false;
    items = data.choices;
    highlighted = -1;
    badge.hidden = true;
    title.textContent = "Choose object · " + items.length + (data.truncated ? "+" : "");
    list.replaceChildren(...items.map((item,i) => {
      const button = document.createElement("button");
      const kind = document.createElement("span");
      const layer = document.createElement("span");
      const handle = document.createElement("code");
      kind.textContent = item.kind;
      layer.textContent = item.layer;
      handle.textContent = "#" + item.handle;
      button.title = [item.kind, item.layer, handle.textContent].join(" · ");
      button.setAttribute("aria-pressed", String(item.selected));
      button.append(kind,layer,handle);
      button.onmouseenter = () => highlight(i,false);
      button.onfocus = () => highlight(i,false);
      button.onclick = () => {
        dialog.close();
        commands.choose(item.id,modifier);
      };
      return button;
    }));
    dialog.showModal();
    const width = dialog.offsetWidth, height = dialog.offsetHeight;
    const left = event.clientX + 16 + width < innerWidth ? event.clientX + 16 : event.clientX - 16 - width;
    dialog.style.left = Math.max(6, left) + "px";
    dialog.style.top = Math.max(6, Math.min(innerHeight-height-6,event.clientY-18)) + "px";
    highlight(0,true);
    return true;
  }

  dialog.onkeydown = e => {
    const step = e.key === "ArrowDown" || (e.shiftKey && e.code === "Space") ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (step) {
      e.preventDefault();
      highlight((highlighted+step+items.length)%items.length,true);
    } else if (e.key === "Enter" && highlighted >= 0) {
      e.preventDefault();
      list.children[highlighted].click();
    }
  };
  dialog.onclick = e => {
    if (e.target !== dialog) return;
    const r = dialog.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) dialog.close();
  };
  dialog.onclose = () => {
    if (dialog.open) return;
    list.replaceChildren();
    items = [];
    highlighted = -1;
    app.clear_preselect_highlights();
    schedule();
  };
  // Capture before the command line handles Space as Enter. Never
  // intercept a text edit, an IME composition or a point-only prompt.
  document.addEventListener("keydown", e => {
    if (!e.shiftKey || e.code !== "Space" || e.isComposing || e.altKey || e.ctrlKey || e.metaKey ||
        !pointer || !overlay.matches(":hover") || document.querySelector("dialog[open]")) return;
    if (e.target.matches("input,textarea,select,[contenteditable=true]") &&
        (e.target.id !== "command-input" || e.target.value)) return;
    const pos = pointer;
    flushNavigation();
    if (show(clientToCanvasPoint(canvas,pos.clientX,pos.clientY),pos,"replace",true)) {
      e.preventDefault();
      e.stopPropagation();
    }
  },true);
  overlay.addEventListener("mouseleave", () => { badge.hidden = true; pointer = null; });
  overlay.addEventListener("mousedown", () => { badge.hidden = true; });
  window.addEventListener("blur",clear);
  window.addEventListener("resize",clear);
  return {hover, show, clear, setMode: next => { mode = next; badge.hidden = true; }};
}
