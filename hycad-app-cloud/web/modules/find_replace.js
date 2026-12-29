// Keep only the current page in the DOM. The engine recomputes the same
// bounded query for Replace All, across every page, in one transaction.
const PAGE = 50;

export function createFindReplace({app, commands, notify}) {
  const dialog = document.getElementById("find-dialog");
  const form = dialog.querySelector("form");
  const f = form.elements;
  const status = dialog.querySelector("#find-status");
  const list = dialog.querySelector("#find-results");
  const pages = dialog.querySelector("#find-pages");
  const confirm = dialog.querySelector("#find-confirm");
  const locate = dialog.querySelector("#find-locate");
  const select = dialog.querySelector("#find-select");
  const replace = dialog.querySelector("#find-replace");
  const all = dialog.querySelector("#find-all");
  let timer, page, result, active, params, pending;

  function update() {
    locate.disabled = !active;
    replace.disabled = !active || active.locked;
    select.disabled = all.disabled = !result || result.total === result.locked;
    for (const row of list.children) row.setAttribute("aria-pressed", String(row.dataset.handle === active?.handle));
    confirm.hidden = !pending;
    form.querySelector("footer").hidden = !!pending;
  }

  function rowFor(match) {
    const row = document.createElement("button");
    row.type = "button";
    row.dataset.handle = match.handle;
    const label = document.createElement("small");
    label.textContent = [match.type, "#" + match.handle, match.layer, match.locked ? "Locked" : ""].filter(Boolean).join(" · ");
    // Hit offsets count Unicode scalar values, not JS UTF-16 code units.
    const chars = Array.from(match.snippet);
    const mark = document.createElement("mark");
    mark.textContent = chars.slice(match.hit, match.hit + match.hitLen).join("");
    const sample = document.createElement("span");
    sample.append(chars.slice(0,match.hit).join(""), mark, chars.slice(match.hit + match.hitLen).join(""));
    const count = document.createElement("b");
    count.textContent = "×" + match.count;
    row.append(label, sample, count);
    row.onclick = () => {
      active = match;
      pending = null;
      update();
    };
    return row;
  }

  function search(index = 0, message = "") {
    clearTimeout(timer);
    if (!dialog.open) return;
    result = active = pending = null;
    list.replaceChildren();
    pages.hidden = true;
    status.textContent = "Enter text to find.";
    if (f.needle.value) {
      page = index;
      params = {
        find: f.needle.value, wholeWord: f.wholeWord.checked, matchCase: f.matchCase.checked,
        selectionOnly: f.scope.value === "selection", expectedRevision: Number(app.drawing_revision()),
        limit: PAGE, ...(f.kind.value && {types:[f.kind.value]}),
      };
      try {
        result = commands.query("find", {...params, preview:true, offset:page*PAGE});
        if (page && !result.matches.length) return search(0,message);
        active = result.matches[0];
        list.replaceChildren(...result.matches.map(rowFor));
        list.scrollTop = 0;
        status.textContent = message + result.message + (result.locked ? " · " + result.locked + " locked" : "");
        pages.hidden = result.objects <= PAGE;
        pages.querySelector("span").textContent = "Page " + (page+1) + " of " + Math.ceil(result.objects / PAGE);
        pages.querySelector('[data-page="-1"]').disabled = page === 0;
        pages.querySelector('[data-page="1"]').disabled = (page+1)*PAGE >= result.objects;
      } catch (error) {
        status.textContent = error.message;
      }
    }
    update();
  }

  form.oninput = event => {
    pending = null;
    if (event.target !== f.replacement) {
      clearTimeout(timer);
      result = active = null;
      list.replaceChildren();
      pages.hidden = true;
      status.textContent = "Searching…";
      if (!event.isComposing) timer = setTimeout(search, 160);
    }
    update();
  };
  // A native search box consumes Esc when it still contains text. Preserve
  // the last query and use a single Esc to return to drawing, like other tools.
  f.needle.onkeydown = event => {
    if (event.key === "Escape" && !event.isComposing) {
      event.preventDefault();
      event.stopPropagation();
      dialog.close();
    }
  };
  f.needle.oncompositionend = () => { clearTimeout(timer); timer = setTimeout(search, 160); };
  form.onsubmit = event => { event.preventDefault(); search(); };
  dialog.onclose = () => { clearTimeout(timer); list.replaceChildren(); pending = active = result = null; };
  for (const button of pages.querySelectorAll("button")) {
    button.onclick = () => search(page + Number(button.dataset.page));
  }
  locate.onclick = () => {
    if (!active) return;
    if (!active.locked) commands.execute("select",{handles:[active.handle]});
    // Zooming through an unlocked floating viewport would change the sheet.
    if (!app.drawing_spaces().viewports.active) commands.execute("zoom.object",{handles:[active.handle]});
    dialog.close();
    notify(active.type + " #" + active.handle + " · " + active.layer + (active.locked ? " · Locked" : ""), "info");
  };
  select.onclick = () => {
    if (commands.execute("find", params)?.success) dialog.close();
  };
  function prepare(one) {
    if (!result || (one && (!active || active.locked))) return;
    const n = one ? active.count : result.total - result.locked;
    pending = {...params, replace:f.replacement.value, ...(one && {handles:[active.handle]})};
    confirm.querySelector("p").textContent = (pending.replace ? "Replace " : "Remove ") + n +
      " editable occurrence(s)" + (one ? " in #" + active.handle : " across all pages") +
      (pending.replace ? " with “" + pending.replace + "”" : "") + "? Undo restores the entire change.";
    update();
    confirm.querySelector("[data-back]").focus();
  }
  replace.onclick = () => prepare(true);
  all.onclick = () => prepare(false);
  confirm.querySelector("[data-back]").onclick = () => { pending = null; update(); };
  confirm.querySelector("[data-apply]").onclick = () => {
    if (!pending) return;
    const outcome = commands.execute("find", pending);
    pending = null;
    if (outcome?.success) {
      search(page, outcome.result.message + ". ");
    } else {
      status.textContent = outcome?.message || "Refresh the search and try again.";
      result = active = null;
      list.replaceChildren();
      update();
    }
  };
  return () => {
    const hasSelection = app.clipboard_info().selected > 0;
    f.scope.options[1].disabled = !hasSelection;
    f.scope.value = hasSelection ? "selection" : "space";
    dialog.showModal();
    f.needle.select();
    search();
  };
}
