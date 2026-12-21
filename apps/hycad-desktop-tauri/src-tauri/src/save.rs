use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{
    State,
    ipc::{InvokeBody, Request},
};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
pub struct Destination(Mutex<(u32, Option<PathBuf>)>);

impl Destination {
    fn take(&self, id: u32) -> Result<PathBuf, String> {
        let mut target = self.0.lock().map_err(|e| e.to_string())?;
        if id == target.0
            && let Some(path) = target.1.take()
        {
            return Ok(path);
        }
        Err("Invalid or expired save destination".into())
    }
}

// Only the native dialog can grant a destination. JS gets its basename and a single-use key.
#[tauri::command]
pub async fn choose_dxf(
    app: tauri::AppHandle,
    target: State<'_, Destination>,
    filename: String,
) -> Result<Option<(u32, String)>, String> {
    let name = Path::new(&filename)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("drawing.dxf")
        .to_owned();
    let selected = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_file_name(name)
            .add_filter("DXF drawing", &["dxf"])
            .blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(selected) = selected else {
        return Ok(None);
    };
    let path = selected.into_path().map_err(|e| e.to_string())?;
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("dxf"))
    {
        return Err("Choose a .dxf file.".into());
    }
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let mut slot = target.0.lock().map_err(|e| e.to_string())?;
    slot.0 = slot.0.wrapping_add(1);
    slot.1 = Some(path);
    Ok(Some((slot.0, name)))
}

#[tauri::command]
pub fn release_dxf(target: State<'_, Destination>, id: u32) {
    let _ = target.take(id);
}

#[tauri::command]
pub async fn write_dxf(target: State<'_, Destination>, request: Request<'_>) -> Result<(), String> {
    let id = request
        .headers()
        .get("x-dxf-ticket")
        .and_then(|v| v.to_str().ok()?.parse().ok())
        .ok_or("Missing save destination")?;
    let path = target.take(id)?;
    let InvokeBody::Raw(data) = request.body() else {
        return Err("Expected DXF bytes".into());
    };
    if data.is_empty() {
        return Err("Empty DXF".into());
    }
    let bytes = data.clone();
    tauri::async_runtime::spawn_blocking(move || replace(&path, &bytes[..]))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

fn replace(path: &Path, mut source: impl io::Read) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    io::copy(&mut source, &mut file)?;
    file.flush()?;
    if let Ok(meta) = path.symlink_metadata()
        && meta.is_file()
    {
        file.as_file().set_permissions(meta.permissions())?;
    }
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    #[cfg(unix)]
    std::fs::File::open(dir)?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Read};
    #[test]
    fn atomic_save_and_cleanup() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("write interrupted"))
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("图纸.dxf");
        fs::write(&path, b"before").unwrap();
        assert!(replace(&path, (&b"partial"[..]).chain(Broken)).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"before");
        replace(&path, &b"after"[..]).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"after");
        assert!(replace(dir.path(), &b"no"[..]).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
