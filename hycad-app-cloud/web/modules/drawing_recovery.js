import { downloadDxf } from "./drawing_save.js";

const PREFERENCE = "hycad-local-recovery";
const DELAY = 3000;
const MAX_DELAY = 20000;
const uniqueId = () => Array.from(crypto.getRandomValues(new Uint32Array(4)), n => n.toString(16)).join("-");

// Blob data is loaded only on request. A single read/write transaction
// replaces the previous snapshot, so a quota error leaves it intact.
function localStore() {
  let opening;
  function database() {
    return opening ??= new Promise((resolve, reject) => {
      const request = indexedDB.open("hycad-drawing-recovery", 1);
      request.onupgradeneeded = () => {
        request.result.createObjectStore("drafts", { keyPath: "id" });
      };
      request.onsuccess = () => {
        const db = request.result;
        db.onversionchange = () => { db.close(); opening = null; };
        resolve(db);
      };
      request.onerror = () => reject(request.error);
      request.onblocked = () => reject(new Error("Another window is updating local storage."));
    }).catch(error => { opening = null; throw error; });
  }
  async function transaction(mode, operation) {
    const db = await database();
    return new Promise((resolve, reject) => {
      const tx = db.transaction("drafts", mode);
      const request = operation(tx.objectStore("drafts"));
      tx.oncomplete = () => resolve(request.result);
      tx.onabort = () => reject(tx.error ?? new Error("Draft transaction aborted."));
    });
  }
  return {
    list: () => transaction("readonly", drafts => drafts.getAll()),
    put: draft => transaction("readwrite", drafts => drafts.put(draft)),
    remove: ({id, token}) => transaction("readwrite", drafts => {
      const current = drafts.get(id);
      current.onsuccess = () => {
        // A copy may have been recovered in a different window. A save or
        // delete there must never remove a newer version from its author.
        if (current.result?.token === token) drafts.delete(id);
      };
      return current;
    }),
  };
}

export function recoveredName(name) {
  return name.replace(/(?: - recovered)?\.(?:dwg|dxf)$/i, "") + " - recovered.dxf";
}

export function createRecovery({ app, active, open, busy, notify }) {
  const store = localStore();
  const dialog = document.getElementById("drawing-recovery");
  const button = document.getElementById("recovery-button");
  const toggle = document.getElementById("recovery-enabled");
  const list = document.getElementById("recovery-list");
  const status = document.getElementById("recovery-status");
  const backup = document.getElementById("recovery-now");
  let timer, pending, updatedAt = 0, refreshId = 0;
  let writes = Promise.resolve();
  try { toggle.checked = localStorage.getItem(PREFERENCE) !== "off"; } catch { /* Session preference only. */ }

  function error(reason) {
    const message = reason?.name === "QuotaExceededError"
      ? "Local storage is full. Save the DXF to a file."
      : "Local recovery unavailable. Save the DXF to a file.";
    button.classList.add("storage-error");
    status.textContent = button.title = message;
    console.warn("[RECOVERY]", reason);
    if (!dialog.open) notify(message);
  }

  function render(entries) {
    const count = entries.length;
    button.querySelector("span").textContent = count ? String(count) : "";
    button.title = count ? `${count} local recovery copies` : "Drawing recovery";
    if (!dialog.open) return;
    backup.disabled = !active()?.dirty || !!app.block_edit();
    list.replaceChildren();
    if (!count) {
      status.textContent = "No recovery copies on this device.";
      return;
    }
    status.textContent = "Open a copy to inspect it before saving.";
    for (const entry of entries.sort((a,b) => b.time - a.time)) {
      const row = document.createElement("li");
      const details = document.createElement("div");
      const title = document.createElement("strong");
      const meta = document.createElement("small");
      title.textContent = entry.name;
      meta.textContent = new Date(entry.time).toLocaleString() +
        " · " + Math.ceil(entry.file.size / 1024).toLocaleString() + " KiB · DXF";
      details.append(title, meta);
      row.append(details);
      const action = (label, callback) => {
        const control = document.createElement("button");
        control.className = label === "Open copy" ? "btn primary" : "btn";
        control.textContent = label;
        control.type = "button";
        control.addEventListener("click", callback);
        row.append(control);
      };
      action("Open copy", () => {
        if (busy()) return;
        dialog.close();
        open(recoveredName(entry.name), async () => new Uint8Array(await entry.file.arrayBuffer()),
          { recoveredFrom: { id: entry.id, token: entry.token } });
      });
      action("Download", () => downloadDxf(entry.file, recoveredName(entry.name)));
      action("Remove", () => {
        if (window.confirm(`Remove the local recovery copy of “${entry.name}”?`)) remove(entry);
      });
      list.append(row);
    }
  }

  async function refresh() {
    const id = ++refreshId;
    try {
      const entries = await store.list();
      if (id === refreshId) render(entries);
    } catch (reason) {
      if (id === refreshId) error(reason);
    }
  }

  function enqueue(action) {
    writes = writes.then(action).then(() => {
      button.classList.remove("storage-error");
      void refresh();
    }).catch(error);
  }
  function remove(entry) {
    if (entry) enqueue(() => store.remove(entry));
  }
  function cancelTimer() {
    clearTimeout(timer);
    pending = undefined;
    updatedAt = 0;
  }
  function discard(tab) {
    if (pending === tab) cancelTimer();
    remove(tab.draft);
    tab.draft = undefined;
    tab.trackedRevision = undefined;
  }
  function flush(tab = pending, manual = false) {
    if (!tab || tab !== active() || (!manual && pending !== tab)) return;
    cancelTimer();
    if (!tab.dirty || (!toggle.checked && !manual)) return;
    try {
      const bytes = app.recovery_bytes();
      if (!bytes) {
        if (manual) status.textContent = "Finish the current edit to create a recovery copy.";
        return;
      }
      const id = tab.draft?.id ?? uniqueId();
      const token = uniqueId();
      const entry = { id, token, name: tab.saveName ?? tab.name, time: Date.now(),
        file: new Blob([bytes], { type: "application/dxf" }) };
      tab.draft = { id, token };
      enqueue(async () => {
        await store.put(entry);
        if (dialog.open) status.textContent = "Local copy updated.";
      });
    } catch (reason) { error(reason); }
  }

  // Capture on the active tab only. Frequent edits cannot starve the timer.
  function track(tab) {
    if (!tab.dirty) {
      discard(tab);
      return;
    }
    if (!toggle.checked || app.block_edit()) return;
    const revision = app.drawing_revision();
    if (tab.trackedRevision === revision || (tab.recoveredFrom && revision === 0n)) return;
    tab.trackedRevision = revision;
    clearTimeout(timer);
    pending = tab;
    updatedAt ||= Date.now();
    timer = setTimeout(() => flush(tab), Math.max(0, Math.min(DELAY, updatedAt + MAX_DELAY - Date.now())));
  }

  function show() {
    if (busy() || dialog.open) return;
    dialog.showModal();
    void refresh();
  }
  button.addEventListener("click", show);
  backup.addEventListener("click", () => flush(active(), true));
  toggle.addEventListener("change", () => {
    try { localStorage.setItem(PREFERENCE, toggle.checked ? "on" : "off"); }
    catch { status.textContent = "Preference applies only in this window."; }
    cancelTimer();
    if (toggle.checked) {
      active().trackedRevision = undefined;
      track(active());
    }
  });
  window.addEventListener("pagehide", () => flush());
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) flush();
    else void refresh();
  });
  void refresh();
  return {
    track, flush, show, discard,
    saved(tab) {
      discard(tab);
      remove(tab.recoveredFrom);
      tab.recoveredFrom = null;
    },
  };
}
