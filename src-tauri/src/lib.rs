mod app;
mod commands;
pub mod config;
mod server;
pub mod source;
pub mod state;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    app::run();
}
