#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use base64::Engine;
use ow_core::{cull, xmp, Analysis};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

static GENERATION: AtomicU64 = AtomicU64::new(0);

fn data_url(jpg: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(jpg))
}

#[derive(Serialize)]
struct FileEntry { path: String, file_name: String }

/// Instantâneo: só lista os nomes. A análise vem depois, em segundo plano.
#[tauri::command]
async fn list_folder(dir: String) -> Result<Vec<FileEntry>, String> {
    Ok(ow_core::list_arw(Path::new(&dir))
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|p| FileEntry { file_name: p.file_name().unwrap_or_default().to_string_lossy().into(), path: p.to_string_lossy().into() })
        .collect())
}

#[derive(Serialize, Clone)]
struct PhotoReady {
    analysis: Analysis,
    thumb: String,
    decision: Option<DecisionDto>,
}
#[derive(Serialize, Deserialize, Clone, Default)]
struct DecisionDto { rating: Option<u8>, label: Option<String>, pick: Option<i8> }

#[derive(Serialize, Clone)]
struct Progress { done: usize, total: usize }

/// Analisa em paralelo (usa quase todos os núcleos) e emite cada foto assim que fica pronta.
#[tauri::command]
fn start_analysis(app: AppHandle, paths: Vec<String>) {
    let gen = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let cache: PathBuf = app.path().app_cache_dir().unwrap_or_else(|_| std::env::temp_dir()).join("thumbs");
    std::thread::spawn(move || {
        let total = paths.len();
        let done = Arc::new(AtomicUsize::new(0));
        let threads = std::thread::available_parallelism().map(|n| n.get().saturating_sub(1).max(1)).unwrap_or(2);
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        pool.install(|| {
            paths.par_iter().for_each(|p| {
                if GENERATION.load(Ordering::SeqCst) != gen { return; }
                let path = Path::new(p);
                match ow_core::analyze(path, &cache) {
                    Ok((analysis, jpg)) => {
                        let decision = xmp::read_decision(path).map(|d| DecisionDto { rating: d.rating, label: d.label, pick: d.pick });
                        let _ = app.emit("photo", PhotoReady { analysis, thumb: data_url(&jpg), decision });
                    }
                    Err(e) => { let _ = app.emit("photo-error", format!("{p}: {e}")); }
                }
                let n = done.fetch_add(1, Ordering::SeqCst) + 1;
                if n % 4 == 0 || n == total { let _ = app.emit("progress", Progress { done: n, total }); }
            });
        });
    });
}

/// Preview grande para a visualização individual (JPEG embutido).
#[tauri::command]
async fn preview(path: String) -> Result<String, String> {
    ow_core::extract_preview_jpeg(Path::new(&path)).map(|j| data_url(&j))
}

#[tauri::command]
async fn run_culling(items: Vec<cull::CullInput>) -> Vec<cull::CullResult> {
    cull::run(&items, &cull::Params::default())
}

#[derive(Deserialize)]
struct SaveItem { path: String, rating: Option<u8>, label: Option<String>, pick: Option<i8> }

#[tauri::command]
async fn save_decisions(items: Vec<SaveItem>) -> Result<usize, String> {
    let mut n = 0;
    for i in items {
        xmp::write_decision(Path::new(&i.path), &xmp::Decision { rating: i.rating, label: i.label, pick: i.pick }).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![list_folder, start_analysis, preview, run_culling, save_decisions])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar");
}
