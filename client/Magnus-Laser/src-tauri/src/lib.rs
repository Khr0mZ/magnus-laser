use magnus_laser_server::{HostInfo, HostState, HostStatus};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(HostState::default())
        .invoke_handler(tauri::generate_handler![
            commands::start_host,
            commands::stop_host,
            commands::host_status,
            commands::kick_player
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Tauri application")
        .run(|app_handle, event| {
            if matches!(event, tauri::RunEvent::ExitRequested { .. }) {
                let state = app_handle.state::<HostState>();
                tauri::async_runtime::block_on(state.stop());
            }
        });
}

mod commands {
    use super::*;

    #[tauri::command]
    pub async fn start_host(state: tauri::State<'_, HostState>) -> Result<HostInfo, String> {
        state.start().await.map_err(|err| err.to_string())
    }

    #[tauri::command]
    pub async fn stop_host(state: tauri::State<'_, HostState>) -> Result<(), String> {
        state.stop().await;
        Ok(())
    }

    #[tauri::command]
    pub async fn host_status(state: tauri::State<'_, HostState>) -> Result<HostStatus, String> {
        Ok(state.status().await)
    }

    #[tauri::command]
    pub async fn kick_player(
        peer_id: String,
        state: tauri::State<'_, HostState>,
    ) -> Result<(), String> {
        state
            .kick_player(&peer_id)
            .await
            .map_err(|err| err.to_string())
    }
}
