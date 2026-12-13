use std::sync::atomic::Ordering;
use std::sync::Arc;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::output::Output;
use crate::state::{AppState, Event};
use crate::studio::{ObsConnectionPhase, StudioSnapshot};
use crate::update::{self, RuntimeUpdateConfig};

const MAIN_WINDOW: &str = "main";
const TRAY_ID: &str = "nicoflow-tray";
const HOTKEY: &str = "CommandOrControl+Shift+P";

pub fn run() {
    let updater_config = match update::runtime_config() {
        Ok(config) => config,
        Err(error) => {
            tracing::warn!(%error, "automatic update configuration is disabled");
            None
        }
    };

    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(
            |app, _arguments, _working_directory| {
                show_main_window(app);
            },
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_pause(app);
                    }
                })
                .build(),
        );

    if let Some(config) = &updater_config {
        builder = builder.plugin(
            tauri_plugin_updater::Builder::new()
                .pubkey(config.pubkey.clone())
                .build(),
        );
    }

    let app = builder
        .manage(update::PendingUpdate::default())
        .setup(move |app| setup(app, updater_config))
        .invoke_handler(tauri::generate_handler![
            crate::commands::get_snapshot,
            crate::commands::get_status,
            crate::commands::run_diagnostics,
            crate::commands::connect,
            crate::commands::disconnect,
            crate::commands::set_config,
            crate::commands::send_test,
            crate::commands::clear,
            crate::commands::set_paused,
            crate::commands::obs_manual_url,
            crate::commands::obs_setup,
            crate::commands::studio_get_snapshot,
            crate::commands::studio_prepare,
            crate::commands::studio_show_obs,
            crate::commands::studio_start_stream,
            crate::commands::studio_stop_stream,
            crate::commands::studio_video_accept_terms,
            crate::commands::studio_video_enable,
            crate::commands::studio_video_list_base_scenes,
            crate::commands::studio_video_set_purpose,
            crate::commands::studio_video_list_targets,
            crate::commands::studio_video_select_target,
            crate::commands::studio_video_confirm_obs_target,
            crate::commands::studio_video_clear_role,
            crate::commands::studio_video_set_overlay_preset,
            crate::commands::studio_video_prepare,
            crate::commands::studio_video_preview,
            crate::commands::studio_video_set_microphone_muted,
            crate::commands::studio_create_managed_slot,
            crate::commands::studio_bind_image_source,
            crate::commands::studio_import_image,
            crate::commands::studio_apply_image,
            crate::commands::studio_restore_image,
            crate::commands::studio_set_image_fit,
            crate::commands::studio_image_data_url,
            crate::commands::open_logs,
            crate::update::get_update_notice,
            crate::update::install_update,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to build NicoFlow");

    app.run(|app_handle, event| match event {
        RunEvent::Exit => {
            if let Some(state) = app_handle.try_state::<Arc<AppState>>() {
                if let Err(error) = state.studio.shutdown_owned_obs() {
                    tracing::warn!(
                        code = error.code(),
                        "failed to stop the OBS process started by NicoFlow"
                    );
                }
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main_window(app_handle),
        _ => {}
    });
}

fn setup(
    app: &mut App,
    updater_config: Option<RuntimeUpdateConfig>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut config, mut warnings, read_only) = crate::config::load();
    if read_only {
        return Err(
            std::io::Error::new(std::io::ErrorKind::InvalidData, warnings.join("\n")).into(),
        );
    }
    let preferred = config.server.port;
    let (listener, port) = tauri::async_runtime::block_on(crate::server::bind_port(preferred))?;
    if port != preferred {
        config.server.port = port;
        if let Err(error) = crate::config::save(&config) {
            warnings.push(format!(
                "使用中のポートを設定へ保存できませんでした: {error}"
            ));
        }
    }
    let state = AppState::with_config_path(config, port, crate::config::path());
    state.startup_warnings.lock().extend(warnings);
    app.manage(state.clone());
    let auto_connect = state.config().app.auto_connect;
    let auto_obs_setup = state.config().obs.auto_setup;
    let studio_enabled = state.config().studio.enabled;
    let studio_events = state.studio.subscribe();
    let studio_handle = app.handle().clone();
    let studio_state = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut events = studio_events;
        let mut overlay_sync = StudioOverlaySync::new(auto_obs_setup);
        while let Ok(event) = events.recv().await {
            let sync_overlay = overlay_sync.observe(&event.snapshot);
            let overlay_scene = overlay_scene_for(&event.snapshot);
            let _ = studio_handle.emit("studio://state", event);
            if sync_overlay {
                let obs = studio_state.obs.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = obs.ensure_in_scene(overlay_scene).await {
                        tracing::info!(%error, "OBS overlay source synchronization failed");
                    }
                });
            }
        }
    });
    if studio_enabled {
        let studio = state.studio.clone();
        let update_state = state.clone();
        let update_app = app.handle().clone();
        tauri::async_runtime::spawn(async move {
            match studio.prepare().await {
                Ok(_) => {}
                Err(error) => {
                    tracing::info!(
                        code = error.code(),
                        message = error.safe_message(),
                        "OBS Hidden Studio automatic preparation failed"
                    );
                }
            }
            update::spawn_startup_check(update_app, update_state, updater_config);
        });
    } else {
        update::spawn_startup_check(app.handle().clone(), state.clone(), updater_config);
    }
    let last_url = state.last_url.lock().clone();
    let auto_state = state.clone();
    let server_state = state.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = crate::server::serve(server_state, listener).await {
            tracing::error!(%error, "local server stopped");
        }
    });
    if auto_obs_setup && !studio_enabled {
        let obs = state.obs.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = obs.ensure().await {
                tracing::info!(%error, "OBS automatic setup was not available");
            }
        });
    }
    if auto_connect && !last_url.is_empty() {
        tauri::async_runtime::spawn(async move {
            if let Err(error) = crate::source::connect_url(&auto_state, &last_url) {
                tracing::warn!(%error, "automatic source connection failed");
            }
        });
    }

    build_tray(app)?;
    if let Err(error) = app.global_shortcut().register(HOTKEY) {
        tracing::warn!(%error, "global pause shortcut could not be registered");
    }
    Ok(())
}

#[derive(Debug)]
struct StudioOverlaySync {
    enabled: bool,
    ready: bool,
}

impl StudioOverlaySync {
    fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ready: false,
        }
    }

    fn observe(&mut self, snapshot: &StudioSnapshot) -> bool {
        let ready = snapshot.enabled && snapshot.obs.phase == ObsConnectionPhase::Ready;
        let should_sync = self.enabled && ready && !self.ready;
        self.ready = ready;
        should_sync
    }
}

fn build_tray(app: &mut App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "表示", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "一時停止", true, None::<&str>)?;
    let clear = MenuItem::with_id(app, "clear", "クリア", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "終了", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show, &pause, &clear, &separator, &quit])?;

    let pause_for_menu = pause.clone();
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("NicoFlow")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "show" => show_main_window(app),
            "pause" => {
                let paused = toggle_pause(app);
                let _ = pause_for_menu.set_text(if paused { "再開" } else { "一時停止" });
            }
            "clear" => clear_comments(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn overlay_scene_for(snapshot: &StudioSnapshot) -> Option<String> {
    if !snapshot.config.video.enabled {
        return None;
    }
    snapshot
        .video
        .composition
        .wrapper_scene
        .as_ref()
        .or(snapshot.config.video.wrapper_scene.as_ref())
        .map(|scene| scene.name.clone())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn toggle_pause(app: &AppHandle) -> bool {
    let Some(state) = app.try_state::<Arc<AppState>>() else {
        return false;
    };
    let paused = !state.paused.load(Ordering::Relaxed);
    state.paused.store(paused, Ordering::Relaxed);
    let _ = app.emit("pause", paused);
    paused
}

fn clear_comments(app: &AppHandle) {
    if let Some(state) = app.try_state::<Arc<AppState>>() {
        let _ = state.hub.send(Event::Clear);
    }
    let _ = app.emit("clear", ());
}

#[cfg(test)]
mod tests {
    use crate::config::Config;

    use super::*;

    fn snapshot(enabled: bool, phase: ObsConnectionPhase) -> StudioSnapshot {
        let mut snapshot = StudioSnapshot::disabled(Config::default().studio);
        snapshot.enabled = enabled;
        snapshot.obs.phase = phase;
        snapshot
    }

    #[test]
    fn overlay_source_syncs_once_each_time_studio_becomes_ready() {
        let mut sync = StudioOverlaySync::new(true);

        assert!(!sync.observe(&snapshot(true, ObsConnectionPhase::Connecting)));
        assert!(sync.observe(&snapshot(true, ObsConnectionPhase::Ready)));
        assert!(!sync.observe(&snapshot(true, ObsConnectionPhase::Ready)));
        assert!(!sync.observe(&snapshot(true, ObsConnectionPhase::Reconnecting)));
        assert!(sync.observe(&snapshot(true, ObsConnectionPhase::Ready)));
    }

    #[test]
    fn overlay_source_sync_is_skipped_when_automatic_setup_is_disabled() {
        let mut sync = StudioOverlaySync::new(false);

        assert!(!sync.observe(&snapshot(true, ObsConnectionPhase::Ready)));
        assert!(!sync.observe(&snapshot(true, ObsConnectionPhase::Connecting)));
        assert!(!sync.observe(&snapshot(true, ObsConnectionPhase::Ready)));
    }

    #[test]
    fn disabled_studio_does_not_sync_overlay_source() {
        let mut sync = StudioOverlaySync::new(true);

        assert!(!sync.observe(&snapshot(false, ObsConnectionPhase::Ready)));
    }

    #[test]
    fn prepared_video_limits_overlay_sync_to_the_wrapper_scene() {
        let mut snapshot = snapshot(true, ObsConnectionPhase::Ready);
        snapshot.config.video.enabled = true;
        snapshot.config.video.wrapper_scene = Some(crate::config::ObsSceneRef {
            uuid: "wrapper".into(),
            name: "NicoFlow Studio - TEST".into(),
        });
        snapshot.video.composition.prepared = true;
        snapshot.video.composition.wrapper_scene = Some(crate::config::ObsSceneRef {
            uuid: "wrapper".into(),
            name: "NicoFlow Studio - TEST".into(),
        });

        assert_eq!(
            overlay_scene_for(&snapshot).as_deref(),
            Some("NicoFlow Studio - TEST")
        );

        snapshot.video.composition.prepared = false;
        assert_eq!(
            overlay_scene_for(&snapshot).as_deref(),
            Some("NicoFlow Studio - TEST")
        );
        snapshot.config.video.enabled = false;
        assert_eq!(overlay_scene_for(&snapshot), None);
    }
}
