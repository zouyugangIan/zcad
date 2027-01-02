import { createCleanup } from "./geometry_cleanup.js";
import { createDraftingUI } from "./drafting_ui.js";
import { createFindReplace } from "./find_replace.js";
import { createLayerManager } from "./layer_manager.js";
import { createPlotUI } from "./plot_ui.js";

// All entry points route to the same command adapter. The drawing clipboard
// holds CAD objects only and never reads or overwrites the system clipboard.
export function createDrawingActions(host) {
  const {app, commands, notify, busy, cancelGrip} = host;
  const drafting = createDraftingUI(host);
  const layers = createLayerManager(host);
  const find = createFindReplace(host);
  const cleanup = createCleanup(host);
  const plot = createPlotUI(host);
  const byId = id => document.getElementById(id);
  const dialog = byId("cad-clipboard");
  const clipButtons = Array.from(dialog.querySelectorAll("[data-clip]"));

  for (const button of document.querySelectorAll(".tool-dialog [data-close]")) {
    button.onclick = () => button.closest("dialog").close();
  }

  function clipboard() {
    const info = app.clipboard_info();
    dialog.querySelector("p").textContent = info.selected + " selected · " + info.count + " on the drawing clipboard";
    for (const button of clipButtons) {
      const cmd = button.dataset.clip;
      button.disabled = cmd === "pasteorig" ? !info.canPasteOriginal : cmd.startsWith("paste") && !info.count;
    }
    dialog.showModal();
  }

  function clip(cmd) {
    const info = app.clipboard_info();
    if (cmd.startsWith("paste") && !info.count) {
      notify("The drawing clipboard is empty. Copy drawing objects first.", "info");
      return;
    }
    const direct = cmd === "pasteorig" || (info.selected && ["copyclip","cutclip"].includes(cmd));
    const outcome = direct ? commands.execute(cmd) : commands.start(cmd);
    if (outcome?.success === false) notify(outcome.message, "error");
    else if (direct && cmd !== "pasteorig" && outcome?.success) {
      notify(app.clipboard_info().count + " object(s) on the drawing clipboard", "success");
    }
  }

  const actions = new Map([
    ["geometrycleanup",cleanup], ["geometrycleanupopen",cleanup], ["cleanup",cleanup],
    ["clipboard",clipboard], ["find",find], ["plot",plot], ["exportpdf",plot],
    ["la",() => layers.show()], ["layer",() => layers.show()], ["layers",() => layers.show()],
    ["layerstate",() => layers.show(undefined,true)],
    ["layuniso",() => layers.isolate(true)],
    ["layiso",() => app.clipboard_info().selected ? layers.isolate(false) : commands.start("layiso")],
    ...["ds","dsettings","os","osnap","ddosnap"].map(key => [key,drafting.show]),
  ]);
  function run(cmd) {
    if (!actions.has(cmd)) return false;
    if (busy() || app.is_command_in_progress()) return true;
    if (app.block_edit() && ["plot","exportpdf"].includes(cmd)) {
      notify("Close the block editor before plotting.", "info");
      return true;
    }
    cancelGrip();
    actions.get(cmd)();
    return true;
  }

  for (const button of clipButtons) {
    const cmd = button.dataset.clip;
    actions.set(cmd,() => clip(cmd));
    button.onclick = () => { dialog.close(); run(cmd); };
  }
  const review = byId("review-menu");
  review.addEventListener("beforetoggle", event => {
    if (event.newState !== "open") return;
    const r = byId("review-button").getBoundingClientRect();
    review.style.left = Math.max(6, Math.min(r.left, innerWidth - 260)) + "px";
    review.style.top = Math.min(r.bottom + 4, innerHeight - 138) + "px";
  });
  review.addEventListener("click", () => review.hidePopover());
  const buttons = {
    "cleanup-button":"geometrycleanup",
    "clipboard-button":"clipboard", "find-button":"find", "plot-pdf":"plot",
    "layer-manager-button":"layer", "layer-isolate":"layiso", "layer-unisolate":"layuniso",
    "drafting-button":"dsettings",
  };
  for (const [id,cmd] of Object.entries(buttons)) byId(id).onclick = () => run(cmd);

  function refresh(space, disabled) {
    const blocked = busy() || app.is_command_in_progress();
    for (const id of Object.keys(buttons)) byId(id).disabled = blocked;
    byId("review-button").disabled = blocked;
    byId("plot-pdf").hidden = false;
    byId("plot-pdf").disabled = disabled;
    byId("layer-unisolate").disabled = blocked || !space.isolated;
    drafting.refresh();
  }
  function shortcut(e, primary, textInput) {
    if (drafting.shortcut(e)) return true;
    if (!primary || textInput || e.altKey || e.isComposing || window.getSelection()?.toString()) return false;
    const key = e.key.toLowerCase();
    const shortcuts = e.shiftKey ? {c:"copybase",v:"pasteblock"} :
      {c:"copyclip",x:"cutclip",v:"pasteclip",f:"find",p:"plot"};
    if (!Object.hasOwn(shortcuts,key)) return false;
    e.preventDefault();
    if (!e.repeat) run(shortcuts[key]);
    return true;
  }
  return {shortcut,refresh,run,layers,has:cmd => actions.has(cmd.toLowerCase())};
}
