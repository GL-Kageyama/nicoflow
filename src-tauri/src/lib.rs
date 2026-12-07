mod commands;
mod config;
mod server;
mod state;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let (config, warnings) = config::load();
            let preferred = config.server.port;
            let (listener, port) = tauri::async_runtime::block_on(server::bind_port(preferred))?;
            let state = state::AppState::with_config_path(config, port, config::path());
            state.startup_warnings.lock().extend(warnings);
            app.manage(state.clone());
            tauri::async_runtime::spawn(async move {
                if let Err(error) = server::serve(state, listener).await {
                    tracing::error!(%error, "local server stopped");
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::get_status,
            commands::set_config,
            commands::send_test,
            commands::clear,
            commands::set_paused,
            commands::obs_manual_url,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run NicoFlow");
}
