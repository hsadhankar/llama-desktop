#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

mod config;
mod external;
mod models;
mod runtime;
mod server;
mod tray;

#[cfg(test)]
mod testutil;

#[tokio::main]
async fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let state = Arc::new(server::ServerState::default());
            app.manage(state.clone());

            // autostart: launch the server for the configured profile, if any
            let settings = config::load_settings();
            if let Some(profile) = settings
                .profiles
                .iter()
                .find(|p| p.name == settings.autostart_profile)
                .cloned()
            {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = server::start(handle.clone(), state, profile).await {
                        // surface the failure in the Server page's log panel
                        let _ = handle.emit(
                            "server-log",
                            format!("[llama-desktop] autostart failed: {e}"),
                        );
                    }
                });
            }
            // system tray: show/hide window, quit app
            let tray_built = tray::setup(app).is_ok();

            // closing the window minimizes to tray (only when tray is up,
            // otherwise there would be no way to get the window back)
            if tray_built {
                if let Some(win) = app.get_webview_window("main") {
                    win.clone().on_window_event(move |event| {
                        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                            api.prevent_close();
                            let _ = win.hide();
                        }
                    });
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // settings
            get_settings,
            save_settings,
            pick_file,
            // server
            start_server,
            stop_server,
            get_status,
            get_log_tail,
            detect_servers,
            get_server_details,
            // models
            search_hf,
            list_hf_files,
            download_model,
            list_local_models,
            delete_model,
            // runtime
            get_latest_release,
            get_current_runtime,
            install_release,
            detect_gpu
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// --- settings ---

#[tauri::command]
fn get_settings() -> config::Settings {
    config::load_settings()
}

#[tauri::command]
fn save_settings(settings: config::Settings) -> Result<(), String> {
    config::save_settings(&settings)
}

#[tauri::command]
async fn pick_file(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_file(move |result| {
        let _ = tx.send(result);
    });
    let path = rx.await.map_err(|e| e.to_string())?;
    Ok(match path {
        Some(p) => Some(p.into_path().map_err(|e| e.to_string())?.to_string_lossy().to_string()),
        None => None,
    })
}

// --- server ---

#[tauri::command]
async fn start_server(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<server::ServerState>>,
    profile: server::Profile,
) -> Result<(), String> {
    server::start(app, state.inner().clone(), profile).await
}

#[tauri::command]
fn stop_server(state: tauri::State<'_, Arc<server::ServerState>>) -> Result<(), String> {
    server::stop(state.inner().clone())
}

#[tauri::command]
fn get_status(state: tauri::State<'_, Arc<server::ServerState>>) -> server::ServerStatus {
    server::status(state.inner().clone())
}

#[tauri::command]
fn get_log_tail(state: tauri::State<'_, Arc<server::ServerState>>, lines: usize) -> Vec<String> {
    server::log_tail(state.inner().clone(), lines)
}

#[tauri::command]
async fn detect_servers() -> Vec<external::DetectedServer> {
    external::detect().await
}

#[tauri::command]
async fn get_server_details(port: u16) -> Result<external::ServerDetails, String> {
    external::details(port).await
}

// --- models ---

#[tauri::command]
async fn search_hf(query: String) -> Result<Vec<models::HfModel>, String> {
    models::search(&query).await
}

#[tauri::command]
async fn list_hf_files(repo_id: String) -> Result<Vec<models::HfFile>, String> {
    models::list_files(&repo_id).await
}

#[tauri::command]
async fn download_model(
    app: tauri::AppHandle,
    repo_id: String,
    file: String,
) -> Result<String, String> {
    let path = models::download(app, &repo_id, &file).await?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
fn list_local_models() -> Result<Vec<models::LocalModel>, String> {
    models::list_local()
}

#[tauri::command]
fn delete_model(path: String) -> Result<(), String> {
    models::delete_local(&path)
}

// --- runtime ---

#[tauri::command]
async fn get_latest_release() -> Result<runtime::ReleaseInfo, String> {
    runtime::latest_release().await
}

#[tauri::command]
fn get_current_runtime() -> runtime::CurrentRuntime {
    runtime::current_runtime()
}

#[tauri::command]
async fn install_release(
    app: tauri::AppHandle,
    tag: String,
    backend: Option<String>,
) -> Result<(), String> {
    runtime::install_release(app, &tag, backend.as_deref()).await
}

#[tauri::command]
fn detect_gpu() -> runtime::GpuInfo {
    runtime::detect_gpu()
}