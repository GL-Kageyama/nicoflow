use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde_json::Value;
use tauri::State;

use crate::config::{self, Config, FieldError};
use crate::doctor::{self, Check};
use crate::source;
use crate::state::{
    now_ms, AppState, Author, ChatComment, ConnStatus, Event, MessageKind, ObsSnapshot, Run,
    ServerStats, Snapshot,
};

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusSnapshot {
    pub status: ConnStatus,
    pub stats: ServerStats,
    pub paused: bool,
}

pub fn snapshot(state: &Arc<AppState>) -> Snapshot {
    let config = state.config();
    Snapshot {
        config: (*config).clone(),
        status: state.current_status(),
        obs: ObsSnapshot {
            state: "disconnected".into(),
            source_name: config.obs.source_name.clone(),
            message: Some("OBS との接続は M3 で有効になります".into()),
        },
        last_url: state.last_url.lock().clone(),
        paused: state.paused.load(Ordering::Relaxed),
        overlay_url: state.overlay_url(true),
        warnings: state.startup_warnings.lock().clone(),
    }
}

pub fn status_snapshot(state: &Arc<AppState>) -> StatusSnapshot {
    StatusSnapshot {
        status: state.current_status(),
        stats: state.stats(),
        paused: state.paused.load(Ordering::Relaxed),
    }
}

pub fn apply_config_patch(state: &Arc<AppState>, patch: &Value) -> Result<Config, Vec<FieldError>> {
    let next = config::merge_patch(&state.config(), patch)?;
    config::save_to(&state.config_path, &next).map_err(|error| {
        vec![FieldError {
            path: "config".into(),
            message: error.to_string(),
        }]
    })?;
    state.set_config(next.clone());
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
    Ok(snapshot(&state))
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
    apply_config_patch(&state, &patch)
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
    Ok(state.overlay_url(false))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;

    fn temp_state() -> (Arc<AppState>, PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "nicoflow-command-test-{}-{}.json",
            std::process::id(),
            now_ms()
        ));
        (
            AppState::with_config_path(Config::default(), 8787, path.clone()),
            path,
        )
    }

    #[test]
    fn config_patch_updates_and_persists() {
        let (state, path) = temp_state();
        let config =
            apply_config_patch(&state, &json!({"overlay":{"durationMs":7000}})).expect("patch");
        assert_eq!(config.overlay.duration_ms, 7000);
        let (loaded, warnings) = config::load_from(&path);
        assert!(warnings.is_empty());
        assert_eq!(loaded.overlay.duration_ms, 7000);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn test_comment_rejects_empty_and_limits_length() {
        assert!(test_comment("  ").is_none());
        let comment = test_comment(&"あ".repeat(300)).expect("comment");
        assert_eq!(comment.text.chars().count(), 200);
    }

    #[test]
    fn snapshot_contains_preview_url_and_warning_message() {
        let (state, _path) = temp_state();
        state.startup_warnings.lock().push("warning".into());
        let snapshot = snapshot(&state);
        assert!(snapshot.overlay_url.contains("preview=1"));
        assert_eq!(snapshot.warnings, ["warning"]);
    }

    #[test]
    fn status_snapshot_uses_camel_case_contract() {
        let (state, _path) = temp_state();
        let value = serde_json::to_value(status_snapshot(&state)).expect("status");
        assert_eq!(value["status"]["state"], "idle");
        assert_eq!(value["stats"]["droppedChannel"], 0);
        assert_eq!(value["paused"], false);
    }
}
