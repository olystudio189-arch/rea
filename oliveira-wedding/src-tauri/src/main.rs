#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use base64::Engine;
use std::path::Path;

#[tauri::command]
fn scan_folder(dir: String) -> Result<Vec<ow_core::PhotoInfo>, String> {
    ow_core::scan_folder(Path::new(&dir)).map_err(|e| e.to_string())
}

/// Devolve o JPEG embutido como data URL (MVP; depois trocar por cache em disco + protocolo próprio).
#[tauri::command]
fn thumbnail(path: String) -> Result<String, String> {
    let jpg = ow_core::extract_preview_jpeg(Path::new(&path))?;
    Ok(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(jpg)))
}

#[tauri::command]
fn save_decision(path: String, rating: Option<u8>, label: Option<String>, pick: Option<i8>) -> Result<(), String> {
    ow_core::xmp::write_decision(Path::new(&path), &ow_core::xmp::Decision { rating, label, pick }).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![scan_folder, thumbnail, save_decision])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar");
}
