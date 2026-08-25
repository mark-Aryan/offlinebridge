mod network;
mod server;

use serde::Serialize;
use server::ServerState;
use std::sync::Mutex;
use tauri::{Emitter, Manager};
use tauri_plugin_shell::ShellExt;

#[derive(Serialize, Clone)]
pub struct ConnectionInfo {
    ip: String,
    port: u16,
    url: String,
}

/// Holds the connection info once the background server finishes binding,
/// plus the resolved upload directory so the "open folder" command can
/// reach it without re-deriving the path.
struct AppState {
    connection: Mutex<Option<ConnectionInfo>>,
    upload_dir: std::path::PathBuf,
}

#[tauri::command]
async fn get_connection_info(state: tauri::State<'_, AppState>) -> Result<ConnectionInfo, String> {
    state
        .connection
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Server has not finished starting yet".to_string())
}

#[tauri::command]
async fn open_upload_folder(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let path = state.upload_dir.to_string_lossy().to_string();
    app.shell()
        .open(path, None)
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let upload_dir = dirs::download_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("."))
                .join("OfflineBridge");
            std::fs::create_dir_all(&upload_dir)?;

            app.manage(AppState {
                connection: Mutex::new(None),
                upload_dir: upload_dir.clone(),
            });

            let handle = app.handle().clone();

            tauri::async_runtime::spawn(async move {
                let ip = network::get_local_ipv4().unwrap_or_else(|| "127.0.0.1".to_string());

                let state = ServerState {
                    share_dir: upload_dir.clone(),
                    upload_dir,
                    app_handle: handle.clone(),
                };

                let port = server::start_server(state).await;
                let info = ConnectionInfo {
                    ip: ip.clone(),
                    port,
                    url: format!("http://{ip}:{port}"),
                };

                if let Some(app_state) = handle.try_state::<AppState>() {
                    app_state.connection.lock().unwrap().replace(info.clone());
                }
                let _ = handle.emit("server-ready", info);
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_connection_info, open_upload_folder])
        .run(tauri::generate_context!())
        .expect("error while running OfflineBridge");
}
