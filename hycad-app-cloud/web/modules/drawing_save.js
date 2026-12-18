// Ask for the destination inside the click/keystroke. Serializing a large
// drawing first can exhaust a browser's transient user activation.
export async function saveDxf({ invoke, filename, serialize, download }) {
  if (invoke) {
    const path = await invoke("plugin:dialog|save", { options: {
      defaultPath: filename,
      filters: [{ name: "DXF drawing", extensions: ["dxf"] }],
    } });
    if (!path) return null;
    if (!/\.dxf$/i.test(path)) throw new Error("Choose a .dxf file to save the drawing.");
    await invoke("plugin:fs|write_file", serialize(), {
      headers: { path: encodeURIComponent(path), options: JSON.stringify({ create: true }) },
    });
    return { name: path.split(/[\\/]/).pop(), written: true };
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
