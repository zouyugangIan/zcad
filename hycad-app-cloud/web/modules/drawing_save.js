// Ask for the destination inside the click/keystroke. Serializing a large
// drawing first can exhaust a browser's transient user activation.
export async function saveDxf({ invoke, filename, serialize, download }) {
  if (invoke) {
    const target = await invoke("choose_dxf", { filename });
    if (!target) return null;
    const [id, name] = target;
    const headers = { "x-dxf-ticket": String(id) };
    try {
      await invoke("write_dxf", serialize(), { headers });
    } finally {
      await invoke("release_dxf", { id });
    }
    return { name, written: true };
  }
  if (typeof window.showSaveFilePicker !== "function") {
    await download();
    return { name: filename, written: false };
  }
  const handle = await window.showSaveFilePicker({
    id: "hycad-dxf", suggestedName: filename,
    types: [{ description: "DXF drawing", accept: { "application/dxf": [".dxf"] } }],
    excludeAcceptAllOption: true,
  });
  if (!handle) return null;
  if (!/\.dxf$/i.test(handle.name)) throw new Error("Choose a .dxf file to save the drawing.");
  const bytes = serialize();
  const stream = await handle.createWritable();
  try {
    await stream.write(bytes);
    await stream.close();
  } catch (error) {
    await stream.abort().catch(() => {});
    throw error;
  }
  return { name: handle.name, written: true };
}

export function downloadDxf(bytes, filename) {
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/dxf" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  try { link.click(); } finally { setTimeout(() => URL.revokeObjectURL(url), 30000); }
}

export function resolveBlockEdit(app, edit) {
  const dialog = document.getElementById("save-block");
  const [command, name] = edit;
  dialog.querySelector("strong").textContent = name;
  dialog.returnValue = "cancel";
  return new Promise((resolve, reject) => {
    dialog.addEventListener("close", () => {
      const choice = dialog.returnValue;
      if (choice !== "commit" && choice !== "discard") return resolve(false);
      try {
        const save = choice === "commit";
        const result = app.execute_command(command, { save });
        if (!result.success) throw new Error(result.message || "Block is still open.");
        resolve(window.confirm((save ? "Block committed to the drawing." : "Block edits discarded.") +
          " The file has not been written. Continue with the full drawing?"));
      } catch (error) { reject(error); }
    }, { once: true });
    dialog.showModal();
  });
}
