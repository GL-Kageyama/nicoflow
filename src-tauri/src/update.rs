use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Updater, UpdaterExt};

use crate::state::{AppState, ConnStatus};
use crate::studio::StreamPhase;

pub const CHECK_INTERVAL_MS: u64 = 24 * 60 * 60 * 1000;
const UPDATE_STATE_FILE: &str = "update-state.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeUpdateConfig {
    pub endpoint: tauri::Url,
    pub pubkey: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNotice {
    pub current_version: String,
    pub version: String,
    pub notes: Option<String>,
}

#[derive(Default)]
pub struct PendingUpdate(parking_lot::Mutex<Option<UpdateNotice>>);

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateState {
    last_check_ms: u64,
}

pub fn runtime_config() -> Result<Option<RuntimeUpdateConfig>, String> {
    parse_runtime_config(
        option_env!("NICOFLOW_UPDATER_ENDPOINT"),
        option_env!("NICOFLOW_UPDATER_PUBKEY"),
    )
}

fn parse_runtime_config(
    endpoint: Option<&str>,
    pubkey: Option<&str>,
) -> Result<Option<RuntimeUpdateConfig>, String> {
    let endpoint = endpoint.map(str::trim).filter(|value| !value.is_empty());
    let pubkey = pubkey.map(str::trim).filter(|value| !value.is_empty());

    match (endpoint, pubkey) {
        (None, None) => Ok(None),
        (Some(_), None) | (None, Some(_)) => {
            Err("NICOFLOW_UPDATER_ENDPOINT と NICOFLOW_UPDATER_PUBKEY は両方必要です".into())
        }
        (Some(endpoint), Some(pubkey)) => {
            let endpoint = tauri::Url::parse(endpoint)
                .map_err(|error| format!("自動更新 URL が不正です: {error}"))?;
            if endpoint.scheme() != "https" {
                return Err("自動更新 URL は https である必要があります".into());
            }
            if endpoint.username() != "" || endpoint.password().is_some() {
                return Err("自動更新 URL に認証情報を含めないでください".into());
            }
            Ok(Some(RuntimeUpdateConfig {
                endpoint,
                pubkey: pubkey.to_owned(),
            }))
        }
    }
}

pub fn startup_check_due(status: &ConnStatus, last_check_ms: Option<u64>, now_ms: u64) -> bool {
    !update_blocked_by_source(status)
        && last_check_ms
            .map(|last| now_ms.saturating_sub(last) >= CHECK_INTERVAL_MS)
            .unwrap_or(true)
}

fn update_blocked_by_source(status: &ConnStatus) -> bool {
    matches!(status, ConnStatus::Live { .. })
}

fn update_blocked_by_studio_stream(phase: StreamPhase) -> bool {
    matches!(
        phase,
        StreamPhase::Starting | StreamPhase::Live | StreamPhase::Stopping | StreamPhase::Unknown
    )
}

fn update_state_path() -> PathBuf {
    crate::config::path()
        .parent()
        .map(|directory| directory.join(UPDATE_STATE_FILE))
        .unwrap_or_else(|| PathBuf::from(UPDATE_STATE_FILE))
}

fn read_last_check(path: &Path) -> Option<u64> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice::<UpdateState>(&bytes)
        .ok()
        .map(|state| state.last_check_ms)
}

fn write_last_check(path: &Path, now_ms: u64) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("自動更新の状態フォルダを作成できません: {error}"))?;
    }
    let bytes = serde_json::to_vec(&UpdateState {
        last_check_ms: now_ms,
    })
    .map_err(|error| format!("自動更新の状態を作成できません: {error}"))?;
    fs::write(path, bytes).map_err(|error| format!("自動更新の状態を保存できません: {error}"))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}

fn updater(app: &AppHandle, config: &RuntimeUpdateConfig) -> Result<Updater, String> {
    app.updater_builder()
        .endpoints(vec![config.endpoint.clone()])
        .map_err(|error| format!("自動更新の設定が不正です: {error}"))?
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|error| format!("自動更新を初期化できません: {error}"))
}

fn trimmed_notes(body: Option<String>) -> Option<String> {
    let body = body?;
    let trimmed = body.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(4000).collect())
    }
}

pub fn spawn_startup_check(
    app: AppHandle,
    state: Arc<AppState>,
    config: Option<RuntimeUpdateConfig>,
) {
    let Some(config) = config else {
        return;
    };
    let check_path = update_state_path();
    let last_check = read_last_check(&check_path);
    if update_blocked_by_studio_stream(state.studio.snapshot_sync().stream.phase)
        || !startup_check_due(&state.current_status(), last_check, now_ms())
    {
        return;
    }

    tauri::async_runtime::spawn(async move {
        let updater = match updater(&app, &config) {
            Ok(updater) => updater,
            Err(error) => {
                tracing::warn!(%error, "updater configuration could not be built");
                return;
            }
        };
        let update = match updater.check().await {
            Ok(update) => update,
            Err(error) => {
                tracing::warn!(%error, "automatic update check failed");
                return;
            }
        };

        if matches!(state.current_status(), ConnStatus::Live { .. })
            || update_blocked_by_studio_stream(state.studio.snapshot_sync().stream.phase)
        {
            tracing::info!(
                "update prompt suppressed because a live source or studio stream is active"
            );
            return;
        }

        let Some(update) = update else {
            if let Err(error) = write_last_check(&check_path, now_ms()) {
                tracing::warn!(%error, "automatic update check time was not saved");
            }
            return;
        };

        let notice = UpdateNotice {
            current_version: update.current_version.clone(),
            version: update.version.clone(),
            notes: trimmed_notes(update.body.clone()),
        };
        if let Err(error) = write_last_check(&check_path, now_ms()) {
            tracing::warn!(%error, "automatic update check time was not saved");
        }
        if let Some(pending) = app.try_state::<PendingUpdate>() {
            *pending.0.lock() = Some(notice.clone());
        }
        if let Err(error) = app.emit("update-available", notice) {
            tracing::warn!(%error, "update prompt could not be delivered");
        }
    });
}

#[tauri::command]
pub fn get_update_notice(pending: tauri::State<'_, PendingUpdate>) -> Option<UpdateNotice> {
    pending.0.lock().clone()
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<(), String> {
    if matches!(state.current_status(), ConnStatus::Live { .. })
        || update_blocked_by_studio_stream(state.studio.snapshot_sync().stream.phase)
    {
        return Err("配信中は更新をインストールできません".into());
    }
    let config = runtime_config()?.ok_or_else(|| "自動更新が設定されていません".to_string())?;
    let updater = updater(&app, &config)?;
    let update = updater
        .check()
        .await
        .map_err(|error| format!("更新を確認できません: {error}"))?
        .ok_or_else(|| "利用できる更新はありません".to_string())?;
    if matches!(state.current_status(), ConnStatus::Live { .. })
        || update_blocked_by_studio_stream(state.studio.snapshot_sync().stream.phase)
    {
        return Err("配信中は更新をインストールできません".into());
    }

    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|error| format!("更新をインストールできません: {error}"))?;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_gate_allows_first_check_and_then_waits_one_day() {
        let now = 1_800_000_000_000;
        assert!(startup_check_due(&ConnStatus::Idle, None, now));
        assert!(!startup_check_due(
            &ConnStatus::Idle,
            Some(now - CHECK_INTERVAL_MS + 1),
            now
        ));
        assert!(startup_check_due(
            &ConnStatus::Idle,
            Some(now - CHECK_INTERVAL_MS),
            now
        ));
        assert!(!startup_check_due(&ConnStatus::Idle, Some(now + 1), now));
    }

    #[test]
    fn startup_gate_never_runs_while_live() {
        assert!(!startup_check_due(&ConnStatus::Live { since: 1 }, None, 2));
    }

    #[test]
    fn studio_stream_phases_block_update_installation() {
        assert!(!update_blocked_by_studio_stream(StreamPhase::Idle));
        assert!(!update_blocked_by_studio_stream(StreamPhase::Error));
        for phase in [
            StreamPhase::Starting,
            StreamPhase::Live,
            StreamPhase::Stopping,
            StreamPhase::Unknown,
        ] {
            assert!(update_blocked_by_studio_stream(phase));
        }
    }

    #[test]
    fn runtime_update_config_requires_a_complete_https_pair() {
        assert_eq!(parse_runtime_config(None, None), Ok(None));
        assert!(parse_runtime_config(Some("https://example.com/latest.json"), None).is_err());
        assert!(parse_runtime_config(None, Some("public-key")).is_err());
        assert!(
            parse_runtime_config(Some("http://example.com/latest.json"), Some("public-key"))
                .is_err()
        );
        assert!(parse_runtime_config(
            Some("https://user:pass@example.com/latest.json"),
            Some("public-key")
        )
        .is_err());

        let config =
            parse_runtime_config(Some("https://example.com/latest.json"), Some("public-key"))
                .expect("valid config")
                .expect("enabled config");
        assert_eq!(config.endpoint.as_str(), "https://example.com/latest.json");
        assert_eq!(config.pubkey, "public-key");
    }

    #[test]
    fn update_notes_are_trimmed_and_bounded() {
        assert_eq!(trimmed_notes(Some("  \n".into())), None);
        assert_eq!(
            trimmed_notes(Some("  fix one\n".into())),
            Some("fix one".into())
        );
        assert_eq!(
            trimmed_notes(Some("a".repeat(5000))).map(|notes| notes.len()),
            Some(4000)
        );
    }

    #[test]
    fn update_notice_uses_the_frontend_camel_case_contract() {
        let value = serde_json::to_value(UpdateNotice {
            current_version: "0.1.0".into(),
            version: "0.2.0".into(),
            notes: Some("changes".into()),
        })
        .expect("serialize notice");

        assert_eq!(value["currentVersion"], "0.1.0");
        assert_eq!(value["version"], "0.2.0");
        assert_eq!(value["notes"], "changes");
        assert!(value.get("current_version").is_none());
    }

    #[test]
    fn pending_update_returns_the_latest_notice_once_available() {
        let pending = PendingUpdate::default();
        assert!(pending.0.lock().is_none());

        *pending.0.lock() = Some(UpdateNotice {
            current_version: "0.1.0".into(),
            version: "0.2.0".into(),
            notes: None,
        });

        let notice = pending.0.lock().clone().expect("pending notice");
        assert_eq!(notice.version, "0.2.0");
    }

    #[test]
    fn corrupt_update_state_is_treated_as_no_previous_check() {
        let path = std::env::temp_dir().join(format!(
            "nicoflow-update-state-{}-{}.json",
            std::process::id(),
            now_ms()
        ));
        fs::write(&path, b"{broken").expect("write invalid state");
        assert_eq!(read_last_check(&path), None);
        let _ = fs::remove_file(path);
    }
}
