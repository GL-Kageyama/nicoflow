use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde_json::Value;
use tauri::Emitter;
use tauri::State;

use crate::config::{
    self, CameraOverlayPreset, Config, FieldError, ImageFit, VideoPurpose, VideoSourceRole,
};
use crate::doctor::{self, Check};
use crate::output::{obs::ObsState, EnsureResult, Output};
use crate::source;
use crate::state::{
    now_ms, AppState, Author, ChatComment, ConnStatus, Event, MessageKind, ObsSnapshot, Run,
    ServerStats, Snapshot,
};
use crate::studio::types::EngineError;
use crate::studio::{
    CaptureTargetOption, ImportedAsset, PreviewFrame, SceneOption, StudioSnapshot,
    VideoPrepareResult,
};

type StudioCommandError = Box<EngineError>;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusSnapshot {
    pub status: ConnStatus,
    pub stats: ServerStats,
    pub paused: bool,
    pub dropped_local: u64,
    pub display_delay_ms: u64,
}

pub async fn snapshot(state: &Arc<AppState>) -> Snapshot {
    let config = state.config();
    let obs_state = state.obs.state().await;
    let (obs_view, obs_message) = match obs_state {
        ObsState::Disconnected { .. } => (
            "disconnected",
            Some("OBS の自動設定を開始できます。".to_string()),
        ),
        ObsState::Authenticated => ("busy", Some("OBS のシーンを確認しています。".to_string())),
        ObsState::Ready { scene, .. } => (
            "ready",
            Some(format!("{} のソース: {}", scene, config.obs.source_name)),
        ),
        ObsState::Failed { reason } => (
            "manual",
            Some(format!(
                "OBS に自動で追加できませんでした。{}\nOBS 用 URL をコピーできます。",
                reason
            )),
        ),
    };
    Snapshot {
        config: (*config).clone(),
        status: state.current_status(),
        obs: ObsSnapshot {
            state: obs_view.into(),
            source_name: config.obs.source_name.clone(),
            message: obs_message,
        },
        last_url: state.last_url.lock().clone(),
        paused: state.paused.load(Ordering::Relaxed),
        preview_url: state.preview_url(),
        warnings: state.startup_warnings.lock().clone(),
    }
}

pub fn status_snapshot(state: &Arc<AppState>) -> StatusSnapshot {
    let metrics = state.obs_client_metrics();
    StatusSnapshot {
        status: state.current_status(),
        stats: state.stats(),
        paused: state.paused.load(Ordering::Relaxed),
        dropped_local: metrics.dropped_local,
        display_delay_ms: metrics.display_delay_ms,
    }
}

pub async fn apply_config_patch(
    state: &Arc<AppState>,
    patch: &Value,
) -> Result<Config, Vec<FieldError>> {
    let next = {
        let _config_guard = state.config_write_lock.lock();
        let previous = state.config();
        let next = config::merge_patch(&previous, patch)?;
        if previous.studio.enabled && !next.studio.enabled {
            state.studio.can_disable_studio().map_err(|error| {
                vec![FieldError {
                    path: "studio.enabled".into(),
                    message: error.code().into(),
                }]
            })?;
        }
        if previous.studio.video.enabled != next.studio.video.enabled {
            return Err(vec![FieldError {
                path: "studio.video.enabled".into(),
                message: "STUDIO_VIDEO_COMMAND_REQUIRED".into(),
            }]);
        }
        config::save_to(&state.config_path, &next).map_err(|error| {
            vec![FieldError {
                path: "config".into(),
                message: error.to_string(),
            }]
        })?;
        state.set_config(next.clone());
        next
    };
    let _ = state.hub.send(Event::Config {
        config: next.clone(),
    });
    Ok(next)
}

pub fn test_comment(text: &str) -> Option<ChatComment> {
    let text: String = text.trim().chars().take(200).collect();
    if text.is_empty() {
        return None;
    }
    Some(ChatComment {
        id: format!("test:{}", now_ms()),
        received_at: now_ms(),
        author: Author {
            id: "test:local".into(),
            name: "テスト".into(),
            name_color: None,
            is_owner: false,
            is_moderator: false,
            is_member: false,
            member_months: None,
        },
        runs: vec![Run::Text { text: text.clone() }],
        text,
        superchat: None,
        membership: None,
        kind: MessageKind::Text,
    })
}

#[tauri::command]
pub async fn get_snapshot(state: State<'_, Arc<AppState>>) -> Result<Snapshot, String> {
    Ok(snapshot(&state).await)
}

#[tauri::command]
pub async fn connect(state: State<'_, Arc<AppState>>, url: String) -> Result<(), String> {
    let url = url.trim();
    if url == "mock://demo" {
        source::start_mock(&state);
        return Ok(());
    }
    source::connect_url(&state, url).map_err(|error| error.user_message().into())
}

#[tauri::command]
pub async fn disconnect(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    source::stop(&state);
    let _ = state.hub.send(Event::Clear);
    Ok(())
}

#[tauri::command]
pub async fn get_status(state: State<'_, Arc<AppState>>) -> Result<StatusSnapshot, String> {
    Ok(status_snapshot(&state))
}

#[tauri::command]
pub async fn run_diagnostics(state: State<'_, Arc<AppState>>) -> Result<Vec<Check>, String> {
    Ok(doctor::run(&state).await)
}

#[tauri::command]
pub async fn set_config(
    state: State<'_, Arc<AppState>>,
    patch: Value,
) -> Result<Config, Vec<FieldError>> {
    apply_config_patch(&state, &patch).await
}

#[tauri::command]
pub async fn send_test(state: State<'_, Arc<AppState>>, text: String) -> Result<(), String> {
    let comment = test_comment(&text).ok_or_else(|| "コメントが空です".to_string())?;
    state.counters.received.fetch_add(1, Ordering::Relaxed);
    state.counters.sent.fetch_add(1, Ordering::Relaxed);
    let _ = state.hub.send(Event::Chat(comment));
    Ok(())
}

#[tauri::command]
pub async fn clear(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let _ = state.hub.send(Event::Clear);
    Ok(())
}

#[tauri::command]
pub async fn set_paused(state: State<'_, Arc<AppState>>, paused: bool) -> Result<(), String> {
    state.paused.store(paused, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub async fn obs_manual_url(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    Ok(state.overlay_url())
}

#[tauri::command]
pub async fn obs_setup(state: State<'_, Arc<AppState>>) -> Result<EnsureResult, String> {
    state
        .obs
        .ensure()
        .await
        .map_err(|error| format!("{}\n{}", error.user_message(), error.reason()))
}

fn studio_error(error: crate::studio::StudioError) -> StudioCommandError {
    Box::new(error.envelope())
}

#[tauri::command]
pub async fn studio_get_snapshot(
    state: State<'_, Arc<AppState>>,
) -> Result<StudioSnapshot, StudioCommandError> {
    Ok(state.studio.snapshot().await)
}

#[tauri::command]
pub async fn studio_prepare(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state.studio.prepare().await.map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_show_obs(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), StudioCommandError> {
    state.studio.show_obs().await.map_err(studio_error)?;
    let snapshot = state.studio.snapshot_sync();
    let _ = app.emit("studio://state", &snapshot);
    Ok(())
}

#[tauri::command]
pub async fn studio_start_stream(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state.studio.start_stream().await.map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_stop_stream(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state.studio.stop_stream().await.map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_video_accept_terms(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    consent_version: String,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .video_accept_terms(&consent_version)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_video_enable(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .video_set_enabled(enabled)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_video_list_base_scenes(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<SceneOption>, StudioCommandError> {
    state
        .studio
        .video_list_base_scenes()
        .await
        .map_err(studio_error)
}

#[tauri::command]
pub async fn studio_video_set_purpose(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    purpose: VideoPurpose,
    base_scene_selection_id: String,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .video_set_purpose(purpose, &base_scene_selection_id)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_video_list_targets(
    state: State<'_, Arc<AppState>>,
    role: VideoSourceRole,
) -> Result<Vec<CaptureTargetOption>, StudioCommandError> {
    state
        .studio
        .video_list_targets(role)
        .await
        .map_err(studio_error)
}

#[tauri::command]
pub async fn studio_video_select_target(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    role: VideoSourceRole,
    selection_id: String,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .video_select_target(role, &selection_id)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_video_confirm_obs_target(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .video_confirm_obs_target()
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_video_clear_role(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    role: VideoSourceRole,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .video_clear_role(role)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_video_set_overlay_preset(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    preset: CameraOverlayPreset,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .video_set_overlay_preset(preset)
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_video_prepare(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    migration_accepted: bool,
) -> Result<VideoPrepareResult, StudioCommandError> {
    let result = state
        .studio
        .video_prepare(migration_accepted)
        .await
        .map_err(studio_error)?;
    let snapshot = state.studio.snapshot_sync();
    let _ = app.emit("studio://state", &snapshot);
    Ok(result)
}

#[tauri::command]
pub async fn studio_video_preview(
    state: State<'_, Arc<AppState>>,
) -> Result<PreviewFrame, StudioCommandError> {
    state.studio.video_preview().await.map_err(studio_error)
}

#[tauri::command]
pub async fn studio_video_set_microphone_muted(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    muted: bool,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .video_set_microphone_muted(muted)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_create_managed_slot(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    label: String,
    fit: ImageFit,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .create_managed_slot(label, fit)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_bind_image_source(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    slot_id: String,
    source_name: String,
    scene_name: Option<String>,
    manage_transform: bool,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .bind_image_source(&slot_id, &source_name, scene_name, manage_transform)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_import_image(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    slot_id: String,
    original_name: String,
    bytes: Vec<u8>,
) -> Result<ImportedAsset, StudioCommandError> {
    let imported = state
        .studio
        .import_image(slot_id, original_name, bytes)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", state.studio.snapshot().await);
    Ok(imported)
}

#[tauri::command]
pub async fn studio_apply_image(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    slot_id: String,
    asset_id: String,
) -> Result<crate::studio::ApplyResult, StudioCommandError> {
    let result = state
        .studio
        .apply_image(&slot_id, &asset_id)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", state.studio.snapshot().await);
    Ok(result)
}

#[tauri::command]
pub async fn studio_restore_image(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    slot_id: String,
    asset_id: String,
) -> Result<crate::studio::ApplyResult, StudioCommandError> {
    let result = state
        .studio
        .restore_image(&slot_id, &asset_id)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", state.studio.snapshot().await);
    Ok(result)
}

#[tauri::command]
pub async fn studio_set_image_fit(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    slot_id: String,
    fit: ImageFit,
) -> Result<StudioSnapshot, StudioCommandError> {
    let snapshot = state
        .studio
        .set_image_fit(&slot_id, fit)
        .await
        .map_err(studio_error)?;
    let _ = app.emit("studio://state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn studio_image_data_url(
    state: State<'_, Arc<AppState>>,
    slot_id: String,
    asset_id: String,
    thumbnail: bool,
) -> Result<String, StudioCommandError> {
    state
        .studio
        .image_data_url(&slot_id, &asset_id, thumbnail)
        .map_err(studio_error)
}

fn log_directory() -> Result<PathBuf, String> {
    let config_path = config::path();
    let parent = config_path
        .parent()
        .ok_or_else(|| "ログフォルダの場所を特定できません".to_string())?;
    Ok(parent.join("logs"))
}

#[tauri::command]
pub async fn open_logs() -> Result<(), String> {
    let directory = log_directory()?;
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("ログフォルダを作成できません: {error}"))?;

    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = Command::new("explorer");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = Command::new("xdg-open");

    command
        .arg(&directory)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("ログフォルダを開けません: {error}"))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::json;

    use super::*;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    fn temp_state() -> (Arc<AppState>, PathBuf) {
        let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "nicoflow-command-test-{}-{sequence}.json",
            std::process::id(),
        ));
        (
            AppState::with_config_path(Config::default(), 8787, path.clone()),
            path,
        )
    }

    #[tokio::test]
    async fn config_patch_updates_and_persists() {
        let (state, path) = temp_state();
        let config = apply_config_patch(&state, &json!({"overlay":{"durationMs":7000}}))
            .await
            .expect("patch");
        assert_eq!(config.overlay.duration_ms, 7000);
        let (loaded, warnings) = config::load_from(&path);
        assert!(warnings.is_empty());
        assert_eq!(loaded.overlay.duration_ms, 7000);
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn concurrent_config_patches_do_not_lose_updates() {
        let (state, path) = temp_state();
        let duration_state = state.clone();
        let opacity_state = state.clone();
        let duration = tokio::spawn(async move {
            apply_config_patch(&duration_state, &json!({"overlay":{"durationMs":7000}})).await
        });
        let opacity = tokio::spawn(async move {
            apply_config_patch(&opacity_state, &json!({"overlay":{"opacity":0.6}})).await
        });
        duration
            .await
            .expect("duration join")
            .expect("duration patch");
        opacity.await.expect("opacity join").expect("opacity patch");

        let current = state.config();
        assert_eq!(current.overlay.duration_ms, 7000);
        assert_eq!(current.overlay.opacity, 0.6);
        let (loaded, warnings) = config::load_from(&path);
        assert!(warnings.is_empty());
        assert_eq!(loaded.overlay.duration_ms, 7000);
        assert_eq!(loaded.overlay.opacity, 0.6);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn log_directory_is_beside_the_config_file() {
        let directory = log_directory().expect("log directory");
        assert_eq!(
            directory.file_name().and_then(|name| name.to_str()),
            Some("logs")
        );
        assert_eq!(
            directory.parent(),
            config::path().parent(),
            "logs remain inside the per-user config directory"
        );
    }

    #[test]
    fn test_comment_rejects_empty_and_limits_length() {
        assert!(test_comment("  ").is_none());
        let comment = test_comment(&"あ".repeat(300)).expect("comment");
        assert_eq!(comment.text.chars().count(), 200);
    }

    #[tokio::test]
    async fn snapshot_contains_preview_url_and_warning_message() {
        let (state, _path) = temp_state();
        state.startup_warnings.lock().push("warning".into());
        let snapshot = snapshot(&state).await;
        assert!(snapshot.preview_url.ends_with("/preview"));
        assert!(!snapshot.preview_url.contains("token"));
        assert_eq!(snapshot.warnings, ["warning"]);
        assert_eq!(snapshot.obs.state, "disconnected");
    }

    #[test]
    fn status_snapshot_uses_camel_case_contract() {
        let (state, _path) = temp_state();
        let value = serde_json::to_value(status_snapshot(&state)).expect("status");
        assert_eq!(value["status"]["state"], "idle");
        assert_eq!(value["stats"]["droppedChannel"], 0);
        assert_eq!(value["paused"], false);
        assert_eq!(value["droppedLocal"], 0);
        assert_eq!(value["displayDelayMs"], 0);
    }
}
