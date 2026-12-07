mod app;
mod commands;
pub mod config;
pub mod doctor;
pub mod output;
pub mod pipeline;
mod server;
pub mod source;
pub mod state;
mod update;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    app::run();
}
