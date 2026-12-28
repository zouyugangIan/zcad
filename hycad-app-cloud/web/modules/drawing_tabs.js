// Tab metadata stays in the host. The Rust runtime keeps documents, commands
// and undo stacks, with a single renderer shared by all drawings.
export function createDrawingTabs({ app, busy, beforeChange, onChange, onState, onRemove, save }) {
  const strip = document.getElementById("drawing-tabs");
  const dialog = document.getElementById("close-drawing");
  const tabs = [];
  let nextId = 0;
  let active;

  function refresh() {
    const dirty = app.drawing_dirty();
    if (active.dirty !== dirty) {
      active.dirty = dirty;
      active.row.classList.toggle("dirty", dirty);
      active.button.setAttribute("aria-label", active.name + (dirty ? " (unsaved)" : ""));
    }
    onState?.(active);
    document.title = (dirty ? "* " : "") + active.name + " — HyCAD";
  }

  function activate(tab) {
    if (active) {
      active.button.setAttribute("aria-selected", "false");
      active.button.tabIndex = -1;
    }
    active = tab;
    tab.button.setAttribute("aria-selected", "true");
    tab.button.tabIndex = 0;
    tab.row.scrollIntoView({ block: "nearest", inline: "nearest" });
    refresh();
  }

  function select(tab) {
    if (tab === active || busy()) return;
    beforeChange(active);
    app.switch_tab(tab.id, tab.name);
    activate(tab);
    onChange(tab);
  }

  function remove(tab) {
    tabs.splice(tabs.indexOf(tab), 1);
    tab.row.remove();
    app.release_tab(tab.id);
    onRemove?.(tab);
  }

  async function close(tab) {
    if (busy() || dialog.open) return;
    if (tab.dirty) {
      select(tab);
      dialog.querySelector("strong").textContent = tab.name;
      dialog.returnValue = "cancel";
      const decision = new Promise(resolve =>
        dialog.addEventListener("close", () => resolve(dialog.returnValue), { once: true }));
      dialog.showModal();
      const choice = await decision;
      if (choice === "save") {
        if (!await save() || app.drawing_dirty()) return;
      } else if (choice !== "discard") return;
    }
    if (active === tab) {
      const i = tabs.indexOf(tab);
      if (tabs.length > 1) select(tabs[i + 1] ?? tabs[i - 1]);
      else open("drawing.dxf");
    }
    if (active !== tab && tabs.includes(tab)) remove(tab);
    active.button.focus({ preventScroll: true });
  }

  function add(id, name, report, notices, blank, recoveredFrom) {
    const row = document.createElement("div");
    row.className = "drawing-tab";
    const button = document.createElement("button");
    button.type = "button";
    button.setAttribute("role", "tab");
    button.title = name;
    button.textContent = name;
    const dismiss = document.createElement("button");
    dismiss.type = "button";
    dismiss.className = "tab-close";
    dismiss.textContent = "×";
    dismiss.title = "Close " + name;
    dismiss.setAttribute("aria-label", dismiss.title);
    dismiss.tabIndex = -1;
    const tab = { id, name, report, notices, blank, row, button, recoveredFrom };
    button.onclick = () => select(tab);
    button.onkeydown = event => {
      const i = tabs.indexOf(tab);
      const target = { ArrowLeft: (i + tabs.length - 1) % tabs.length,
        ArrowRight: (i + 1) % tabs.length, Home: 0, End: tabs.length - 1 }[event.key];
      if (event.key === "Delete") void close(tab);
      else if (target !== undefined) {
        select(tabs[target]);
        active.button.focus();
      } else return;
      event.preventDefault();
      event.stopPropagation();
    };
    dismiss.onclick = () => void close(tab);
    row.onauxclick = event => { if (event.button === 1) void close(tab); };
    row.append(button, dismiss);
    strip.append(row);
    tabs.push(tab);
    activate(tab);
  }

  function open(name, bytes, snapshot = false, report = null, notices = [], candidate = null, recoveredFrom = null) {
    const previous = active;
    beforeChange(previous);
    const id = ++nextId;
    if (candidate) app.install_tab(id, name, candidate);
    else app.open_tab(id, name, bytes, snapshot);
    if (recoveredFrom) app.mark_recovered();
    if (previous.blank && !previous.dirty && !previous.inProgress && !previous.hasHistory) remove(previous);
    add(id, name, report, notices, !bytes && !candidate, recoveredFrom);
    onChange(active);
  }

  add(0, "drawing.dxf", null, [], true);
  window.addEventListener("beforeunload", event => {
    if (!tabs.some(tab => tab.dirty)) return;
    event.preventDefault();
    event.returnValue = true;
  });
  return {
    open, refresh,
    active: () => active,
    close: () => close(active),
    next: step => select(tabs[(tabs.indexOf(active) + step + tabs.length) % tabs.length]),
  };
}
