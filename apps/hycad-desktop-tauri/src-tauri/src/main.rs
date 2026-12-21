#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod save;

fn main() {
    tauri::Builder::default()
        .manage(save::Destination::default())
        .invoke_handler(tauri::generate_handler![
            save::choose_dxf,
            save::write_dxf,
            save::release_dxf
        ])
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .run(tauri::generate_context!())
        .expect("error while running HyCAD desktop shell");
}
