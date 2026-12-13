use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use arc_swap::ArcSwap;
use base64::Engine;
use image::GenericImageView;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::config::{
    CameraOverlayPreset, Config, ObsManagedSourceRef, ObsSceneRef, SourceOwnership, VideoConfig,
    VideoPurpose, VideoSourceRole,
};
use crate::studio::error::StudioError;
use crate::studio::types::{
    CanvasSize, ObsTransform, VideoCapabilitySnapshot, VideoCompositionSnapshot,
    VideoOperationSnapshot, VideoPhase, VideoPreviewStatus, VideoSelectionSnapshot, VideoSnapshot,
};

use super::adapter::{
    input_kind_for, purpose_supported_on, source_kind_for_role, VideoInputAdapter,
    VIDEO_CONSENT_VERSION,
};
use super::journal::{
    ImageSlotJournal, SceneItemJournal, StagedVideoInputJournal, VideoApplyJournal,
    VideoCompositionJournal, VideoJournalStore, VideoSelectionIntent,
};
use super::transport::{
    CaptureTargetItem, ObsVideoTransport, VideoCapabilities, VideoInputInfo, VideoSceneInfo,
    VideoSceneItem,
};

const CATALOG_TTL: Duration = Duration::from_secs(5 * 60);
const PREVIEW_COOLDOWN: Duration = Duration::from_secs(2);
const PREVIEW_SETTLE_DELAY: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SceneOption {
    pub selection_id: String,
    pub label: String,
    pub is_current_program_scene: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CaptureTargetOption {
    pub selection_id: String,
    pub label: String,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewFrame {
    pub data_url: String,
    pub captured_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VideoPrepareResult {
    pub snapshot: VideoSnapshot,
    pub preview: PreviewFrame,
}

struct RuntimeState {
    snapshot: VideoSnapshot,
    connection_epoch: Option<u64>,
    configured: VideoConfig,
    preview_epoch: Option<u64>,
    last_preview: Option<(Instant, PreviewFrame)>,
    original_program_scene: Option<ObsSceneRef>,
    start_original_scene: Option<ObsSceneRef>,
    awaiting_program_scene: Option<String>,
    scene_changed_by_user: bool,
    orphaned_sources: Vec<String>,
}

#[derive(Default)]
struct Catalogs {
    base_scenes: HashMap<String, ObsSceneRef>,
    base_scenes_expire_at: Option<Instant>,
    current_program_scene: Option<ObsSceneRef>,
    targets: HashMap<String, TargetCatalogEntry>,
    targets_expire_at: Option<Instant>,
    staged: HashMap<String, StagedEntry>,
    staging_scene: Option<VideoSceneInfo>,
}

#[derive(Clone)]
struct TargetCatalogEntry {
    role: VideoSourceRole,
    staged: StagedEntry,
    target: CaptureTargetItem,
}

#[derive(Clone)]
struct StagedEntry {
    input_uuid: String,
    input_name: String,
    kind: String,
    staging_scene_uuid: String,
    expires_at: Instant,
    adopted: bool,
}

pub struct VideoController {
    config: Arc<ArcSwap<Config>>,
    config_path: PathBuf,
    config_write_lock: Arc<Mutex<()>>,
    transport: Arc<dyn ObsVideoTransport>,
    journal: VideoJournalStore,
    state: Mutex<RuntimeState>,
    catalogs: Mutex<Catalogs>,
    operation_lock: AsyncMutex<()>,
    preview_lock: AsyncMutex<()>,
}

impl VideoController {
    pub fn new(
        config: Arc<ArcSwap<Config>>,
        config_path: PathBuf,
        config_write_lock: Arc<Mutex<()>>,
        transport: Arc<dyn ObsVideoTransport>,
        journal: VideoJournalStore,
    ) -> Arc<Self> {
        let configured = config.load().studio.video.clone();
        let snapshot = initial_snapshot(&configured, config.load().studio.enabled);
        Arc::new(Self {
            config,
            config_path,
            config_write_lock,
            transport,
            journal,
            state: Mutex::new(RuntimeState {
                snapshot,
                connection_epoch: None,
                configured,
                preview_epoch: None,
                last_preview: None,
                original_program_scene: None,
                start_original_scene: None,
                awaiting_program_scene: None,
                scene_changed_by_user: false,
                orphaned_sources: Vec::new(),
            }),
            catalogs: Mutex::new(Catalogs::default()),
            operation_lock: AsyncMutex::new(()),
            preview_lock: AsyncMutex::new(()),
        })
    }

    pub fn snapshot(&self) -> VideoSnapshot {
        self.state.lock().snapshot.clone()
    }

    pub fn sync_config(&self) {
        let config = self.config.load();
        let studio_enabled = config.studio.enabled;
        let video = config.studio.video.clone();
        drop(config);

        let mut state = self.state.lock();
        let next_selection = selection_snapshot(&video);
        let selection_changed = state.snapshot.purpose != video.purpose
            || state.snapshot.selection.base_scene != next_selection.base_scene
            || state.snapshot.selection.primary != next_selection.primary
            || state.snapshot.selection.camera_overlay != next_selection.camera_overlay
            || state.snapshot.selection.camera_overlay_preset
                != next_selection.camera_overlay_preset;
        state.configured = video.clone();
        state.snapshot.purpose = video.purpose;
        state.snapshot.selection = next_selection;
        state.snapshot.disable_requested = video.disable_requested;

        if !studio_enabled || !video.enabled {
            state.snapshot.phase = VideoPhase::Disabled;
            state.snapshot.operation = VideoOperationSnapshot::Idle;
            state.snapshot.capabilities.supported = false;
            state.snapshot.capabilities.reason_code = None;
            state.snapshot.message = None;
            state.snapshot.preview = VideoPreviewStatus::NotRequested;
            state.snapshot.previewed_revision = None;
            state.preview_epoch = None;
            state.last_preview = None;
            return;
        }

        if selection_changed {
            state.snapshot.selection_revision =
                state.snapshot.selection_revision.saturating_add(1).max(1);
            state.snapshot.composition.prepared = false;
            state.snapshot.previewed_revision = None;
            state.preview_epoch = None;
            state.last_preview = None;
            state.snapshot.preview = VideoPreviewStatus::NotRequested;
            state.snapshot.phase = VideoPhase::NeedsPreview;
            state.snapshot.message =
                Some("映像の選択が変わったため、もう一度準備してください。".into());
        }

        if state.snapshot.phase != VideoPhase::Uncertain
            && state.snapshot.phase != VideoPhase::Disabling
        {
            if video.disable_requested {
                state.snapshot.phase = VideoPhase::Disabling;
                state.snapshot.message = Some("配信停止後に動画の構成を元へ戻します。".into());
            } else if video.consent_version.as_deref() != Some(VIDEO_CONSENT_VERSION) {
                state.snapshot.phase = VideoPhase::NeedsConsent;
                state.snapshot.message =
                    Some("カメラ・画面・音声の取得条件を確認してください。".into());
            } else if !has_required_selection(&video) {
                state.snapshot.phase = VideoPhase::NeedsSelection;
                state.snapshot.message =
                    Some("配信に使うシーン、映像、必要ならマイクを選択してください。".into());
            } else if matches!(
                state.snapshot.phase,
                VideoPhase::Disabled
                    | VideoPhase::Unsupported
                    | VideoPhase::NeedsConsent
                    | VideoPhase::NeedsSelection
                    | VideoPhase::Ready
            ) {
                state.snapshot.phase = VideoPhase::Ready;
                state.snapshot.message = Some("配信映像の準備を実行できます。".into());
            }
        }
    }

    pub fn invalidate_image_composition(&self) {
        let mut state = self.state.lock();
        if !state.snapshot.composition.prepared {
            return;
        }
        state.snapshot.composition.prepared = false;
        state.snapshot.phase = VideoPhase::NeedsPreview;
        state.snapshot.previewed_revision = None;
        state.preview_epoch = None;
        state.last_preview = None;
        state.snapshot.preview = VideoPreviewStatus::Stale {
            revision: state.snapshot.selection_revision,
        };
        state.snapshot.message =
            Some("画像の構成が変わったため、もう一度準備してください。".into());
    }

    pub async fn accept_terms(
        self: &Arc<Self>,
        consent_version: &str,
    ) -> Result<VideoSnapshot, StudioError> {
        if consent_version != VIDEO_CONSENT_VERSION {
            return Err(StudioError::Video("VIDEO_CONSENT_VERSION_INVALID"));
        }
        self.update_video_config(|video| {
            video.consent_version = Some(VIDEO_CONSENT_VERSION.into());
            video.consented_at = Some(now_rfc3339());
        })?;
        self.sync_config();
        Ok(self.snapshot())
    }

    pub async fn set_enabled(
        self: &Arc<Self>,
        enabled: bool,
        live: bool,
    ) -> Result<VideoSnapshot, StudioError> {
        let _guard = self
            .operation_lock
            .try_lock()
            .map_err(|_| StudioError::Busy)?;
        if enabled {
            let video = self.config.load().studio.video.clone();
            if video.consent_version.as_deref() != Some(VIDEO_CONSENT_VERSION) {
                return Err(StudioError::Video("VIDEO_CONSENT_REQUIRED"));
            }
            self.update_video_config(|video| {
                video.enabled = true;
                video.disable_requested = false;
            })?;
            self.sync_config();
            let epoch = self.connected_epoch().ok_or(StudioError::ObsDisconnected)?;
            self.probe_capabilities(epoch).await?;
            Ok(self.snapshot())
        } else if live {
            self.update_video_config(|video| {
                video.enabled = true;
                video.disable_requested = true;
            })?;
            self.sync_config();
            self.mutate_snapshot(|snapshot| {
                snapshot.phase = VideoPhase::Disabling;
                snapshot.message = Some(
                    "配信を止めずに無効化を受け付けました。配信停止後に元の構成へ戻します。".into(),
                );
            });
            Ok(self.snapshot())
        } else {
            self.restore_v2().await?;
            Ok(self.snapshot())
        }
    }

    pub async fn on_connected(
        self: &Arc<Self>,
        connection_epoch: u64,
        stream_active: bool,
    ) -> Result<(), StudioError> {
        {
            let mut catalogs = self.catalogs.lock();
            *catalogs = Catalogs::default();
        }
        self.state.lock().connection_epoch = Some(connection_epoch);
        let video = self.config.load().studio.video.clone();
        let studio_enabled = self.config.load().studio.enabled;
        if !studio_enabled || !video.enabled {
            self.sync_config();
            return Ok(());
        }

        self.reconcile_selection_journal().await;
        if self.journal.load_apply().ok().flatten().is_some() {
            self.mutate_snapshot(|snapshot| {
                snapshot.phase = VideoPhase::Uncertain;
                snapshot.operation = VideoOperationSnapshot::Uncertain {
                    code: "PREPARE_INTERRUPTED".into(),
                };
                snapshot.message = Some(
                    "前回の動画準備が完了したか確認できません。OBS を表示して状態を確認してください。"
                        .into(),
                );
            });
            return Ok(());
        }

        self.probe_capabilities(connection_epoch).await?;
        if video.disable_requested {
            if stream_active {
                self.mutate_snapshot(|snapshot| {
                    snapshot.phase = VideoPhase::Disabling;
                    snapshot.message = Some("配信停止後に動画の構成を元へ戻します。".into());
                });
            } else {
                self.restore_v2().await?;
            }
            return Ok(());
        }

        if !has_required_selection(&video) {
            self.sync_config();
            return Ok(());
        }
        match self.verify_prepared().await {
            Ok(()) => {
                self.mutate_snapshot(|snapshot| {
                    snapshot.phase = VideoPhase::NeedsPreview;
                    snapshot.composition.prepared = true;
                    snapshot.previewed_revision = None;
                    snapshot.preview = VideoPreviewStatus::NotRequested;
                    snapshot.operation = VideoOperationSnapshot::Idle;
                    snapshot.message = Some(
                        "OBS の構成を確認しました。配信前にプレビューを更新してください。".into(),
                    );
                });
            }
            Err(StudioError::Video("SOURCE_MISSING")) => {
                self.mutate_snapshot(|snapshot| {
                    snapshot.phase = VideoPhase::NeedsAttention;
                    snapshot.message = Some(
                        "管理対象の映像が見つかりません。OBS を表示して確認してください。".into(),
                    );
                });
            }
            Err(_) => {
                self.sync_config();
            }
        }
        Ok(())
    }

    pub fn on_disconnected(&self) {
        let mut catalogs = self.catalogs.lock();
        *catalogs = Catalogs::default();
        drop(catalogs);
        let mut state = self.state.lock();
        state.connection_epoch = None;
        state.preview_epoch = None;
        state.snapshot.previewed_revision = None;
        if state.snapshot.preview != VideoPreviewStatus::NotRequested {
            state.snapshot.preview = VideoPreviewStatus::Stale {
                revision: state.snapshot.selection_revision,
            };
        }
        if state.snapshot.phase == VideoPhase::Prepared {
            state.snapshot.phase = VideoPhase::NeedsAttention;
            state.snapshot.message =
                Some("OBS との接続が切れました。再接続後に構成を確認します。".into());
        }
    }

    pub async fn list_base_scenes(self: &Arc<Self>) -> Result<Vec<SceneOption>, StudioError> {
        self.ensure_video_enabled()?;
        let current = self.transport.video_current_scene().await?;
        let wrapper_uuid = self
            .config
            .load()
            .studio
            .video
            .wrapper_scene
            .as_ref()
            .map(|scene| scene.uuid.clone());
        let scenes = self.transport.video_list_scenes().await?;
        let expires = Instant::now() + CATALOG_TTL;
        let mut options = Vec::new();
        let mut catalogs = self.catalogs.lock();
        catalogs.base_scenes.clear();
        catalogs.base_scenes_expire_at = Some(expires);
        catalogs.current_program_scene = Some(ObsSceneRef {
            uuid: current.uuid.clone(),
            name: current.name.clone(),
        });
        for scene in scenes {
            if wrapper_uuid.as_deref() == Some(scene.uuid.as_str()) {
                continue;
            }
            let selection_id = Uuid::new_v4().to_string();
            let scene_ref = ObsSceneRef {
                uuid: scene.uuid.clone(),
                name: scene.name.clone(),
            };
            catalogs.base_scenes.insert(selection_id.clone(), scene_ref);
            options.push(SceneOption {
                selection_id,
                label: scene.name,
                is_current_program_scene: scene.uuid == current.uuid,
            });
        }
        options.sort_by(|left, right| {
            right
                .is_current_program_scene
                .cmp(&left.is_current_program_scene)
                .then_with(|| left.label.cmp(&right.label))
        });
        Ok(options)
    }

    pub async fn set_purpose(
        self: &Arc<Self>,
        purpose: VideoPurpose,
        base_scene_selection_id: &str,
        live: bool,
    ) -> Result<VideoSnapshot, StudioError> {
        self.ensure_video_enabled()?;
        if live {
            return Err(StudioError::Video("VIDEO_LIVE_LOCKED"));
        }
        if !purpose_supported_on(purpose) {
            return Err(StudioError::Video("VIDEO_PURPOSE_UNSUPPORTED"));
        }
        let base = self.base_scene_for_selection(base_scene_selection_id)?;
        self.update_video_config(|video| {
            if video.purpose != Some(purpose) {
                video.primary = None;
                video.camera_overlay = None;
            }
            video.purpose = Some(purpose);
            video.base_scene = Some(base.clone());
        })?;
        self.sync_config();
        self.probe_capabilities(self.connected_epoch().ok_or(StudioError::ObsDisconnected)?)
            .await?;
        Ok(self.snapshot())
    }

    pub async fn list_targets(
        self: &Arc<Self>,
        role: VideoSourceRole,
        live: bool,
    ) -> Result<Vec<CaptureTargetOption>, StudioError> {
        self.ensure_video_enabled()?;
        if live {
            return Err(StudioError::Video("VIDEO_LIVE_LOCKED"));
        }
        let video = self.config.load().studio.video.clone();
        let purpose = video
            .purpose
            .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?;
        if role == VideoSourceRole::CameraOverlay && purpose == VideoPurpose::Camera {
            return Err(StudioError::Video("CAPTURE_TARGET_ROLE_INVALID"));
        }
        if matches!(purpose, VideoPurpose::Display | VideoPurpose::Window)
            && role == VideoSourceRole::Primary
            && cfg!(target_os = "macos")
        {
            self.mutate_snapshot(|snapshot| {
                snapshot.phase = VideoPhase::NeedsAttention;
                snapshot.message = Some(
                    "macOS の画面・ウィンドウ選択は OBS UI で安全に対象を確定してください。".into(),
                );
            });
            return Err(StudioError::Video("VIDEO_TARGET_CATALOG_UNSAFE"));
        }

        let adapter =
            input_kind_for(purpose, role).ok_or(StudioError::Video("VIDEO_UNSUPPORTED"))?;
        let capabilities = self.transport.video_capabilities().await?;
        if !capabilities
            .input_kinds
            .iter()
            .any(|kind| kind == adapter.kind)
        {
            return Err(StudioError::Video("VIDEO_INPUT_KIND_MISSING"));
        }
        self.transport
            .video_input_default_settings(adapter.kind)
            .await?;

        let staged = self.ensure_staged(role, purpose, adapter).await?;
        let property = adapter
            .target_property
            .ok_or(StudioError::Video("VIDEO_TARGET_PROPERTY_MISSING"))?;
        let targets = self
            .transport
            .video_target_items(&staged.input_uuid, property)
            .await?;
        if targets.is_empty() {
            self.mutate_snapshot(|snapshot| {
                snapshot.phase = VideoPhase::NeedsAttention;
                snapshot.message =
                    Some("取得できる対象が見つかりません。OBS の権限を確認してください。".into());
            });
            return Err(StudioError::Video("CAPTURE_TARGET_MISSING"));
        }

        let expires_at = staged.expires_at;
        let mut catalogs = self.catalogs.lock();
        catalogs
            .targets
            .retain(|_, entry| entry.staged.expires_at > Instant::now());
        catalogs.targets_expire_at = Some(expires_at);
        let mut options = Vec::new();
        for target in targets {
            let selection_id = Uuid::new_v4().to_string();
            options.push(CaptureTargetOption {
                selection_id: selection_id.clone(),
                label: target.label.clone(),
                available: target.enabled,
            });
            catalogs.targets.insert(
                selection_id,
                TargetCatalogEntry {
                    role,
                    staged: staged.clone(),
                    target,
                },
            );
        }
        Ok(options)
    }

    pub async fn select_target(
        self: &Arc<Self>,
        role: VideoSourceRole,
        selection_id: &str,
        live: bool,
    ) -> Result<VideoSnapshot, StudioError> {
        self.ensure_video_enabled()?;
        if live {
            return Err(StudioError::Video("VIDEO_LIVE_LOCKED"));
        }
        let entry = {
            let catalogs = self.catalogs.lock();
            catalogs
                .targets
                .get(selection_id)
                .filter(|entry| entry.role == role && entry.staged.expires_at > Instant::now())
                .cloned()
        }
        .ok_or(StudioError::Video("VIDEO_TARGET_CATALOG_EXPIRED"))?;
        if !entry.target.enabled {
            return Err(StudioError::Video("CAPTURE_TARGET_MISSING"));
        }
        let adapter = input_kind_for(
            self.config
                .load()
                .studio
                .video
                .purpose
                .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?,
            role,
        )
        .ok_or(StudioError::Video("VIDEO_UNSUPPORTED"))?;
        let property = adapter
            .target_property
            .ok_or(StudioError::Video("VIDEO_TARGET_PROPERTY_MISSING"))?;
        let previous = self
            .transport
            .video_input_settings(&entry.staged.input_uuid)
            .await?;
        let mut next = previous.clone();
        set_json_value(&mut next, property, entry.target.value.clone());
        self.transport
            .video_set_input_settings(&entry.staged.input_uuid, next.clone())
            .await?;
        let readback = self
            .transport
            .video_input_settings(&entry.staged.input_uuid)
            .await?;
        let target_matches = json_value_at(&readback, property) == Some(&entry.target.value);
        let game_mode_matches = !adapter.window_game_capture
            || readback.get("capture_mode").and_then(Value::as_str) == Some("window");
        if !target_matches || !game_mode_matches {
            let _ = self
                .transport
                .video_set_input_settings(&entry.staged.input_uuid, previous)
                .await;
            return Err(StudioError::Video("SOURCE_SETTINGS_UNVERIFIED"));
        }

        let input = self
            .transport
            .video_input(&entry.staged.input_uuid)
            .await?
            .ok_or(StudioError::Video("SOURCE_MISSING"))?;
        let kind = source_kind_for_role(
            self.config
                .load()
                .studio
                .video
                .purpose
                .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?,
            role,
        )
        .ok_or(StudioError::Video("VIDEO_UNSUPPORTED"))?;
        let source = ObsManagedSourceRef {
            uuid: input.uuid.clone(),
            name: input.name.clone(),
            kind,
            role,
            ownership: SourceOwnership::Managed,
        };
        let old_source = self.selected_source(role);
        self.update_video_config(|video| match role {
            VideoSourceRole::Primary => video.primary = Some(source.clone()),
            VideoSourceRole::CameraOverlay => video.camera_overlay = Some(source.clone()),
            VideoSourceRole::Microphone => video.microphone = Some(source.clone()),
        })?;
        if let Some(old) = old_source.filter(|old| old.uuid != source.uuid) {
            self.state.lock().orphaned_sources.push(old.uuid);
        }
        self.mark_staged_adopted(role, &entry.staged.input_uuid);
        self.sync_config();
        Ok(self.snapshot())
    }

    pub async fn confirm_obs_configured_target(
        self: &Arc<Self>,
        role: VideoSourceRole,
        live: bool,
    ) -> Result<VideoSnapshot, StudioError> {
        self.ensure_video_enabled()?;
        if live {
            return Err(StudioError::Video("VIDEO_LIVE_LOCKED"));
        }
        if role != VideoSourceRole::Primary || !cfg!(target_os = "macos") {
            return Err(StudioError::Video("VIDEO_TARGET_CATALOG_UNSAFE"));
        }
        let video = self.config.load().studio.video.clone();
        let purpose = video
            .purpose
            .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?;
        if !matches!(purpose, VideoPurpose::Display | VideoPurpose::Window) {
            return Err(StudioError::Video("VIDEO_TARGET_CATALOG_UNSAFE"));
        }
        let adapter =
            input_kind_for(purpose, role).ok_or(StudioError::Video("VIDEO_UNSUPPORTED"))?;
        if adapter.property_catalog_safe {
            return Err(StudioError::Video("VIDEO_TARGET_CATALOG_UNSAFE"));
        }
        let staged = self.ensure_staged(role, purpose, adapter).await?;
        let property = adapter
            .target_property
            .ok_or(StudioError::Video("VIDEO_TARGET_PROPERTY_MISSING"))?;
        let settings = self
            .transport
            .video_input_settings(&staged.input_uuid)
            .await?;
        let configured = json_value_at(&settings, property).is_some_and(|value| match value {
            Value::Null => false,
            Value::String(value) => !value.trim().is_empty(),
            _ => true,
        });
        if !configured {
            self.mutate_snapshot(|snapshot| {
                snapshot.phase = VideoPhase::NeedsAttention;
                snapshot.message =
                    Some("OBS で映像の対象を選んでから、もう一度確認してください。".into());
            });
            return Err(StudioError::Video("VIDEO_TARGET_UNCONFIRMED"));
        }
        let input = self
            .transport
            .video_input(&staged.input_uuid)
            .await?
            .ok_or(StudioError::Video("SOURCE_MISSING"))?;
        let kind =
            source_kind_for_role(purpose, role).ok_or(StudioError::Video("VIDEO_UNSUPPORTED"))?;
        let source = ObsManagedSourceRef {
            uuid: input.uuid.clone(),
            name: input.name.clone(),
            kind,
            role,
            ownership: SourceOwnership::Managed,
        };
        let old_source = self.selected_source(role);
        self.update_video_config(|video| video.primary = Some(source.clone()))?;
        if let Some(old) = old_source.filter(|old| old.uuid != source.uuid) {
            self.state.lock().orphaned_sources.push(old.uuid);
        }
        self.mark_staged_adopted(role, &staged.input_uuid);
        self.sync_config();
        Ok(self.snapshot())
    }

    pub async fn clear_role(
        self: &Arc<Self>,
        role: VideoSourceRole,
        live: bool,
    ) -> Result<VideoSnapshot, StudioError> {
        self.ensure_video_enabled()?;
        if live {
            return Err(StudioError::Video("VIDEO_LIVE_LOCKED"));
        }
        let old_source = self.selected_source(role);
        self.update_video_config(|video| match role {
            VideoSourceRole::Primary => video.primary = None,
            VideoSourceRole::CameraOverlay => video.camera_overlay = None,
            VideoSourceRole::Microphone => video.microphone = None,
        })?;
        if let Some(old) = old_source {
            self.state.lock().orphaned_sources.push(old.uuid);
        }
        self.sync_config();
        Ok(self.snapshot())
    }

    pub fn set_overlay_preset(
        self: &Arc<Self>,
        preset: CameraOverlayPreset,
        live: bool,
    ) -> Result<VideoSnapshot, StudioError> {
        self.ensure_video_enabled()?;
        if live {
            return Err(StudioError::Video("VIDEO_LIVE_LOCKED"));
        }
        self.update_video_config(|video| video.camera_overlay_preset = preset)?;
        self.sync_config();
        Ok(self.snapshot())
    }

    pub async fn prepare(
        self: &Arc<Self>,
        live: bool,
        migration_accepted: bool,
    ) -> Result<VideoPrepareResult, StudioError> {
        self.ensure_video_enabled()?;
        if live {
            return Err(StudioError::Video("VIDEO_LIVE_LOCKED"));
        }
        let _guard = self
            .operation_lock
            .try_lock()
            .map_err(|_| StudioError::Busy)?;
        let video = self.config.load().studio.video.clone();
        validate_ready_for_prepare(&video)?;
        let purpose = video
            .purpose
            .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?;
        let base_config = video
            .base_scene
            .clone()
            .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?;
        let primary_config = video
            .primary
            .clone()
            .ok_or(StudioError::Video("CAPTURE_TARGET_MISSING"))?;
        self.mutate_snapshot(|snapshot| {
            snapshot.phase = VideoPhase::Preparing;
            snapshot.operation = VideoOperationSnapshot::Applying;
            snapshot.message = Some("配信用の映像構成を準備しています。".into());
        });

        let result = self
            .prepare_inner(
                &video,
                purpose,
                &base_config,
                &primary_config,
                migration_accepted,
            )
            .await;
        let result = match result {
            Err(error)
                if purpose == VideoPurpose::Game && error.code() == "VIDEO_PREVIEW_BLACK" =>
            {
                Err(StudioError::Video("GAME_CAPTURE_UNAVAILABLE"))
            }
            result => result,
        };
        match result {
            Ok((wrapper, composition, preview)) => {
                self.mutate_snapshot(|snapshot| {
                    snapshot.phase = VideoPhase::Prepared;
                    snapshot.operation = VideoOperationSnapshot::Applied;
                    snapshot.composition = VideoCompositionSnapshot {
                        prepared: true,
                        base_scene: Some(base_config.clone()),
                        wrapper_scene: Some(wrapper.clone()),
                    };
                    snapshot.previewed_revision = Some(snapshot.selection_revision);
                    snapshot.preview = VideoPreviewStatus::Fresh {
                        revision: snapshot.selection_revision,
                    };
                    snapshot.message = Some("配信の準備ができました。".into());
                });
                {
                    let mut state = self.state.lock();
                    state.original_program_scene = composition.original_program_scene.clone();
                    state.start_original_scene = None;
                    state.scene_changed_by_user = false;
                    state.preview_epoch = state.connection_epoch;
                    state.last_preview = Some((Instant::now(), preview.clone()));
                }
                Ok(VideoPrepareResult {
                    snapshot: self.snapshot(),
                    preview,
                })
            }
            Err(error) => {
                #[cfg(debug_assertions)]
                match &error {
                    StudioError::VideoProtocol(detail) => eprintln!(
                        "[nicoflow] video preparation failed during OBS composition: {} ({detail})",
                        error.code()
                    ),
                    _ => eprintln!(
                        "[nicoflow] video preparation failed during OBS composition: {}",
                        error.code()
                    ),
                }
                let phase = prepare_error_phase(error.code());
                let uncertain = phase == VideoPhase::Uncertain;
                self.mutate_snapshot(|snapshot| {
                    snapshot.phase = phase;
                    snapshot.operation = if uncertain {
                        VideoOperationSnapshot::Uncertain {
                            code: error.code().into(),
                        }
                    } else {
                        VideoOperationSnapshot::Failed {
                            code: error.code().into(),
                            previous_preserved: true,
                        }
                    };
                    snapshot.message = Some(error.safe_message().into());
                });
                Err(error)
            }
        }
    }

    pub async fn preview(self: &Arc<Self>, live: bool) -> Result<PreviewFrame, StudioError> {
        self.ensure_video_enabled()?;
        if live {
            return Err(StudioError::Video("VIDEO_LIVE_LOCKED"));
        }
        let _guard = self.preview_lock.lock().await;
        let revision = self.snapshot().selection_revision;
        let cached = {
            let state = self.state.lock();
            (
                state.last_preview.clone(),
                state.preview_epoch == state.connection_epoch,
            )
        };
        if let (Some((captured, frame)), true) = cached {
            if captured.elapsed() < PREVIEW_COOLDOWN {
                return Ok(frame);
            }
        }
        let wrapper = self
            .snapshot()
            .composition
            .wrapper_scene
            .ok_or(StudioError::Video("VIDEO_NOT_PREPARED"))?;
        match self.capture_preview(&wrapper, revision).await {
            Ok(frame) => Ok(frame),
            Err(error) => {
                self.mutate_snapshot(|snapshot| {
                    snapshot.phase = if error.code() == "VIDEO_PREVIEW_BLACK" {
                        VideoPhase::NeedsAttention
                    } else {
                        VideoPhase::NeedsPreview
                    };
                    snapshot.preview = VideoPreviewStatus::Failed {
                        code: error.code().into(),
                    };
                    snapshot.previewed_revision = None;
                    snapshot.message = Some(error.safe_message().into());
                });
                Err(error)
            }
        }
    }

    pub async fn set_microphone_muted(
        self: &Arc<Self>,
        muted: bool,
        live: bool,
    ) -> Result<VideoSnapshot, StudioError> {
        self.ensure_video_enabled()?;
        let phase = self.snapshot().phase;
        if !live
            && !matches!(
                phase,
                VideoPhase::Prepared | VideoPhase::NeedsPreview | VideoPhase::NeedsAttention
            )
        {
            return Err(StudioError::Video("VIDEO_NOT_PREPARED"));
        }
        let microphone = self
            .selected_source(VideoSourceRole::Microphone)
            .ok_or(StudioError::Video("CAPTURE_TARGET_MISSING"))?;
        self.transport
            .video_set_input_mute(&microphone.uuid, muted)
            .await?;
        let readback = self.transport.video_input_mute(&microphone.uuid).await?;
        if readback != muted {
            self.mutate_snapshot(|snapshot| {
                snapshot.phase = VideoPhase::Uncertain;
                snapshot.message =
                    Some("マイクのミュート状態を確認できません。OBS を表示してください。".into());
            });
            return Err(StudioError::Video("MICROPHONE_MUTE_UNVERIFIED"));
        }
        self.mutate_snapshot(|snapshot| snapshot.microphone_muted = Some(readback));
        Ok(self.snapshot())
    }

    pub async fn before_start(self: &Arc<Self>) -> Result<Option<ObsSceneRef>, StudioError> {
        if !self.config.load().studio.video.enabled {
            return Ok(None);
        }
        let snapshot = self.snapshot();
        if snapshot.phase != VideoPhase::Prepared {
            return Err(StudioError::Video("VIDEO_NOT_PREPARED"));
        }
        if snapshot.previewed_revision.unwrap_or_default() < snapshot.selection_revision {
            return Err(StudioError::Video("PREVIEW_REQUIRED"));
        }
        let preview_matches_connection = {
            let state = self.state.lock();
            state.preview_epoch.is_some() && state.preview_epoch == state.connection_epoch
        };
        if !preview_matches_connection {
            return Err(StudioError::Video("PREVIEW_REQUIRED"));
        }
        if let Err(error) = self.verify_prepared().await {
            let phase = prepare_error_phase(error.code());
            self.mutate_snapshot(|snapshot| {
                snapshot.phase = phase;
                snapshot.operation = VideoOperationSnapshot::Failed {
                    code: error.code().into(),
                    previous_preserved: true,
                };
                snapshot.previewed_revision = None;
                snapshot.preview = VideoPreviewStatus::Failed {
                    code: error.code().into(),
                };
                snapshot.message = Some(error.safe_message().into());
            });
            return Err(error);
        }
        let wrapper = snapshot
            .composition
            .wrapper_scene
            .ok_or(StudioError::Video("VIDEO_NOT_PREPARED"))?;
        let current = self.transport.video_current_scene().await?;
        let original = if current.uuid == wrapper.uuid {
            snapshot
                .composition
                .base_scene
                .clone()
                .unwrap_or_else(|| ObsSceneRef {
                    uuid: current.uuid.clone(),
                    name: current.name.clone(),
                })
        } else {
            ObsSceneRef {
                uuid: current.uuid,
                name: current.name,
            }
        };
        self.state.lock().awaiting_program_scene = Some(wrapper.name.clone());
        if let Err(error) = self.transport.video_set_current_scene(&wrapper.uuid).await {
            self.state.lock().awaiting_program_scene = None;
            return Err(error);
        }
        let readback = self.transport.video_current_scene().await?;
        if readback.uuid != wrapper.uuid {
            let _ = self.transport.video_set_current_scene(&original.uuid).await;
            self.state.lock().awaiting_program_scene = None;
            return Err(StudioError::Video("RESTORE_SCENE_FAILED"));
        }
        {
            let mut state = self.state.lock();
            state.original_program_scene = Some(original.clone());
            state.start_original_scene = Some(original.clone());
            state.scene_changed_by_user = false;
        }
        Ok(Some(original))
    }

    pub async fn cancel_start(&self) {
        let wrapper = self.snapshot().composition.wrapper_scene;
        let original = self.state.lock().start_original_scene.clone();
        if let (Some(wrapper), Some(original)) = (wrapper, original) {
            if self
                .transport
                .video_current_scene()
                .await
                .ok()
                .is_some_and(|scene| scene.uuid == wrapper.uuid)
            {
                let _ = self.transport.video_set_current_scene(&original.uuid).await;
            }
        }
        self.state.lock().start_original_scene = None;
    }

    pub async fn after_stop(self: &Arc<Self>) -> Result<(), StudioError> {
        let (original, changed, wrapper) = {
            let state = self.state.lock();
            (
                state.start_original_scene.clone(),
                state.scene_changed_by_user,
                state.snapshot.composition.wrapper_scene.clone(),
            )
        };
        if !changed {
            if let (Some(original), Some(wrapper)) = (original, wrapper) {
                if self
                    .transport
                    .video_current_scene()
                    .await
                    .ok()
                    .is_some_and(|scene| scene.uuid == wrapper.uuid)
                {
                    self.transport
                        .video_set_current_scene(&original.uuid)
                        .await?;
                    let readback = self.transport.video_current_scene().await?;
                    if readback.uuid != original.uuid {
                        return Err(StudioError::Video("RESTORE_SCENE_FAILED"));
                    }
                    self.mutate_snapshot(|snapshot| {
                        snapshot.message = Some("元のシーンへ戻しました。".into());
                    });
                }
            }
        }
        self.state.lock().start_original_scene = None;
        if self.config.load().studio.video.disable_requested {
            self.restore_v2().await?;
        }
        Ok(())
    }

    pub fn on_current_scene_changed(&self, scene_name: &str) {
        let mut state = self.state.lock();
        if state.awaiting_program_scene.as_deref() == Some(scene_name) {
            state.awaiting_program_scene = None;
            return;
        }
        let Some(wrapper) = state.snapshot.composition.wrapper_scene.clone() else {
            return;
        };
        if state.start_original_scene.is_some() && scene_name != wrapper.name {
            state.scene_changed_by_user = true;
            state.snapshot.phase = VideoPhase::NeedsAttention;
            state.snapshot.message =
                Some("OBS で配信シーンが変更されました。自動では戻しません。".into());
        }
    }

    pub fn can_disable_studio(&self) -> Result<(), StudioError> {
        let snapshot = self.snapshot();
        if self.config.load().studio.video.enabled
            && (snapshot.composition.prepared || snapshot.disable_requested)
        {
            return Err(StudioError::Video("STUDIO_DISABLE_PENDING_STREAM_STOP"));
        }
        Ok(())
    }

    async fn prepare_inner(
        self: &Arc<Self>,
        video: &VideoConfig,
        purpose: VideoPurpose,
        base_config: &ObsSceneRef,
        primary_config: &ObsManagedSourceRef,
        migration_accepted: bool,
    ) -> Result<(ObsSceneRef, VideoCompositionJournal, PreviewFrame), StudioError> {
        let adapter = input_kind_for(purpose, VideoSourceRole::Primary)
            .ok_or(StudioError::Video("VIDEO_UNSUPPORTED"))?;
        let base_live = self
            .transport
            .video_scene(&base_config.uuid)
            .await?
            .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?;
        let primary_live = self
            .transport
            .video_input(&primary_config.uuid)
            .await?
            .ok_or(StudioError::Video("SOURCE_MISSING"))?;
        if primary_live.kind != adapter.kind {
            return Err(StudioError::Video("SOURCE_KIND_MISMATCH"));
        }
        self.verify_embedded_audio(&primary_live.uuid, adapter)
            .await?;
        let mut microphone_outside_base = None;
        if let Some(microphone) = &video.microphone {
            let live = self
                .transport
                .video_input(&microphone.uuid)
                .await?
                .ok_or(StudioError::Video("SOURCE_MISSING"))?;
            let mic_adapter = input_kind_for(purpose, VideoSourceRole::Microphone)
                .ok_or(StudioError::Video("VIDEO_UNSUPPORTED"))?;
            if live.kind != mic_adapter.kind {
                return Err(StudioError::Video("SOURCE_KIND_MISMATCH"));
            }
            self.ensure_no_duplicate_audio(&base_config.uuid, &live, mic_adapter)
                .await?;
            if !self
                .scene_contains_nested_source(
                    &base_config.uuid,
                    &microphone.uuid,
                    &mut HashSet::new(),
                )
                .await?
            {
                microphone_outside_base = Some(microphone);
            }
        }

        let inputs = self.transport.video_list_inputs().await?;
        let (image_sources, image_journals) =
            self.resolve_image_sources(&video_config_snapshot(&self.config), &inputs)?;
        let comment_source = inputs
            .iter()
            .filter(|input| {
                input.name == self.config.load().obs.source_name && input.kind == "browser_source"
            })
            .collect::<Vec<_>>();
        let comment_source = if comment_source.len() == 1 {
            Some(comment_source[0].uuid.clone())
        } else {
            None
        };

        let mut desired_sources = vec![primary_config.uuid.clone()];
        if let Some(overlay) = &video.camera_overlay {
            desired_sources.push(overlay.uuid.clone());
        }
        desired_sources.extend(image_sources.iter().map(|input| input.uuid.clone()));
        if let Some(comment) = &comment_source {
            desired_sources.push(comment.clone());
        }
        if let Some(microphone) = microphone_outside_base {
            desired_sources.push(microphone.uuid.clone());
        }
        desired_sources.sort();
        desired_sources.dedup();

        let migration = self
            .find_migration_sources(
                &base_config.uuid,
                image_sources
                    .iter()
                    .map(|input| input.uuid.as_str())
                    .chain(comment_source.iter().map(String::as_str))
                    .collect::<Vec<_>>(),
            )
            .await?;
        if migration.nested_conflict {
            return Err(StudioError::Video("BASE_SCENE_NESTED_CONFLICT"));
        }
        if migration.ambiguous {
            #[cfg(debug_assertions)]
            eprintln!("[nicoflow] video migration marked a base scene item as ambiguous");
            return Err(StudioError::Video("AMBIGUOUS_BASE_SCENE_ITEM"));
        }
        if !migration.items.is_empty() && !migration_accepted {
            self.mutate_snapshot(|snapshot| {
                snapshot.phase = VideoPhase::NeedsAttention;
                snapshot.message =
                    Some("既存の画像・コメントを専用シーンへ移す確認が必要です。".into());
            });
            return Err(StudioError::Video("SCENE_MIGRATION_REQUIRED"));
        }

        let wrapper = self.resolve_or_prepare_wrapper(base_config).await?;
        self.ensure_base_graph_safe(&base_live, &wrapper).await?;

        let composition = VideoCompositionJournal {
            operation_id: Uuid::new_v4().to_string(),
            base_scene: Some(base_config.clone()),
            wrapper_scene: Some(wrapper.clone()),
            original_program_scene: Some(ObsSceneRef {
                uuid: self.transport.video_current_scene().await?.uuid,
                name: self.transport.video_current_scene().await?.name,
            }),
            scene_items: migration.items.clone(),
            image_slots: image_journals,
            restored: false,
        };
        self.journal.save_composition(&composition)?;
        let apply = VideoApplyJournal {
            operation_id: composition.operation_id.clone(),
            phase: "applying".into(),
            base_scene: base_config.clone(),
            wrapper_scene: wrapper.clone(),
            original_program_scene: composition
                .original_program_scene
                .clone()
                .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?,
            created_wrapper: self
                .config
                .load()
                .studio
                .video
                .wrapper_scene
                .as_ref()
                .map_or(true, |scene| scene.uuid != wrapper.uuid),
            created_inputs: Vec::new(),
            staged_inputs: self.journal.load_selection()?.entries,
            scene_items: migration.items.clone(),
            image_slots: composition.image_slots.clone(),
        };
        self.journal.save_apply(&apply)?;

        let prepare_result = self
            .compose_wrapper(
                video,
                &wrapper,
                base_config,
                primary_config,
                &desired_sources,
                &image_sources,
                comment_source.as_deref(),
                microphone_outside_base,
                &migration.items,
            )
            .await;
        if let Err(error) = prepare_result {
            let rollback = self.rollback_prepare(&apply, &composition, &wrapper).await;
            if rollback.is_err() {
                return Err(StudioError::Video("PREPARE_ROLLBACK_FAILED"));
            }
            let _ = self.journal.clear_apply();
            let _ = self.journal.clear_composition();
            crate::config::save_to(&self.config_path, &self.config.load_full())
                .map_err(|error| StudioError::ConfigWriteFailed(error.to_string()))?;
            return Err(error);
        }

        let revision = self.snapshot().selection_revision;
        let preview = match self.capture_preview(&wrapper, revision).await {
            Ok(preview) => preview,
            Err(error) => {
                let rollback = self.rollback_prepare(&apply, &composition, &wrapper).await;
                if rollback.is_err() {
                    return Err(StudioError::Video("PREPARE_ROLLBACK_FAILED"));
                }
                let _ = self.journal.clear_apply();
                let _ = self.journal.clear_composition();
                return Err(error);
            }
        };
        if let Err(error) = self.update_studio_config(|studio| {
            studio.video.wrapper_scene = Some(wrapper.clone());
            studio.video.base_scene = Some(base_config.clone());
            for slot in &mut studio.image_slots {
                slot.scene_name = wrapper.name.clone();
            }
        }) {
            let rollback = self.rollback_prepare(&apply, &composition, &wrapper).await;
            if rollback.is_err() {
                return Err(StudioError::Video("PREPARE_ROLLBACK_FAILED"));
            }
            let _ = self.journal.clear_apply();
            let _ = self.journal.clear_composition();
            return Err(error);
        }
        self.journal.clear_apply()?;
        Ok((wrapper, composition, preview))
    }

    #[allow(clippy::too_many_arguments)]
    async fn compose_wrapper(
        self: &Arc<Self>,
        video: &VideoConfig,
        wrapper: &ObsSceneRef,
        base: &ObsSceneRef,
        primary: &ObsManagedSourceRef,
        desired_sources: &[String],
        image_sources: &[VideoInputInfo],
        comment_source: Option<&str>,
        microphone_outside_base: Option<&ObsManagedSourceRef>,
        migrations: &[SceneItemJournal],
    ) -> Result<(), StudioError> {
        let mut items = self.transport.video_scene_items(&wrapper.uuid).await?;
        let orphaned_sources = self.state.lock().orphaned_sources.clone();
        for orphan in orphaned_sources {
            while let Some(item) = items.iter().find(|item| item.source_uuid == orphan) {
                self.transport
                    .video_remove_scene_item(&wrapper.uuid, item.item_id)
                    .await?;
                items = self.transport.video_scene_items(&wrapper.uuid).await?;
            }
            if self.transport.video_input(&orphan).await?.is_some()
                && !desired_sources.iter().any(|source| source == &orphan)
            {
                #[cfg(debug_assertions)]
                eprintln!("[nicoflow] removing managed video input after role replacement");
                self.transport.video_remove_input(&orphan).await?;
            }
        }
        self.state.lock().orphaned_sources.clear();

        for migration in migrations {
            while let Some(item) = items
                .iter()
                .find(|item| item.source_uuid == migration.source_uuid)
            {
                self.transport
                    .video_remove_scene_item(&wrapper.uuid, item.item_id)
                    .await?;
                items = self.transport.video_scene_items(&wrapper.uuid).await?;
            }
            let wrapper_item_id = self
                .transport
                .video_create_scene_item(&wrapper.uuid, &migration.source_uuid, migration.enabled)
                .await?;
            self.transport
                .video_set_scene_item_transform(
                    &wrapper.uuid,
                    wrapper_item_id,
                    &migration.transform,
                )
                .await?;
            self.transport
                .video_remove_scene_item(&migration.original_scene.uuid, migration.original_item_id)
                .await?;
        }
        items = self.transport.video_scene_items(&wrapper.uuid).await?;

        // The configured wrapper is exclusively managed by NicoFlow. Remove stale
        // scene-item references from previous selections without deleting their
        // source inputs, which may still be used by the user's other scenes.
        let desired_wrapper_sources = desired_sources
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(base.uuid.as_str()))
            .collect::<HashSet<_>>();
        let stale_item_ids = items
            .iter()
            .filter(|item| !desired_wrapper_sources.contains(item.source_uuid.as_str()))
            .map(|item| item.item_id)
            .collect::<Vec<_>>();
        let removed_stale_items = !stale_item_ids.is_empty();
        for item_id in stale_item_ids {
            self.transport
                .video_remove_scene_item(&wrapper.uuid, item_id)
                .await?;
        }
        if removed_stale_items {
            items = self.transport.video_scene_items(&wrapper.uuid).await?;
        }

        let base_items = items
            .iter()
            .filter(|item| item.source_uuid == base.uuid)
            .collect::<Vec<_>>();
        if base_items.len() > 1 {
            #[cfg(debug_assertions)]
            eprintln!("[nicoflow] wrapper contains more than one configured base scene item");
            return Err(StudioError::Video("AMBIGUOUS_BASE_SCENE_ITEM"));
        }
        let base_item_id = if let Some(item) = base_items.first() {
            item.item_id
        } else {
            self.transport
                .video_create_scene_item(&wrapper.uuid, &base.uuid, true)
                .await?
        };

        let mut order = vec![base.uuid.clone()];
        for migration in migrations {
            self.ensure_item(&wrapper.uuid, &migration.source_uuid, &items)
                .await?;
        }
        items = self.transport.video_scene_items(&wrapper.uuid).await?;
        let primary_item_id = self
            .ensure_item(&wrapper.uuid, &primary.uuid, &items)
            .await?;
        order.push(primary.uuid.clone());
        if let Some(overlay) = &video.camera_overlay {
            self.ensure_item(&wrapper.uuid, &overlay.uuid, &items)
                .await?;
            order.push(overlay.uuid.clone());
        }
        for image in image_sources {
            self.ensure_item(&wrapper.uuid, &image.uuid, &items).await?;
            order.push(image.uuid.clone());
        }
        if let Some(comment) = comment_source {
            self.ensure_item(&wrapper.uuid, comment, &items).await?;
            order.push(comment.to_owned());
        }
        if let Some(microphone) = microphone_outside_base {
            self.ensure_item(&wrapper.uuid, &microphone.uuid, &items)
                .await?;
            order.push(microphone.uuid.clone());
        }

        let canvas = self.transport.video_canvas_size().await?;
        self.apply_contain_transform(&wrapper.uuid, base_item_id, &canvas)
            .await?;
        self.apply_contain_transform(&wrapper.uuid, primary_item_id, &canvas)
            .await?;
        if let Some(overlay) = &video.camera_overlay {
            let item_id = self
                .item_id_for_source(&wrapper.uuid, &overlay.uuid)
                .await?;
            self.apply_overlay_transform(
                &wrapper.uuid,
                item_id,
                &canvas,
                video.camera_overlay_preset,
            )
            .await?;
        }
        self.apply_order(&wrapper.uuid, &order).await?;
        self.verify_wrapper_items(&wrapper.uuid, &order).await?;
        Ok(())
    }

    async fn ensure_item(
        &self,
        scene_uuid: &str,
        source_uuid: &str,
        items: &[VideoSceneItem],
    ) -> Result<i64, StudioError> {
        let matches = items
            .iter()
            .filter(|item| item.source_uuid == source_uuid)
            .collect::<Vec<_>>();
        if matches.len() > 1 {
            #[cfg(debug_assertions)]
            eprintln!(
                "[nicoflow] wrapper contains duplicate items for managed source {}",
                &source_uuid[..source_uuid.len().min(8)]
            );
            return Err(StudioError::Video("AMBIGUOUS_BASE_SCENE_ITEM"));
        }
        if let Some(item) = matches.first() {
            Ok(item.item_id)
        } else {
            self.transport
                .video_create_scene_item(scene_uuid, source_uuid, true)
                .await
        }
    }

    async fn apply_order(&self, scene_uuid: &str, desired: &[String]) -> Result<(), StudioError> {
        for (index, source_uuid) in desired.iter().enumerate() {
            let item_id = self.item_id_for_source(scene_uuid, source_uuid).await?;
            self.transport
                .video_set_scene_item_index(scene_uuid, item_id, index as i64)
                .await?;
        }
        Ok(())
    }

    async fn verify_wrapper_items(
        &self,
        scene_uuid: &str,
        desired: &[String],
    ) -> Result<(), StudioError> {
        let items = self.transport.video_scene_items(scene_uuid).await?;
        for source_uuid in desired {
            let matches = items
                .iter()
                .filter(|item| item.source_uuid == *source_uuid)
                .count();
            if matches != 1 {
                return Err(StudioError::Video("SCENE_ITEM_MISSING"));
            }
        }
        let mut ordered = items;
        ordered.sort_by_key(|item| item.index);
        let actual = ordered
            .iter()
            .map(|item| item.source_uuid.as_str())
            .collect::<Vec<_>>();
        if actual != desired.iter().map(String::as_str).collect::<Vec<_>>() {
            return Err(StudioError::Video("SCENE_ORDER_UNVERIFIED"));
        }
        Ok(())
    }

    async fn item_id_for_source(
        &self,
        scene_uuid: &str,
        source_uuid: &str,
    ) -> Result<i64, StudioError> {
        let items = self.transport.video_scene_items(scene_uuid).await?;
        let matches = items
            .iter()
            .filter(|item| item.source_uuid == source_uuid)
            .collect::<Vec<_>>();
        if matches.len() == 1 {
            Ok(matches[0].item_id)
        } else {
            Err(StudioError::Video("SOURCE_MISSING"))
        }
    }

    async fn apply_contain_transform(
        &self,
        scene_uuid: &str,
        item_id: i64,
        canvas: &CanvasSize,
    ) -> Result<(), StudioError> {
        let current = self
            .transport
            .video_scene_item_transform(scene_uuid, item_id)
            .await?;
        let scale_x = canvas.width as f32 / current.source_width.max(1.0);
        let scale_y = canvas.height as f32 / current.source_height.max(1.0);
        let scale = scale_x.min(scale_y);
        let transform = ObsTransform {
            position_x: canvas.width as f32 / 2.0,
            position_y: canvas.height as f32 / 2.0,
            scale_x: scale,
            scale_y: scale,
            rotation: 0.0,
            alignment: 0,
            bounds_type: "OBS_BOUNDS_NONE".into(),
            bounds_alignment: 0,
            bounds_width: None,
            bounds_height: None,
            crop_left: 0,
            crop_right: 0,
            crop_top: 0,
            crop_bottom: 0,
            source_width: current.source_width,
            source_height: current.source_height,
        };
        self.transport
            .video_set_scene_item_transform(scene_uuid, item_id, &transform)
            .await?;
        let readback = self
            .transport
            .video_scene_item_transform(scene_uuid, item_id)
            .await?;
        verify_none_bounds_readback(&readback)?;
        Ok(())
    }

    async fn apply_overlay_transform(
        &self,
        scene_uuid: &str,
        item_id: i64,
        canvas: &CanvasSize,
        preset: CameraOverlayPreset,
    ) -> Result<(), StudioError> {
        let current = self
            .transport
            .video_scene_item_transform(scene_uuid, item_id)
            .await?;
        let target_width = canvas.width as f32 * 0.2;
        let target_height =
            target_width * current.source_height.max(1.0) / current.source_width.max(1.0);
        let margin_x = canvas.width as f32 * 0.02;
        let margin_y = canvas.height as f32 * 0.02;
        let (x, y) = match preset {
            CameraOverlayPreset::TopLeft => (margin_x, margin_y),
            CameraOverlayPreset::TopRight => (canvas.width as f32 - margin_x, margin_y),
            CameraOverlayPreset::BottomLeft => (margin_x, canvas.height as f32 - margin_y),
            CameraOverlayPreset::BottomRight => (
                canvas.width as f32 - margin_x,
                canvas.height as f32 - margin_y,
            ),
        };
        let transform = ObsTransform {
            position_x: x,
            position_y: y,
            scale_x: target_width / current.source_width.max(1.0),
            scale_y: target_height / current.source_height.max(1.0),
            rotation: 0.0,
            alignment: 0,
            bounds_type: "OBS_BOUNDS_NONE".into(),
            bounds_alignment: 0,
            bounds_width: None,
            bounds_height: None,
            crop_left: 0,
            crop_right: 0,
            crop_top: 0,
            crop_bottom: 0,
            source_width: current.source_width,
            source_height: current.source_height,
        };
        self.transport
            .video_set_scene_item_transform(scene_uuid, item_id, &transform)
            .await
    }

    async fn capture_preview(
        self: &Arc<Self>,
        wrapper: &ObsSceneRef,
        revision: u64,
    ) -> Result<PreviewFrame, StudioError> {
        let original = self.transport.video_current_scene().await?;
        if original.uuid != wrapper.uuid {
            self.state.lock().awaiting_program_scene = Some(wrapper.name.clone());
            self.transport
                .video_set_current_scene(&wrapper.uuid)
                .await?;
            tokio::time::sleep(PREVIEW_SETTLE_DELAY).await;
        }
        let data_url = self
            .transport
            .video_screenshot_data_url(&wrapper.uuid)
            .await;
        if original.uuid != wrapper.uuid {
            let restore = self.transport.video_set_current_scene(&original.uuid).await;
            if restore.is_err() {
                return Err(StudioError::Video("RESTORE_SCENE_FAILED"));
            }
        }
        let data_url = data_url.map_err(|_| StudioError::Video("VIDEO_PREVIEW_FAILED"))?;
        validate_preview_frame(&data_url)?;
        let frame = PreviewFrame {
            data_url,
            captured_at: now_rfc3339(),
        };
        {
            let mut state = self.state.lock();
            if state.connection_epoch.is_some() {
                state.preview_epoch = state.connection_epoch;
                state.last_preview = Some((Instant::now(), frame.clone()));
                state.snapshot.previewed_revision = Some(revision);
                state.snapshot.preview = VideoPreviewStatus::Fresh { revision };
                state.snapshot.phase = VideoPhase::Prepared;
                state.snapshot.message = Some("プレビューを確認しました。".into());
            }
        }
        Ok(frame)
    }

    async fn resolve_or_prepare_wrapper(
        self: &Arc<Self>,
        base: &ObsSceneRef,
    ) -> Result<ObsSceneRef, StudioError> {
        let configured = self.config.load().studio.video.wrapper_scene.clone();
        if let Some(wrapper) = configured {
            if wrapper.uuid != base.uuid
                && self.transport.video_scene(&wrapper.uuid).await?.is_some()
            {
                return Ok(wrapper);
            }
        }
        let existing = self.transport.video_list_scenes().await?;
        for _ in 0..8 {
            let name = format!("NicoFlow Studio - {}", short_suffix());
            if existing.iter().all(|scene| scene.name != name) {
                return self
                    .transport
                    .video_create_scene(&name)
                    .await
                    .map(|scene| ObsSceneRef {
                        uuid: scene.uuid,
                        name: scene.name,
                    });
            }
        }
        Err(StudioError::Video("VIDEO_NAME_COLLISION"))
    }

    async fn ensure_base_graph_safe(
        &self,
        base: &VideoSceneInfo,
        wrapper: &ObsSceneRef,
    ) -> Result<(), StudioError> {
        if base.uuid == wrapper.uuid {
            return Err(StudioError::Video("BASE_SCENE_CYCLE"));
        }
        let mut visited = HashSet::new();
        self.walk_scene_graph(&base.uuid, wrapper, &mut visited)
            .await
    }

    async fn walk_scene_graph(
        &self,
        scene_uuid: &str,
        wrapper: &ObsSceneRef,
        visited: &mut HashSet<String>,
    ) -> Result<(), StudioError> {
        if !visited.insert(scene_uuid.into()) {
            return Ok(());
        }
        let items = self.transport.video_scene_items(scene_uuid).await?;
        for item in items {
            if item.source_uuid == wrapper.uuid {
                return Err(StudioError::Video("BASE_SCENE_CYCLE"));
            }
            if item.is_group {
                Box::pin(self.walk_group_graph(&item.source_name, wrapper, visited)).await?;
            } else if matches_scene_source(&item) {
                Box::pin(self.walk_scene_graph(&item.source_uuid, wrapper, visited)).await?;
            }
        }
        Ok(())
    }

    async fn walk_group_graph(
        &self,
        group_name: &str,
        wrapper: &ObsSceneRef,
        visited: &mut HashSet<String>,
    ) -> Result<(), StudioError> {
        let key = format!("group:{group_name}");
        if !visited.insert(key) {
            return Ok(());
        }
        for item in self.transport.video_group_items(group_name).await? {
            if item.source_uuid == wrapper.uuid {
                return Err(StudioError::Video("BASE_SCENE_CYCLE"));
            }
            if item.is_group {
                Box::pin(self.walk_group_graph(&item.source_name, wrapper, visited)).await?;
            } else if matches_scene_source(&item) {
                Box::pin(self.walk_scene_graph(&item.source_uuid, wrapper, visited)).await?;
            }
        }
        Ok(())
    }

    async fn find_migration_sources(
        &self,
        base_uuid: &str,
        sources: Vec<&str>,
    ) -> Result<MigrationScan, StudioError> {
        let mut scan = MigrationScan::default();
        let mut seen = HashSet::new();
        for source_uuid in sources {
            if !seen.insert(source_uuid.to_owned()) {
                continue;
            }
            let direct = self
                .transport
                .video_scene_items(base_uuid)
                .await?
                .into_iter()
                .filter(|item| item.source_uuid == source_uuid)
                .collect::<Vec<_>>();
            if direct.len() > 1 {
                scan.ambiguous = true;
            } else if let Some(item) = direct.into_iter().next() {
                let transform = self
                    .transport
                    .video_scene_item_transform(base_uuid, item.item_id)
                    .await?;
                scan.items.push(SceneItemJournal {
                    source_uuid: source_uuid.to_owned(),
                    source_name: item.source_name,
                    original_scene: ObsSceneRef {
                        uuid: base_uuid.into(),
                        name: self
                            .transport
                            .video_scene(base_uuid)
                            .await?
                            .map(|scene| scene.name)
                            .unwrap_or_default(),
                    },
                    original_item_id: item.item_id,
                    original_index: item.index,
                    transform,
                    enabled: item.enabled,
                });
                continue;
            }
            if self
                .scene_contains_nested_source(base_uuid, source_uuid, &mut HashSet::new())
                .await?
            {
                scan.nested_conflict = true;
            }
        }
        Ok(scan)
    }

    async fn scene_contains_nested_source(
        &self,
        scene_uuid: &str,
        source_uuid: &str,
        visited: &mut HashSet<String>,
    ) -> Result<bool, StudioError> {
        if !visited.insert(scene_uuid.into()) {
            return Ok(false);
        }
        for item in self.transport.video_scene_items(scene_uuid).await? {
            if item.source_uuid == source_uuid {
                return Ok(true);
            }
            if item.is_group {
                if Box::pin(self.group_contains_nested_source(
                    &item.source_name,
                    source_uuid,
                    visited,
                ))
                .await?
                {
                    return Ok(true);
                }
            } else if matches_scene_source(&item)
                && Box::pin(self.scene_contains_nested_source(
                    &item.source_uuid,
                    source_uuid,
                    visited,
                ))
                .await?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn group_contains_nested_source(
        &self,
        group_name: &str,
        source_uuid: &str,
        visited: &mut HashSet<String>,
    ) -> Result<bool, StudioError> {
        let key = format!("group:{group_name}");
        if !visited.insert(key) {
            return Ok(false);
        }
        for item in self.transport.video_group_items(group_name).await? {
            if item.source_uuid == source_uuid {
                return Ok(true);
            }
            if item.is_group {
                if Box::pin(self.group_contains_nested_source(
                    &item.source_name,
                    source_uuid,
                    visited,
                ))
                .await?
                {
                    return Ok(true);
                }
            } else if matches_scene_source(&item)
                && Box::pin(self.scene_contains_nested_source(
                    &item.source_uuid,
                    source_uuid,
                    visited,
                ))
                .await?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn verify_embedded_audio(
        &self,
        input_uuid: &str,
        adapter: VideoInputAdapter,
    ) -> Result<(), StudioError> {
        if !adapter.disable_embedded_audio {
            return Ok(());
        }
        let settings = self.transport.video_input_settings(input_uuid).await?;
        if let Some(setting) = adapter.embedded_audio_setting {
            if settings.get(setting).and_then(Value::as_bool) == Some(false) {
                return Ok(());
            }
            let mut next = settings;
            set_json_value(&mut next, setting, json!(false));
            self.transport
                .video_set_input_settings(input_uuid, next.clone())
                .await?;
            let readback = self.transport.video_input_settings(input_uuid).await?;
            if readback.get(setting).and_then(Value::as_bool) != Some(false) {
                return Err(StudioError::Video("EMBEDDED_AUDIO_UNVERIFIED"));
            }
        } else {
            self.transport
                .video_set_input_mute(input_uuid, true)
                .await?;
            if !self.transport.video_input_mute(input_uuid).await? {
                return Err(StudioError::Video("EMBEDDED_AUDIO_UNVERIFIED"));
            }
        }
        Ok(())
    }

    async fn ensure_no_duplicate_audio(
        &self,
        base_scene_uuid: &str,
        microphone: &VideoInputInfo,
        adapter: VideoInputAdapter,
    ) -> Result<(), StudioError> {
        let property = adapter
            .target_property
            .ok_or(StudioError::Video("VIDEO_TARGET_PROPERTY_MISSING"))?;
        let target = self
            .transport
            .video_input_settings(&microphone.uuid)
            .await?
            .get(property)
            .cloned();
        let Some(target) = target else {
            return Ok(());
        };
        let scenes = self.transport.video_list_scenes().await?;
        let wrapper_scene_uuid = self
            .config
            .load()
            .studio
            .video
            .wrapper_scene
            .as_ref()
            .map(|wrapper| wrapper.uuid.clone());
        for input in self.transport.video_list_inputs().await? {
            if input.uuid == microphone.uuid || input.kind != adapter.kind {
                continue;
            }
            let settings = self.transport.video_input_settings(&input.uuid).await?;
            if settings.get(property) != Some(&target)
                || self.transport.video_input_mute(&input.uuid).await?
            {
                continue;
            }

            let in_base_scene = self
                .scene_contains_nested_source(base_scene_uuid, &input.uuid, &mut HashSet::new())
                .await?;
            let in_wrapper_scene = match wrapper_scene_uuid.as_deref() {
                Some(uuid) => {
                    self.scene_contains_nested_source(uuid, &input.uuid, &mut HashSet::new())
                        .await?
                }
                None => false,
            };
            let mut attached_to_scene = false;
            for scene in &scenes {
                if self
                    .scene_contains_nested_source(&scene.uuid, &input.uuid, &mut HashSet::new())
                    .await?
                {
                    attached_to_scene = true;
                    break;
                }
            }

            if in_base_scene || in_wrapper_scene || !attached_to_scene {
                return Err(StudioError::Video("DUPLICATE_AUDIO_DEVICE"));
            }
        }
        Ok(())
    }

    async fn verify_prepared(&self) -> Result<(), StudioError> {
        let snapshot = self.snapshot();
        let wrapper = snapshot
            .composition
            .wrapper_scene
            .ok_or(StudioError::Video("VIDEO_NOT_PREPARED"))?;
        let base = snapshot
            .composition
            .base_scene
            .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?;
        self.transport
            .video_scene(&wrapper.uuid)
            .await?
            .ok_or(StudioError::Video("SOURCE_MISSING"))?;
        self.transport
            .video_scene(&base.uuid)
            .await?
            .ok_or(StudioError::Video("SOURCE_MISSING"))?;
        let video = self.config.load().studio.video.clone();
        let mut desired = vec![base.uuid.clone()];
        if let Some(primary) = &video.primary {
            let input = self
                .transport
                .video_input(&primary.uuid)
                .await?
                .ok_or(StudioError::Video("SOURCE_MISSING"))?;
            let adapter = input_kind_for(
                video
                    .purpose
                    .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?,
                VideoSourceRole::Primary,
            )
            .ok_or(StudioError::Video("VIDEO_UNSUPPORTED"))?;
            if input.kind != adapter.kind {
                return Err(StudioError::Video("SOURCE_KIND_MISMATCH"));
            }
            desired.push(primary.uuid.clone());
        }
        if let Some(overlay) = &video.camera_overlay {
            desired.push(overlay.uuid.clone());
        }
        for source in &desired {
            self.item_id_for_source(&wrapper.uuid, source).await?;
        }
        if let Some(microphone) = &video.microphone {
            self.transport
                .video_input(&microphone.uuid)
                .await?
                .ok_or(StudioError::Video("SOURCE_MISSING"))?;
        }
        Ok(())
    }

    async fn probe_capabilities(
        self: &Arc<Self>,
        connection_epoch: u64,
    ) -> Result<(), StudioError> {
        let capabilities = self.transport.video_capabilities().await?;
        let purpose = self.config.load().studio.video.purpose;
        let (supported, reason) = capability_for_purpose(&capabilities, purpose);
        self.mutate_snapshot(|snapshot| {
            snapshot.capabilities = VideoCapabilitySnapshot {
                supported,
                reason_code: reason.map(str::to_owned),
                purpose,
                checked_connection_epoch: Some(connection_epoch),
            };
            if !supported {
                snapshot.phase = if reason == Some("VIDEO_TARGET_CATALOG_UNSAFE") {
                    VideoPhase::NeedsAttention
                } else {
                    VideoPhase::Unsupported
                };
                snapshot.message = Some(
                    reason
                        .map(capability_message)
                        .unwrap_or("この OBS では動画配信を利用できません。")
                        .into(),
                );
            }
        });
        if supported {
            self.sync_config();
        } else {
            return Err(StudioError::Video(reason.unwrap_or("VIDEO_UNSUPPORTED")));
        }
        Ok(())
    }

    async fn rollback_prepare(
        &self,
        apply: &VideoApplyJournal,
        composition: &VideoCompositionJournal,
        wrapper: &ObsSceneRef,
    ) -> Result<(), StudioError> {
        for item in &composition.scene_items {
            let original_items = self
                .transport
                .video_scene_items(&item.original_scene.uuid)
                .await?;
            if !original_items
                .iter()
                .any(|existing| existing.source_uuid == item.source_uuid)
            {
                let item_id = self
                    .transport
                    .video_create_scene_item(
                        &item.original_scene.uuid,
                        &item.source_uuid,
                        item.enabled,
                    )
                    .await?;
                self.transport
                    .video_set_scene_item_transform(
                        &item.original_scene.uuid,
                        item_id,
                        &item.transform,
                    )
                    .await?;
                self.transport
                    .video_set_scene_item_index(
                        &item.original_scene.uuid,
                        item_id,
                        item.original_index,
                    )
                    .await?;
            }
            let wrapper_items = self.transport.video_scene_items(&wrapper.uuid).await?;
            for existing in wrapper_items
                .into_iter()
                .filter(|existing| existing.source_uuid == item.source_uuid)
            {
                self.transport
                    .video_remove_scene_item(&wrapper.uuid, existing.item_id)
                    .await?;
            }
        }
        if apply.created_wrapper && self.transport.video_scene(&wrapper.uuid).await?.is_some() {
            self.transport.video_remove_scene(&wrapper.uuid).await?;
        }
        Ok(())
    }

    async fn restore_v2(self: &Arc<Self>) -> Result<(), StudioError> {
        self.mutate_snapshot(|snapshot| {
            snapshot.phase = VideoPhase::Disabling;
            snapshot.operation = VideoOperationSnapshot::RestoringV2;
            snapshot.message = Some("動画機能を無効にして元のシーン構成へ戻しています。".into());
        });
        let composition = self.journal.load_composition()?;
        if composition.is_none() && !self.snapshot().composition.prepared {
            self.update_video_config(|video| {
                video.enabled = false;
                video.disable_requested = false;
            })?;
            let mut state = self.state.lock();
            state.snapshot.phase = VideoPhase::Disabled;
            state.snapshot.operation = VideoOperationSnapshot::Idle;
            state.snapshot.composition = VideoCompositionSnapshot::default();
            state.snapshot.preview = VideoPreviewStatus::NotRequested;
            state.snapshot.previewed_revision = None;
            state.snapshot.message = None;
            return Ok(());
        }
        let result = self.restore_v2_inner(composition.as_ref()).await;
        match result {
            Ok(()) => {
                self.update_video_config(|video| {
                    video.enabled = false;
                    video.disable_requested = false;
                })?;
                let _ = self.journal.clear_composition();
                let mut state = self.state.lock();
                state.snapshot.phase = VideoPhase::Disabled;
                state.snapshot.operation = VideoOperationSnapshot::Idle;
                state.snapshot.composition = VideoCompositionSnapshot::default();
                state.snapshot.preview = VideoPreviewStatus::NotRequested;
                state.snapshot.previewed_revision = None;
                state.snapshot.message = None;
                Ok(())
            }
            Err(_) => {
                self.mutate_snapshot(|snapshot| {
                    snapshot.phase = VideoPhase::Uncertain;
                    snapshot.operation = VideoOperationSnapshot::Uncertain {
                        code: "DISABLE_ROLLBACK_FAILED".into(),
                    };
                    snapshot.message = Some(
                        "動画の元構成へ戻せませんでした。OBS を表示して確認してください。".into(),
                    );
                });
                Err(StudioError::Video("DISABLE_ROLLBACK_FAILED"))
            }
        }
    }

    async fn restore_v2_inner(
        &self,
        composition: Option<&VideoCompositionJournal>,
    ) -> Result<(), StudioError> {
        let video = self.config.load().studio.video.clone();
        let base = video
            .base_scene
            .clone()
            .or_else(|| composition.and_then(|journal| journal.base_scene.clone()))
            .ok_or(StudioError::Video("BASE_SCENE_REQUIRED"))?;
        if let Some(composition) = composition {
            for item in &composition.scene_items {
                let wrapper = composition
                    .wrapper_scene
                    .as_ref()
                    .ok_or(StudioError::Video("VIDEO_NOT_PREPARED"))?;
                let wrapper_item = self
                    .transport
                    .video_scene_items(&wrapper.uuid)
                    .await?
                    .into_iter()
                    .find(|existing| existing.source_uuid == item.source_uuid);
                let transform = if let Some(wrapper_item) = &wrapper_item {
                    self.transport
                        .video_scene_item_transform(&wrapper.uuid, wrapper_item.item_id)
                        .await?
                } else {
                    item.transform.clone()
                };
                let original_items = self
                    .transport
                    .video_scene_items(&item.original_scene.uuid)
                    .await?;
                if !original_items
                    .iter()
                    .any(|existing| existing.source_uuid == item.source_uuid)
                {
                    let item_id = self
                        .transport
                        .video_create_scene_item(
                            &item.original_scene.uuid,
                            &item.source_uuid,
                            item.enabled,
                        )
                        .await?;
                    self.transport
                        .video_set_scene_item_transform(
                            &item.original_scene.uuid,
                            item_id,
                            &transform,
                        )
                        .await?;
                    self.transport
                        .video_set_scene_item_index(
                            &item.original_scene.uuid,
                            item_id,
                            item.original_index,
                        )
                        .await?;
                }
                if let Some(wrapper_item) = wrapper_item {
                    self.transport
                        .video_remove_scene_item(&wrapper.uuid, wrapper_item.item_id)
                        .await?;
                }
            }
        }

        let wrapper_uuid = video
            .wrapper_scene
            .as_ref()
            .map(|scene| scene.uuid.as_str())
            .or_else(|| {
                composition
                    .and_then(|journal| journal.wrapper_scene.as_ref())
                    .map(|scene| scene.uuid.as_str())
            });
        if let Some(wrapper_uuid) = wrapper_uuid {
            let inputs = self.transport.video_list_inputs().await?;
            let mut sources = self
                .config
                .load()
                .studio
                .image_slots
                .iter()
                .filter_map(|slot| {
                    if let Some(uuid) = &slot.source_uuid {
                        return Some(uuid.clone());
                    }
                    let matches = inputs
                        .iter()
                        .filter(|input| {
                            input.name == slot.source_name && input.kind == "image_source"
                        })
                        .collect::<Vec<_>>();
                    (matches.len() == 1).then(|| matches[0].uuid.clone())
                })
                .collect::<Vec<_>>();
            let comment_name = self.config.load().obs.source_name.clone();
            let comments = inputs
                .iter()
                .filter(|input| input.name == comment_name && input.kind == "browser_source")
                .collect::<Vec<_>>();
            if comments.len() == 1 {
                sources.push(comments[0].uuid.clone());
            }
            sources.dedup();
            for source_uuid in sources {
                if composition.is_some_and(|journal| {
                    journal
                        .scene_items
                        .iter()
                        .any(|item| item.source_uuid == source_uuid)
                }) {
                    continue;
                }
                let wrapper_items = self.transport.video_scene_items(wrapper_uuid).await?;
                let Some(wrapper_item) = wrapper_items
                    .iter()
                    .find(|item| item.source_uuid == source_uuid)
                else {
                    continue;
                };
                let transform = self
                    .transport
                    .video_scene_item_transform(wrapper_uuid, wrapper_item.item_id)
                    .await?;
                let base_items = self.transport.video_scene_items(&base.uuid).await?;
                let base_item_id = if let Some(item) = base_items
                    .iter()
                    .find(|item| item.source_uuid == source_uuid)
                {
                    item.item_id
                } else {
                    self.transport
                        .video_create_scene_item(&base.uuid, &source_uuid, wrapper_item.enabled)
                        .await?
                };
                self.transport
                    .video_set_scene_item_transform(&base.uuid, base_item_id, &transform)
                    .await?;
                self.transport
                    .video_set_scene_item_index(&base.uuid, base_item_id, base_items.len() as i64)
                    .await?;
                self.transport
                    .video_remove_scene_item(wrapper_uuid, wrapper_item.item_id)
                    .await?;
            }
        }

        self.update_studio_config(|current| {
            let restored = composition
                .map(|journal| {
                    journal
                        .image_slots
                        .iter()
                        .map(|slot| (slot.slot_id.as_str(), slot.original_scene_name.as_str()))
                        .collect::<HashMap<_, _>>()
                })
                .unwrap_or_default();
            for slot in &mut current.image_slots {
                slot.scene_name = restored
                    .get(slot.id.as_str())
                    .map(|value| (*value).to_owned())
                    .unwrap_or_else(|| base.name.clone());
            }
            current.video.enabled = false;
            current.video.disable_requested = false;
        })?;
        Ok(())
    }

    fn resolve_image_sources(
        &self,
        video: &VideoConfigSnapshot,
        inputs: &[VideoInputInfo],
    ) -> Result<(Vec<VideoInputInfo>, Vec<ImageSlotJournal>), StudioError> {
        let mut resolved = Vec::new();
        let mut journals = Vec::new();
        for slot in &video.image_slots {
            let input = if let Some(uuid) = &slot.source_uuid {
                inputs
                    .iter()
                    .find(|input| input.uuid == *uuid)
                    .cloned()
                    .ok_or(StudioError::Video("SOURCE_MISSING"))?
            } else {
                let matches = inputs
                    .iter()
                    .filter(|input| input.name == slot.source_name && input.kind == "image_source")
                    .collect::<Vec<_>>();
                if matches.len() != 1 {
                    return Err(StudioError::Video(if matches.is_empty() {
                        "SOURCE_MISSING"
                    } else {
                        "AMBIGUOUS_IMAGE_SOURCE"
                    }));
                }
                matches[0].clone()
            };
            if input.kind != "image_source" {
                return Err(StudioError::Video("SOURCE_KIND_MISMATCH"));
            }
            journals.push(ImageSlotJournal {
                slot_id: slot.id.clone(),
                source_uuid: input.uuid.clone(),
                original_scene_name: slot.scene_name.clone(),
                wrapper_scene_name: slot.scene_name.clone(),
            });
            resolved.push(input);
        }
        Ok((resolved, journals))
    }

    async fn ensure_staged(
        self: &Arc<Self>,
        role: VideoSourceRole,
        purpose: VideoPurpose,
        adapter: VideoInputAdapter,
    ) -> Result<StagedEntry, StudioError> {
        let role_key = role_key(role);
        let existing = { self.catalogs.lock().staged.get(role_key).cloned() };
        if let Some(staged) = existing {
            let input_exists = self
                .transport
                .video_input(&staged.input_uuid)
                .await?
                .is_some();
            if staged.kind == adapter.kind && staged.expires_at > Instant::now() && input_exists {
                return Ok(staged);
            }
            let video = self.config.load().studio.video.clone();
            if input_exists && !video_source_is_configured(&video, &staged.input_uuid) {
                #[cfg(debug_assertions)]
                eprintln!("[nicoflow] removing unconfigured staged video input");
                self.transport
                    .video_remove_input(&staged.input_uuid)
                    .await?;
            }
            self.catalogs.lock().staged.remove(role_key);
            self.save_selection_journal(false)?;
        }
        let staging = {
            let existing = self.catalogs.lock().staging_scene.clone();
            if let Some(scene) = existing {
                if self.transport.video_scene(&scene.uuid).await?.is_some() {
                    scene
                } else {
                    self.create_staging_scene().await?
                }
            } else {
                self.create_staging_scene().await?
            }
        };
        let role_name = match role {
            VideoSourceRole::Primary => purpose_name(purpose),
            VideoSourceRole::CameraOverlay => "Camera Overlay",
            VideoSourceRole::Microphone => "Microphone",
        };
        let name = format!("NicoFlow {role_name} - {}", short_suffix());
        let mut settings = self
            .transport
            .video_input_default_settings(adapter.kind)
            .await?;
        adapter.apply_safe_settings(&mut settings);
        let created = self
            .transport
            .video_create_input(&staging.uuid, &name, adapter.kind, settings)
            .await?;
        let staged = StagedEntry {
            input_uuid: created.input_uuid,
            input_name: created.input_name,
            kind: adapter.kind.into(),
            staging_scene_uuid: staging.uuid,
            expires_at: Instant::now() + CATALOG_TTL,
            adopted: false,
        };
        {
            let mut catalogs = self.catalogs.lock();
            catalogs.staged.insert(role_key.into(), staged.clone());
        }
        self.save_selection_journal(false)?;
        Ok(staged)
    }

    async fn create_staging_scene(&self) -> Result<VideoSceneInfo, StudioError> {
        let scene = self
            .transport
            .video_create_scene(&format!("NicoFlow Setup - {}", short_suffix()))
            .await?;
        self.catalogs.lock().staging_scene = Some(scene.clone());
        Ok(scene)
    }

    fn save_selection_journal(&self, include_adopted: bool) -> Result<(), StudioError> {
        let catalogs = self.catalogs.lock();
        let video = self.config.load().studio.video.clone();
        let entries = catalogs
            .staged
            .values()
            .filter(|entry| {
                include_adopted
                    || !entry.adopted
                    || !video_source_is_configured(&video, &entry.input_uuid)
            })
            .map(|entry| StagedVideoInputJournal {
                input_uuid: entry.input_uuid.clone(),
                input_name: entry.input_name.clone(),
                kind: entry.kind.clone(),
                role: role_from_staged(&catalogs.staged, entry).unwrap_or(VideoSourceRole::Primary),
                staging_scene_uuid: entry.staging_scene_uuid.clone(),
                expires_at_ms: epoch_ms()
                    + entry
                        .expires_at
                        .saturating_duration_since(Instant::now())
                        .as_millis() as u64,
                adopted: entry.adopted,
            })
            .collect();
        self.journal
            .save_selection(&VideoSelectionIntent { entries })
    }

    fn mark_staged_adopted(&self, role: VideoSourceRole, input_uuid: &str) {
        {
            let mut catalogs = self.catalogs.lock();
            if let Some(staged) = catalogs.staged.get_mut(role_key(role)) {
                if staged.input_uuid == input_uuid {
                    staged.adopted = true;
                }
            }
        }
        let _ = self.save_selection_journal(true);
    }

    async fn reconcile_selection_journal(&self) {
        let Ok(intent) = self.journal.load_selection() else {
            return;
        };
        let video = self.config.load().studio.video.clone();
        let mut remaining = Vec::new();
        for entry in intent.entries {
            if video_source_is_configured(&video, &entry.input_uuid) {
                continue;
            }
            let cleanup = match self.transport.video_input(&entry.input_uuid).await {
                Ok(Some(_)) => {
                    #[cfg(debug_assertions)]
                    eprintln!("[nicoflow] reconciling unconfigured staged video input");
                    self.transport.video_remove_input(&entry.input_uuid).await
                }
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            };
            if cleanup.is_err() {
                remaining.push(entry);
            }
        }
        let _ = self
            .journal
            .save_selection(&VideoSelectionIntent { entries: remaining });
    }

    fn update_video_config(
        &self,
        update: impl FnOnce(&mut VideoConfig),
    ) -> Result<(), StudioError> {
        self.update_studio_config(|studio| update(&mut studio.video))
    }

    fn update_studio_config(
        &self,
        update: impl FnOnce(&mut crate::config::StudioConfig),
    ) -> Result<(), StudioError> {
        let _guard = self.config_write_lock.lock();
        let mut next = (*self.config.load_full()).clone();
        update(&mut next.studio);
        next.version = crate::config::CURRENT_VERSION;
        crate::config::validate(&next)
            .map_err(|errors| StudioError::ConfigWriteFailed(format_field_errors(&errors)))?;
        crate::config::save_to(&self.config_path, &next)
            .map_err(|error| StudioError::ConfigWriteFailed(error.to_string()))?;
        self.config.store(Arc::new(next));
        Ok(())
    }

    fn selected_source(&self, role: VideoSourceRole) -> Option<ObsManagedSourceRef> {
        let video = self.config.load().studio.video.clone();
        match role {
            VideoSourceRole::Primary => video.primary,
            VideoSourceRole::CameraOverlay => video.camera_overlay,
            VideoSourceRole::Microphone => video.microphone,
        }
    }

    fn ensure_video_enabled(&self) -> Result<(), StudioError> {
        let config = self.config.load();
        if !config.studio.enabled {
            return Err(StudioError::Disabled);
        }
        if !config.studio.video.enabled {
            return Err(StudioError::Video("VIDEO_DISABLED"));
        }
        if config.studio.video.consent_version.as_deref() != Some(VIDEO_CONSENT_VERSION) {
            return Err(StudioError::Video("VIDEO_CONSENT_REQUIRED"));
        }
        Ok(())
    }

    fn connected_epoch(&self) -> Option<u64> {
        self.state.lock().connection_epoch
    }

    fn base_scene_for_selection(&self, selection_id: &str) -> Result<ObsSceneRef, StudioError> {
        let catalogs = self.catalogs.lock();
        if catalogs
            .base_scenes_expire_at
            .map_or(true, |expires| expires <= Instant::now())
        {
            return Err(StudioError::Video("VIDEO_TARGET_CATALOG_EXPIRED"));
        }
        catalogs
            .base_scenes
            .get(selection_id)
            .cloned()
            .ok_or(StudioError::Video("VIDEO_TARGET_CATALOG_EXPIRED"))
    }

    fn mutate_snapshot(&self, update: impl FnOnce(&mut VideoSnapshot)) {
        update(&mut self.state.lock().snapshot);
    }
}

#[derive(Default)]
struct MigrationScan {
    items: Vec<SceneItemJournal>,
    nested_conflict: bool,
    ambiguous: bool,
}

struct VideoConfigSnapshot {
    image_slots: Vec<crate::config::ImageSlotConfig>,
}

fn video_config_snapshot(config: &Arc<ArcSwap<Config>>) -> VideoConfigSnapshot {
    VideoConfigSnapshot {
        image_slots: config.load().studio.image_slots.clone(),
    }
}

fn initial_snapshot(video: &VideoConfig, studio_enabled: bool) -> VideoSnapshot {
    let mut snapshot = VideoSnapshot::from_config(video);
    if !studio_enabled || !video.enabled {
        snapshot.phase = VideoPhase::Disabled;
        snapshot.capabilities.reason_code = None;
        snapshot.message = None;
    } else if video.consent_version.as_deref() != Some(VIDEO_CONSENT_VERSION) {
        snapshot.phase = VideoPhase::NeedsConsent;
        snapshot.message = Some("カメラ・画面・音声の取得条件を確認してください。".into());
    } else if has_required_selection(video) {
        snapshot.phase = VideoPhase::Ready;
        snapshot.message = Some("映像の対象を選択できます。".into());
    } else {
        snapshot.phase = VideoPhase::NeedsSelection;
        snapshot.message = Some("配信に使うシーンと映像を選択してください。".into());
    }
    snapshot
}

fn selection_snapshot(video: &VideoConfig) -> VideoSelectionSnapshot {
    VideoSelectionSnapshot {
        base_scene: video.base_scene.clone(),
        primary: video.primary.clone(),
        camera_overlay: video.camera_overlay.clone(),
        microphone: video.microphone.clone(),
        camera_overlay_preset: video.camera_overlay_preset,
    }
}

fn has_required_selection(video: &VideoConfig) -> bool {
    video.purpose.is_some() && video.base_scene.is_some() && video.primary.is_some()
}

fn video_source_is_configured(video: &VideoConfig, input_uuid: &str) -> bool {
    [
        video.primary.as_ref(),
        video.camera_overlay.as_ref(),
        video.microphone.as_ref(),
    ]
    .into_iter()
    .flatten()
    .any(|source| source.uuid == input_uuid)
}

fn validate_ready_for_prepare(video: &VideoConfig) -> Result<(), StudioError> {
    if video.consent_version.as_deref() != Some(VIDEO_CONSENT_VERSION) {
        return Err(StudioError::Video("VIDEO_CONSENT_REQUIRED"));
    }
    if video.base_scene.is_none() {
        return Err(StudioError::Video("BASE_SCENE_REQUIRED"));
    }
    if video.primary.is_none() {
        return Err(StudioError::Video("CAPTURE_TARGET_MISSING"));
    }
    Ok(())
}

fn prepare_error_phase(code: &str) -> VideoPhase {
    match code {
        "PREPARE_ROLLBACK_FAILED" | "MICROPHONE_MUTE_UNVERIFIED" => VideoPhase::Uncertain,
        "CAPTURE_TARGET_MISSING" | "BASE_SCENE_REQUIRED" => VideoPhase::NeedsSelection,
        "VIDEO_UNSUPPORTED"
        | "VIDEO_OBS_VERSION_UNSUPPORTED"
        | "VIDEO_REQUESTS_MISSING"
        | "VIDEO_PURPOSE_UNSUPPORTED"
        | "SOURCE_UUID_UNAVAILABLE" => VideoPhase::Unsupported,
        "CAPTURE_PERMISSION_REQUIRED"
        | "SOURCE_MISSING"
        | "SOURCE_KIND_MISMATCH"
        | "VIDEO_TARGET_UNCONFIRMED"
        | "SCENE_MIGRATION_REQUIRED"
        | "BASE_SCENE_NESTED_CONFLICT"
        | "AMBIGUOUS_BASE_SCENE_ITEM"
        | "AMBIGUOUS_IMAGE_SOURCE"
        | "GAME_CAPTURE_UNAVAILABLE"
        | "DUPLICATE_AUDIO_DEVICE"
        | "EMBEDDED_AUDIO_UNVERIFIED"
        | "IMAGE_COMPOSITION_LOCKED"
        | "STUDIO_DISABLE_PENDING_STREAM_STOP"
        | "SCENE_CHANGED_BY_USER"
        | "RESTORE_SCENE_FAILED"
        | "VIDEO_PREVIEW_BLACK" => VideoPhase::NeedsAttention,
        "VIDEO_PREVIEW_FAILED" => VideoPhase::NeedsPreview,
        _ => VideoPhase::Failed,
    }
}

fn capability_for_purpose(
    capabilities: &VideoCapabilities,
    purpose: Option<VideoPurpose>,
) -> (bool, Option<&'static str>) {
    if let Err(code) = capabilities.supports_video() {
        return (false, Some(code));
    }
    let Some(purpose) = purpose else {
        return (true, None);
    };
    if !purpose_supported_on(purpose) {
        return (false, Some("VIDEO_PURPOSE_UNSUPPORTED"));
    }
    let Some(adapter) = input_kind_for(purpose, VideoSourceRole::Primary) else {
        return (false, Some("VIDEO_PURPOSE_UNSUPPORTED"));
    };
    if !capabilities
        .input_kinds
        .iter()
        .any(|kind| kind == adapter.kind)
    {
        return (false, Some("VIDEO_INPUT_KIND_MISSING"));
    }
    (true, None)
}

fn capability_message(code: &str) -> &'static str {
    match code {
        "VIDEO_TARGET_CATALOG_UNSAFE" => {
            "macOS の画面・ウィンドウ選択は OBS UI で対象を確定してください。"
        }
        "VIDEO_INPUT_KIND_MISSING" => "必要な映像入力が OBS にありません。OBS を更新してください。",
        "VIDEO_PURPOSE_UNSUPPORTED" => "この環境では選択した配信方法を利用できません。",
        _ => "この OBS では動画配信を利用できません。",
    }
}

fn matches_scene_source(item: &VideoSceneItem) -> bool {
    item.source_type.contains("SCENE") || item.input_kind.as_deref() == Some("scene")
}

fn role_key(role: VideoSourceRole) -> &'static str {
    match role {
        VideoSourceRole::Primary => "primary",
        VideoSourceRole::CameraOverlay => "camera-overlay",
        VideoSourceRole::Microphone => "microphone",
    }
}

fn role_from_staged(
    staged: &HashMap<String, StagedEntry>,
    entry: &StagedEntry,
) -> Option<VideoSourceRole> {
    staged.iter().find_map(|(key, candidate)| {
        (candidate.input_uuid == entry.input_uuid).then_some(match key.as_str() {
            "primary" => VideoSourceRole::Primary,
            "camera-overlay" => VideoSourceRole::CameraOverlay,
            _ => VideoSourceRole::Microphone,
        })
    })
}

fn purpose_name(purpose: VideoPurpose) -> &'static str {
    match purpose {
        VideoPurpose::Camera => "Camera",
        VideoPurpose::Display => "Screen",
        VideoPurpose::Window => "Window",
        VideoPurpose::Game => "Game",
    }
}

fn short_suffix() -> String {
    Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(6)
        .collect::<String>()
        .to_ascii_uppercase()
}

fn validate_preview_frame(data_url: &str) -> Result<(), StudioError> {
    const JPEG_PREFIX: &str = "data:image/jpeg;base64,";
    let encoded = data_url
        .strip_prefix(JPEG_PREFIX)
        .ok_or(StudioError::Video("VIDEO_PREVIEW_FAILED"))?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| StudioError::Video("VIDEO_PREVIEW_FAILED"))?;
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg)
        .map_err(|_| StudioError::Video("VIDEO_PREVIEW_FAILED"))?;
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(StudioError::Video("VIDEO_PREVIEW_FAILED"));
    }

    let non_black = image
        .to_rgb8()
        .pixels()
        .filter(|pixel| {
            let [red, green, blue] = pixel.0;
            (u32::from(red) * 2126 + u32::from(green) * 7152 + u32::from(blue) * 722) / 10_000 > 8
        })
        .count() as u64;
    if non_black.saturating_mul(1_000) < u64::from(width) * u64::from(height) * 5 {
        return Err(StudioError::Video("VIDEO_PREVIEW_BLACK"));
    }
    Ok(())
}

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into())
}

fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn set_json_value(value: &mut Value, key: &str, next: Value) {
    if !value.is_object() {
        *value = json!({});
    }
    value[key] = next;
}

fn verify_none_bounds_readback(transform: &ObsTransform) -> Result<(), StudioError> {
    if transform.bounds_type != "OBS_BOUNDS_NONE" {
        return Err(StudioError::Video("SOURCE_SETTINGS_UNVERIFIED"));
    }
    Ok(())
}

fn json_value_at<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key)
}

fn format_field_errors(errors: &[crate::config::FieldError]) -> String {
    errors
        .iter()
        .map(|error| format!("{}: {}", error.path, error.message))
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ImageFit, ImageSlotConfig, ImageSlotMode, VideoSourceKind};
    use crate::studio::video::transport::{test_screenshot_data_url, MockVideoTransport};

    struct VideoHarness {
        controller: Arc<VideoController>,
        transport: Arc<MockVideoTransport>,
        config: Arc<ArcSwap<Config>>,
        root: PathBuf,
    }

    const BASE_SCENE_UUID: &str = "00000000-0000-4000-8000-000000000010";
    const PRIMARY_UUID: &str = "00000000-0000-4000-8000-000000000001";
    const IMAGE_UUID: &str = "00000000-0000-4000-8000-000000000002";
    const MICROPHONE_UUID: &str = "00000000-0000-4000-8000-000000000004";

    fn microphone_kind() -> &'static str {
        input_kind_for(VideoPurpose::Camera, VideoSourceRole::Microphone)
            .expect("microphone adapter")
            .kind
    }

    fn test_video_config(purpose: VideoPurpose) -> Config {
        let kind =
            source_kind_for_role(purpose, VideoSourceRole::Primary).expect("primary source kind");
        let mut config = Config::default();
        config.studio.enabled = true;
        config.studio.video.enabled = true;
        config.studio.video.consent_version = Some(VIDEO_CONSENT_VERSION.into());
        config.studio.video.consented_at = Some(now_rfc3339());
        config.studio.video.purpose = Some(purpose);
        config.studio.video.base_scene = Some(ObsSceneRef {
            uuid: BASE_SCENE_UUID.into(),
            name: "User Scene".into(),
        });
        config.studio.video.primary = Some(ObsManagedSourceRef {
            uuid: PRIMARY_UUID.into(),
            name: "NicoFlow Camera".into(),
            kind,
            role: VideoSourceRole::Primary,
            ownership: SourceOwnership::Managed,
        });
        config
    }

    async fn video_harness(config: Config) -> VideoHarness {
        let root =
            std::env::temp_dir().join(format!("nicoflow-video-controller-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("test root");
        let transport = MockVideoTransport::new();
        let kind = input_kind_for(
            config.studio.video.purpose.expect("purpose"),
            VideoSourceRole::Primary,
        )
        .expect("adapter")
        .kind;
        transport
            .add_existing_input(
                PRIMARY_UUID,
                "NicoFlow Camera",
                kind,
                json!({"enable_audio": false}),
            )
            .await;
        transport
            .add_existing_scene(BASE_SCENE_UUID, "User Scene")
            .await;
        let config = Arc::new(ArcSwap::from_pointee(config));
        let controller = VideoController::new(
            config.clone(),
            root.join("config.json"),
            Arc::new(Mutex::new(())),
            transport.clone(),
            VideoJournalStore::new(root.join("studio")),
        );
        VideoHarness {
            controller,
            transport,
            config,
            root,
        }
    }

    async fn connected_harness(purpose: VideoPurpose) -> VideoHarness {
        let harness = video_harness(test_video_config(purpose)).await;
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("video connection");
        harness
    }

    #[tokio::test]
    async fn image_configuration_change_invalidates_prepared_composition() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        {
            let mut state = harness.controller.state.lock();
            state.snapshot.phase = VideoPhase::Prepared;
            state.snapshot.composition.prepared = true;
            state.snapshot.previewed_revision = Some(state.snapshot.selection_revision);
            state.snapshot.preview = VideoPreviewStatus::Fresh {
                revision: state.snapshot.selection_revision,
            };
        }

        harness.controller.invalidate_image_composition();

        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsPreview);
        assert!(!snapshot.composition.prepared);
        assert_eq!(snapshot.previewed_revision, None);
        assert!(matches!(
            &snapshot.preview,
            VideoPreviewStatus::Stale { revision }
                if *revision == snapshot.selection_revision
        ));
        assert_eq!(
            snapshot.message.as_deref(),
            Some("画像の構成が変わったため、もう一度準備してください。")
        );
        cleanup(&harness);
    }

    #[tokio::test]
    async fn sync_config_preserves_prepared_composition_when_video_selection_is_unchanged() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        {
            let mut state = harness.controller.state.lock();
            state.snapshot.phase = VideoPhase::Prepared;
            state.snapshot.composition.prepared = true;
            state.snapshot.previewed_revision = Some(state.snapshot.selection_revision);
            state.snapshot.preview = VideoPreviewStatus::Fresh {
                revision: state.snapshot.selection_revision,
            };
        }

        harness.controller.sync_config();

        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::Prepared);
        assert!(snapshot.composition.prepared);
        assert_eq!(
            snapshot.previewed_revision,
            Some(snapshot.selection_revision)
        );
        cleanup(&harness);
    }

    #[tokio::test]
    async fn sync_config_invalidates_prepared_composition_when_video_selection_changes() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        let revision = {
            let mut state = harness.controller.state.lock();
            state.snapshot.phase = VideoPhase::Prepared;
            state.snapshot.composition.prepared = true;
            state.snapshot.previewed_revision = Some(state.snapshot.selection_revision);
            state.snapshot.preview = VideoPreviewStatus::Fresh {
                revision: state.snapshot.selection_revision,
            };
            state.snapshot.selection_revision
        };
        let mut config = (*harness.config.load_full()).clone();
        config.studio.video.camera_overlay = Some(ObsManagedSourceRef {
            uuid: "00000000-0000-4000-8000-000000000020".into(),
            name: "NicoFlow Camera Overlay".into(),
            kind: VideoSourceKind::Camera,
            role: VideoSourceRole::CameraOverlay,
            ownership: SourceOwnership::Managed,
        });
        harness.config.store(Arc::new(config));

        harness.controller.sync_config();

        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsPreview);
        assert!(!snapshot.composition.prepared);
        assert_eq!(snapshot.selection_revision, revision + 1);
        assert_eq!(snapshot.previewed_revision, None);
        assert_eq!(
            snapshot.message.as_deref(),
            Some("映像の選択が変わったため、もう一度準備してください。")
        );
        cleanup(&harness);
    }

    fn cleanup(harness: &VideoHarness) {
        let _ = std::fs::remove_dir_all(&harness.root);
    }

    fn test_group_item(item_id: i64, source_uuid: &str, source_name: &str) -> VideoSceneItem {
        VideoSceneItem {
            item_id,
            index: item_id,
            source_uuid: source_uuid.into(),
            source_name: source_name.into(),
            source_type: "group".into(),
            input_kind: None,
            enabled: true,
            is_group: true,
        }
    }

    fn test_nested_scene_item(
        item_id: i64,
        source_uuid: &str,
        source_name: &str,
    ) -> VideoSceneItem {
        VideoSceneItem {
            item_id,
            index: item_id,
            source_uuid: source_uuid.into(),
            source_name: source_name.into(),
            source_type: "OBS_SOURCE_TYPE_SCENE".into(),
            input_kind: Some("scene".into()),
            enabled: true,
            is_group: false,
        }
    }

    #[test]
    fn macos_screen_capability_supports_obs_configured_targets() {
        let capabilities = VideoCapabilities {
            obs_version: "33.0.3".into(),
            available_requests: super::super::required_video_requests()
                .iter()
                .map(|value| (*value).into())
                .collect(),
            input_kinds: vec!["screen_capture".into()],
            supported_image_formats: vec!["jpeg".into()],
        };
        if cfg!(target_os = "macos") {
            assert_eq!(
                capability_for_purpose(&capabilities, Some(VideoPurpose::Display)),
                (true, None)
            );
        }
    }

    #[test]
    fn short_suffix_is_stable_shape() {
        let suffix = short_suffix();
        assert_eq!(suffix.len(), 6);
        assert!(suffix
            .chars()
            .all(|value| value.is_ascii_uppercase() || value.is_ascii_digit()));
    }

    #[tokio::test]
    async fn windows_camera_embedded_audio_is_muted_with_readback() {
        if !cfg!(target_os = "windows") {
            return;
        }
        let harness = connected_harness(VideoPurpose::Camera).await;
        let adapter =
            input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).expect("adapter");

        harness
            .controller
            .verify_embedded_audio(PRIMARY_UUID, adapter)
            .await
            .expect("Windows camera audio should be disabled by muting its managed source");

        assert!(harness
            .transport
            .video_input_mute(PRIMARY_UUID)
            .await
            .expect("mute readback"));
    }

    #[test]
    fn none_bounds_readback_accepts_obs_default_dimensions() {
        let transform = ObsTransform {
            position_x: 960.0,
            position_y: 540.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation: 0.0,
            alignment: 0,
            bounds_type: "OBS_BOUNDS_NONE".into(),
            bounds_alignment: 0,
            bounds_width: Some(0.0),
            bounds_height: Some(0.0),
            crop_left: 0,
            crop_right: 0,
            crop_top: 0,
            crop_bottom: 0,
            source_width: 1920.0,
            source_height: 1080.0,
        };
        assert!(verify_none_bounds_readback(&transform).is_ok());
    }

    #[tokio::test]
    async fn disabled_video_never_queries_obs() {
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.video.enabled = false;
        let harness = video_harness(config).await;
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("disabled video");
        assert_eq!(harness.transport.request_count().await, 0);
        cleanup(&harness);
    }

    #[tokio::test]
    async fn macos_screen_target_catalog_stops_before_property_request() {
        if !cfg!(target_os = "macos") {
            return;
        }
        let harness = video_harness(test_video_config(VideoPurpose::Display)).await;
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("OBS-configured display capability");
        harness.transport.reset_request_count().await;
        let error = harness
            .controller
            .list_targets(VideoSourceRole::Primary, false)
            .await
            .expect_err("unsafe catalog");
        assert_eq!(error.code(), "VIDEO_TARGET_CATALOG_UNSAFE");
        assert_eq!(harness.transport.request_count().await, 0);
        cleanup(&harness);
    }

    #[tokio::test]
    async fn target_settings_write_failure_keeps_selection_uncommitted() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        let adapter =
            input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).expect("adapter");
        let property = adapter.target_property.expect("target property");
        let staged = harness
            .controller
            .ensure_staged(VideoSourceRole::Primary, VideoPurpose::Camera, adapter)
            .await
            .expect("staging");
        harness
            .transport
            .set_targets(
                &staged.input_uuid,
                property,
                vec![CaptureTargetItem {
                    label: "Camera".into(),
                    value: json!("new-device"),
                    enabled: true,
                }],
            )
            .await;
        let options = harness
            .controller
            .list_targets(VideoSourceRole::Primary, false)
            .await
            .expect("target catalog");
        harness
            .transport
            .set_input_settings_error(Some("OBS_DISCONNECTED"))
            .await;

        let error = harness
            .controller
            .select_target(VideoSourceRole::Primary, &options[0].selection_id, false)
            .await
            .expect_err("settings write failure");
        assert_eq!(error.code(), "OBS_DISCONNECTED");
        assert_eq!(
            harness
                .controller
                .snapshot()
                .selection
                .primary
                .as_ref()
                .map(|source| source.uuid.as_str()),
            Some(PRIMARY_UUID)
        );
        cleanup(&harness);
    }

    #[tokio::test]
    async fn target_settings_readback_mismatch_restores_previous_value() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        let adapter =
            input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).expect("adapter");
        let property = adapter.target_property.expect("target property");
        let staged = harness
            .controller
            .ensure_staged(VideoSourceRole::Primary, VideoPurpose::Camera, adapter)
            .await
            .expect("staging");
        harness
            .transport
            .set_targets(
                &staged.input_uuid,
                property,
                vec![CaptureTargetItem {
                    label: "Camera".into(),
                    value: json!("new-device"),
                    enabled: true,
                }],
            )
            .await;
        let options = harness
            .controller
            .list_targets(VideoSourceRole::Primary, false)
            .await
            .expect("target catalog");
        let previous = harness
            .transport
            .video_input_settings(&staged.input_uuid)
            .await
            .expect("previous settings");
        harness.transport.ignore_next_input_settings_writes(1).await;

        let error = harness
            .controller
            .select_target(VideoSourceRole::Primary, &options[0].selection_id, false)
            .await
            .expect_err("settings readback mismatch");
        assert_eq!(error.code(), "SOURCE_SETTINGS_UNVERIFIED");
        assert_eq!(
            harness
                .transport
                .video_input_settings(&staged.input_uuid)
                .await
                .expect("restored settings"),
            previous
        );
        assert_eq!(
            harness
                .controller
                .snapshot()
                .selection
                .primary
                .as_ref()
                .map(|source| source.uuid.as_str()),
            Some(PRIMARY_UUID)
        );
        cleanup(&harness);
    }

    #[tokio::test]
    async fn macos_screen_prepare_uses_source_confirmed_in_obs_ui() {
        if !cfg!(target_os = "macos") {
            return;
        }
        let harness = connected_harness(VideoPurpose::Window).await;
        let result = harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare OBS-configured window source");
        assert_eq!(result.snapshot.phase, VideoPhase::Prepared);
        assert_eq!(
            result
                .snapshot
                .selection
                .primary
                .as_ref()
                .map(|source| source.uuid.as_str()),
            Some(PRIMARY_UUID)
        );
        cleanup(&harness);
    }

    #[tokio::test]
    async fn start_preflight_reads_preview_epoch_without_relocking_state() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare video");

        let original =
            tokio::time::timeout(Duration::from_secs(2), harness.controller.before_start())
                .await
                .expect("start preflight must not deadlock")
                .expect("start preflight")
                .expect("original scene");
        assert_eq!(original.uuid, "scene-user");

        harness.controller.cancel_start().await;
        cleanup(&harness);
    }

    #[tokio::test]
    async fn source_loss_after_prepare_moves_display_or_window_to_attention_before_start() {
        for purpose in [VideoPurpose::Display, VideoPurpose::Window] {
            let harness = connected_harness(purpose).await;
            harness
                .controller
                .prepare(false, false)
                .await
                .expect("prepare video");
            let original_scene = harness.transport.current_scene().await;
            harness.transport.remove_existing_input(PRIMARY_UUID).await;

            let error = harness
                .controller
                .before_start()
                .await
                .expect_err("source loss after prepare");
            assert_eq!(error.code(), "SOURCE_MISSING");
            let snapshot = harness.controller.snapshot();
            assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
            assert_eq!(
                snapshot.operation,
                VideoOperationSnapshot::Failed {
                    code: "SOURCE_MISSING".into(),
                    previous_preserved: true,
                }
            );
            assert_eq!(snapshot.previewed_revision, None);
            assert_eq!(
                snapshot.preview,
                VideoPreviewStatus::Failed {
                    code: "SOURCE_MISSING".into(),
                }
            );
            assert_eq!(
                snapshot.message.as_deref(),
                Some("選択した映像または音声が見つかりません。OBS を表示して確認してください。")
            );
            assert_eq!(harness.transport.current_scene().await, original_scene);

            cleanup(&harness);
        }
    }

    #[tokio::test]
    async fn missing_wrapper_item_after_prepare_moves_to_attention_before_start() {
        let harness = connected_harness(VideoPurpose::Window).await;
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare video");
        let original_scene = harness.transport.current_scene().await;
        let wrapper = harness
            .controller
            .snapshot()
            .composition
            .wrapper_scene
            .expect("wrapper scene");
        assert!(
            harness
                .transport
                .remove_existing_scene_item(&wrapper.uuid, PRIMARY_UUID)
                .await
        );

        let error = harness
            .controller
            .before_start()
            .await
            .expect_err("removed wrapper item");
        assert_eq!(error.code(), "SOURCE_MISSING");
        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
        assert_eq!(
            snapshot.operation,
            VideoOperationSnapshot::Failed {
                code: "SOURCE_MISSING".into(),
                previous_preserved: true,
            }
        );
        assert_eq!(snapshot.previewed_revision, None);
        assert_eq!(
            snapshot.preview,
            VideoPreviewStatus::Failed {
                code: "SOURCE_MISSING".into(),
            }
        );
        assert_eq!(harness.transport.current_scene().await, original_scene);

        cleanup(&harness);
    }

    #[tokio::test]
    async fn stale_preview_revision_blocks_start_before_scene_switch() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare video");
        {
            let mut state = harness.controller.state.lock();
            state.snapshot.selection_revision = 2;
            state.snapshot.previewed_revision = Some(1);
        }
        let original_scene = harness.transport.current_scene().await;

        let error = harness
            .controller
            .before_start()
            .await
            .expect_err("stale preview revision");
        assert_eq!(error.code(), "PREVIEW_REQUIRED");
        assert_eq!(harness.transport.current_scene().await, original_scene);
        cleanup(&harness);
    }

    #[tokio::test]
    async fn user_scene_change_is_not_automatically_restored_on_stop() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare video");
        harness
            .controller
            .before_start()
            .await
            .expect("start preflight")
            .expect("original scene");

        harness
            .transport
            .video_set_current_scene(BASE_SCENE_UUID)
            .await
            .expect("simulate user scene change");
        harness.controller.on_current_scene_changed("User Scene");

        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
        assert_eq!(
            snapshot.message.as_deref(),
            Some("OBS で配信シーンが変更されました。自動では戻しません。")
        );
        assert_eq!(
            harness.transport.current_scene().await,
            BASE_SCENE_UUID,
            "scene change notification must not mutate OBS"
        );

        harness.controller.after_stop().await.expect("stop cleanup");
        assert_eq!(
            harness.transport.current_scene().await,
            BASE_SCENE_UUID,
            "stop cleanup must preserve the user's scene"
        );
        cleanup(&harness);
    }

    #[tokio::test]
    async fn cached_preview_reads_last_frame_without_relocking_state() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare video");

        let preview =
            tokio::time::timeout(Duration::from_secs(2), harness.controller.preview(false))
                .await
                .expect("cached preview must not deadlock")
                .expect("cached preview");
        assert!(preview.data_url.starts_with("data:image/jpeg;base64,"));

        cleanup(&harness);
    }

    #[tokio::test]
    async fn black_preview_is_rejected_and_blocks_stream_start() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare video");
        harness
            .transport
            .set_screenshot_data_url(test_screenshot_data_url([0, 0, 0]))
            .await;
        {
            let mut state = harness.controller.state.lock();
            state.last_preview = None;
        }

        let error = harness
            .controller
            .preview(false)
            .await
            .expect_err("black preview must not be accepted");
        assert_eq!(error.code(), "VIDEO_PREVIEW_BLACK");

        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
        assert_eq!(snapshot.previewed_revision, None);
        assert!(matches!(
            &snapshot.preview,
            VideoPreviewStatus::Failed { code } if code == "VIDEO_PREVIEW_BLACK"
        ));
        let start_error = harness
            .controller
            .before_start()
            .await
            .expect_err("black preview must block start");
        assert_eq!(start_error.code(), "VIDEO_NOT_PREPARED");

        cleanup(&harness);
    }

    #[tokio::test]
    async fn missing_primary_input_requires_attention_without_starting_stream() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness.transport.remove_existing_input(PRIMARY_UUID).await;

        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("missing primary input");
        assert_eq!(error.code(), "SOURCE_MISSING");
        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
        assert_eq!(snapshot.previewed_revision, None);
        assert_eq!(
            snapshot.message.as_deref(),
            Some("選択した映像または音声が見つかりません。OBS を表示して確認してください。")
        );
        let start_error = harness
            .controller
            .before_start()
            .await
            .expect_err("missing source must block start");
        assert_eq!(start_error.code(), "VIDEO_NOT_PREPARED");

        cleanup(&harness);
    }

    #[tokio::test]
    async fn missing_display_or_window_source_requires_attention_without_start() {
        for purpose in [VideoPurpose::Display, VideoPurpose::Window] {
            let harness = connected_harness(purpose).await;
            harness.transport.remove_existing_input(PRIMARY_UUID).await;

            let error = harness
                .controller
                .prepare(false, false)
                .await
                .expect_err("missing display or window source");
            assert_eq!(error.code(), "SOURCE_MISSING");
            let snapshot = harness.controller.snapshot();
            assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
            assert!(!snapshot.composition.prepared);
            assert_eq!(snapshot.previewed_revision, None);
            assert_eq!(
                snapshot
                    .selection
                    .primary
                    .as_ref()
                    .map(|source| source.uuid.as_str()),
                Some(PRIMARY_UUID)
            );
            assert_eq!(harness.transport.current_scene().await, "scene-user");

            let start_error = harness
                .controller
                .before_start()
                .await
                .expect_err("missing display or window source must block start");
            assert_eq!(start_error.code(), "VIDEO_NOT_PREPARED");

            cleanup(&harness);
        }
    }

    #[tokio::test]
    async fn primary_kind_mismatch_requires_attention_without_fallback_or_start() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .transport
            .set_existing_input_kind(PRIMARY_UUID, "screen_capture")
            .await;

        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("primary kind mismatch");
        assert_eq!(error.code(), "SOURCE_KIND_MISMATCH");
        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
        assert_eq!(snapshot.previewed_revision, None);
        assert_eq!(
            snapshot
                .selection
                .primary
                .as_ref()
                .map(|source| source.uuid.as_str()),
            Some(PRIMARY_UUID)
        );
        let start_error = harness
            .controller
            .before_start()
            .await
            .expect_err("kind mismatch must block start");
        assert_eq!(start_error.code(), "VIDEO_NOT_PREPARED");

        cleanup(&harness);
    }

    #[tokio::test]
    async fn capture_permission_required_requires_attention_without_start() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .transport
            .set_input_error(Some("CAPTURE_PERMISSION_REQUIRED"))
            .await;

        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("capture permission required");
        assert_eq!(error.code(), "CAPTURE_PERMISSION_REQUIRED");
        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
        assert_eq!(snapshot.previewed_revision, None);
        assert_eq!(
            snapshot.message.as_deref(),
            Some("映像または音声の取得権限が必要です。OBS を表示して権限を確認してください。")
        );
        let start_error = harness
            .controller
            .before_start()
            .await
            .expect_err("permission error must block start");
        assert_eq!(start_error.code(), "VIDEO_NOT_PREPARED");

        cleanup(&harness);
    }

    #[tokio::test]
    async fn display_or_window_permission_error_requires_attention_without_start() {
        for purpose in [VideoPurpose::Display, VideoPurpose::Window] {
            let harness = connected_harness(purpose).await;
            harness
                .transport
                .set_input_error(Some("CAPTURE_PERMISSION_REQUIRED"))
                .await;

            let error = harness
                .controller
                .prepare(false, false)
                .await
                .expect_err("display or window permission required");
            assert_eq!(error.code(), "CAPTURE_PERMISSION_REQUIRED");
            let snapshot = harness.controller.snapshot();
            assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
            assert!(!snapshot.composition.prepared);
            assert_eq!(snapshot.previewed_revision, None);
            assert_eq!(
                snapshot.message.as_deref(),
                Some("映像または音声の取得権限が必要です。OBS を表示して権限を確認してください。")
            );
            assert_eq!(harness.transport.current_scene().await, "scene-user");

            let start_error = harness
                .controller
                .before_start()
                .await
                .expect_err("display or window permission error must block start");
            assert_eq!(start_error.code(), "VIDEO_NOT_PREPARED");

            cleanup(&harness);
        }
    }

    #[tokio::test]
    async fn prepare_rejects_a_black_composed_frame() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .transport
            .set_screenshot_data_url(test_screenshot_data_url([0, 0, 0]))
            .await;

        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("black prepare frame must not be accepted");
        assert_eq!(error.code(), "VIDEO_PREVIEW_BLACK");
        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
        assert_eq!(snapshot.previewed_revision, None);

        cleanup(&harness);
    }

    #[tokio::test]
    async fn game_capture_black_frame_reports_unavailable_without_fallback() {
        if !cfg!(target_os = "windows") {
            return;
        }
        let harness = connected_harness(VideoPurpose::Game).await;
        harness
            .transport
            .set_screenshot_data_url(test_screenshot_data_url([0, 0, 0]))
            .await;

        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("a black game capture must not be accepted");
        assert_eq!(error.code(), "GAME_CAPTURE_UNAVAILABLE");
        assert!(error.safe_message().contains("ウィンドウ"));
        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
        assert_eq!(snapshot.previewed_revision, None);

        cleanup(&harness);
    }

    #[tokio::test]
    async fn preview_capture_failure_rolls_back_wrapper_and_blocks_start() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .transport
            .set_screenshot_error(Some("VIDEO_PREVIEW_FAILED"))
            .await;

        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("preview capture failure");
        assert_eq!(error.code(), "VIDEO_PREVIEW_FAILED");
        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsPreview);
        assert_eq!(snapshot.previewed_revision, None);
        assert!(harness.config.load().studio.video.wrapper_scene.is_none());
        assert!(harness
            .transport
            .video_list_scenes()
            .await
            .expect("scenes")
            .iter()
            .all(|scene| !scene.name.starts_with("NicoFlow Studio - ")));
        let start_error = harness
            .controller
            .before_start()
            .await
            .expect_err("preview failure must block start");
        assert_eq!(start_error.code(), "VIDEO_NOT_PREPARED");

        harness.transport.set_screenshot_error(None).await;
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare after preview recovery");
        cleanup(&harness);
    }

    #[tokio::test]
    async fn preview_rollback_failure_preserves_journals_for_recovery() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .transport
            .set_screenshot_error(Some("VIDEO_PREVIEW_FAILED"))
            .await;
        harness
            .transport
            .set_remove_scene_error(Some("OBS_DISCONNECTED"))
            .await;

        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("preview rollback failure");
        assert_eq!(error.code(), "PREPARE_ROLLBACK_FAILED");
        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::Uncertain);
        assert!(harness
            .controller
            .journal
            .load_apply()
            .expect("apply journal")
            .is_some());
        assert!(harness
            .controller
            .journal
            .load_composition()
            .expect("composition journal")
            .is_some());
        assert!(harness
            .transport
            .video_list_scenes()
            .await
            .expect("scenes")
            .iter()
            .any(|scene| scene.name.starts_with("NicoFlow Studio - ")));
        let start_error = harness
            .controller
            .before_start()
            .await
            .expect_err("uncertain rollback must block start");
        assert_eq!(start_error.code(), "VIDEO_NOT_PREPARED");
        cleanup(&harness);
    }

    #[tokio::test]
    async fn wrapper_includes_selected_microphone_outside_the_base_scene() {
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.video.microphone = Some(ObsManagedSourceRef {
            uuid: MICROPHONE_UUID.into(),
            name: "NicoFlow Microphone".into(),
            kind: VideoSourceKind::Microphone,
            role: VideoSourceRole::Microphone,
            ownership: SourceOwnership::Managed,
        });
        let harness = video_harness(config).await;
        harness
            .transport
            .add_existing_input(
                MICROPHONE_UUID,
                "NicoFlow Microphone",
                microphone_kind(),
                json!({"device_id": "managed-device"}),
            )
            .await;
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("video connection");

        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare with selected microphone");
        let wrapper = harness
            .config
            .load()
            .studio
            .video
            .wrapper_scene
            .clone()
            .expect("wrapper");
        let items = harness
            .transport
            .video_scene_items(&wrapper.uuid)
            .await
            .expect("wrapper items");
        assert_eq!(
            items
                .iter()
                .filter(|item| item.source_uuid == MICROPHONE_UUID)
                .count(),
            1
        );

        cleanup(&harness);
    }

    #[tokio::test]
    async fn wrapper_does_not_duplicate_microphone_already_in_the_base_scene() {
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.video.microphone = Some(ObsManagedSourceRef {
            uuid: MICROPHONE_UUID.into(),
            name: "NicoFlow Microphone".into(),
            kind: VideoSourceKind::Microphone,
            role: VideoSourceRole::Microphone,
            ownership: SourceOwnership::Managed,
        });
        let harness = video_harness(config).await;
        harness
            .transport
            .add_existing_input(
                MICROPHONE_UUID,
                "NicoFlow Microphone",
                microphone_kind(),
                json!({"device_id": "managed-device"}),
            )
            .await;
        harness
            .transport
            .video_create_scene_item(BASE_SCENE_UUID, MICROPHONE_UUID, true)
            .await
            .expect("base microphone item");
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("video connection");

        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare with microphone in base scene");
        let wrapper = harness
            .config
            .load()
            .studio
            .video
            .wrapper_scene
            .clone()
            .expect("wrapper");
        let items = harness
            .transport
            .video_scene_items(&wrapper.uuid)
            .await
            .expect("wrapper items");
        assert_eq!(
            items
                .iter()
                .filter(|item| item.source_uuid == MICROPHONE_UUID)
                .count(),
            0
        );

        cleanup(&harness);
    }

    #[tokio::test]
    async fn macos_screen_can_adopt_target_selected_in_obs_without_returning_raw_value() {
        if !cfg!(target_os = "macos") {
            return;
        }
        let harness = video_harness(test_video_config(VideoPurpose::Display)).await;
        let adapter =
            input_kind_for(VideoPurpose::Display, VideoSourceRole::Primary).expect("adapter");
        let staged = harness
            .controller
            .ensure_staged(VideoSourceRole::Primary, VideoPurpose::Display, adapter)
            .await
            .expect("staging");
        let error = harness
            .controller
            .confirm_obs_configured_target(VideoSourceRole::Primary, false)
            .await
            .expect_err("target is not configured yet");
        assert_eq!(error.code(), "VIDEO_TARGET_UNCONFIRMED");
        harness
            .transport
            .video_set_input_settings(
                &staged.input_uuid,
                json!({"display_uuid": "private-display-sentinel"}),
            )
            .await
            .expect("configure target");
        let snapshot = harness
            .controller
            .confirm_obs_configured_target(VideoSourceRole::Primary, false)
            .await
            .expect("adopt configured target");
        assert_eq!(
            snapshot
                .selection
                .primary
                .as_ref()
                .map(|source| source.uuid.as_str()),
            Some(staged.input_uuid.as_str())
        );
        let serialized = serde_json::to_string(&snapshot).expect("snapshot json");
        assert!(!serialized.contains("private-display-sentinel"));
        cleanup(&harness);
    }

    #[tokio::test]
    async fn staged_input_uuid_is_reused_and_expired_entries_are_replaced() {
        let harness = video_harness(test_video_config(VideoPurpose::Camera)).await;
        let adapter =
            input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).expect("adapter");
        let first = harness
            .controller
            .ensure_staged(VideoSourceRole::Primary, VideoPurpose::Camera, adapter)
            .await
            .expect("first staging");
        let second = harness
            .controller
            .ensure_staged(VideoSourceRole::Primary, VideoPurpose::Camera, adapter)
            .await
            .expect("reuse staging");
        assert_eq!(first.input_uuid, second.input_uuid);
        harness
            .controller
            .catalogs
            .lock()
            .staged
            .get_mut("primary")
            .expect("staged entry")
            .expires_at = Instant::now();
        let replacement = harness
            .controller
            .ensure_staged(VideoSourceRole::Primary, VideoPurpose::Camera, adapter)
            .await
            .expect("replacement staging");
        assert_ne!(first.input_uuid, replacement.input_uuid);
        assert!(
            !harness.transport.input_exists(&first.input_uuid).await,
            "expired unadopted input must be removed"
        );
        assert!(
            harness
                .transport
                .input_exists(&replacement.input_uuid)
                .await
        );
        cleanup(&harness);
    }

    #[tokio::test]
    async fn staged_input_kind_mismatch_is_replaced_without_leaking_old_input() {
        let harness = video_harness(test_video_config(VideoPurpose::Camera)).await;
        let display_adapter = input_kind_for(VideoPurpose::Display, VideoSourceRole::Primary)
            .expect("display adapter");
        let display = harness
            .controller
            .ensure_staged(
                VideoSourceRole::Primary,
                VideoPurpose::Display,
                display_adapter,
            )
            .await
            .expect("display staging");
        let camera_adapter =
            input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).expect("camera adapter");
        let camera = harness
            .controller
            .ensure_staged(
                VideoSourceRole::Primary,
                VideoPurpose::Camera,
                camera_adapter,
            )
            .await
            .expect("camera staging");

        assert_ne!(display.kind, camera.kind);
        assert_ne!(display.input_uuid, camera.input_uuid);
        assert!(
            !harness.transport.input_exists(&display.input_uuid).await,
            "unadopted staged input from the previous purpose must be removed"
        );
        assert!(harness.transport.input_exists(&camera.input_uuid).await);
        assert_eq!(
            harness
                .controller
                .catalogs
                .lock()
                .staged
                .get("primary")
                .expect("camera staged entry")
                .kind,
            camera_adapter.kind
        );
        cleanup(&harness);
    }

    #[tokio::test]
    async fn adopted_staged_input_is_removed_after_configuration_reference_is_cleared() {
        let harness = video_harness(test_video_config(VideoPurpose::Camera)).await;
        let display_adapter = input_kind_for(VideoPurpose::Display, VideoSourceRole::Primary)
            .expect("display adapter");
        let display = harness
            .controller
            .ensure_staged(
                VideoSourceRole::Primary,
                VideoPurpose::Display,
                display_adapter,
            )
            .await
            .expect("display staging");
        harness
            .controller
            .mark_staged_adopted(VideoSourceRole::Primary, &display.input_uuid);

        let camera_adapter =
            input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).expect("camera adapter");
        let camera = harness
            .controller
            .ensure_staged(
                VideoSourceRole::Primary,
                VideoPurpose::Camera,
                camera_adapter,
            )
            .await
            .expect("camera staging");

        assert!(
            !harness.transport.input_exists(&display.input_uuid).await,
            "adopted input is removable after its configuration reference is cleared"
        );
        assert!(harness.transport.input_exists(&camera.input_uuid).await);
        assert!(harness
            .controller
            .journal
            .load_selection()
            .expect("selection journal")
            .entries
            .iter()
            .all(|entry| entry.input_uuid != display.input_uuid));
        cleanup(&harness);
    }

    #[tokio::test]
    async fn adopted_unconfigured_staged_input_remains_journaled_for_reconcile() {
        let harness = video_harness(test_video_config(VideoPurpose::Camera)).await;
        let display_adapter = input_kind_for(VideoPurpose::Display, VideoSourceRole::Primary)
            .expect("display adapter");
        let display = harness
            .controller
            .ensure_staged(
                VideoSourceRole::Primary,
                VideoPurpose::Display,
                display_adapter,
            )
            .await
            .expect("display staging");
        harness
            .controller
            .mark_staged_adopted(VideoSourceRole::Primary, &display.input_uuid);

        harness
            .controller
            .save_selection_journal(false)
            .expect("selection journal");

        assert!(harness
            .controller
            .journal
            .load_selection()
            .expect("selection journal")
            .entries
            .iter()
            .any(|entry| entry.input_uuid == display.input_uuid));
        harness.controller.reconcile_selection_journal().await;
        assert!(!harness.transport.input_exists(&display.input_uuid).await);
        cleanup(&harness);
    }

    #[tokio::test]
    async fn selection_journal_reconcile_removes_unadopted_staged_input() {
        let harness = video_harness(test_video_config(VideoPurpose::Camera)).await;
        let adapter =
            input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).expect("adapter");
        let staged = harness
            .controller
            .ensure_staged(VideoSourceRole::Primary, VideoPurpose::Camera, adapter)
            .await
            .expect("staging");
        assert!(harness.transport.input_exists(&staged.input_uuid).await);

        harness.controller.reconcile_selection_journal().await;

        assert!(
            !harness.transport.input_exists(&staged.input_uuid).await,
            "journal reconcile must remove unadopted staged input"
        );
        assert!(harness
            .controller
            .journal
            .load_selection()
            .expect("selection journal")
            .entries
            .is_empty());
        cleanup(&harness);
    }

    #[tokio::test]
    async fn selection_journal_reconcile_retries_failed_staged_input_cleanup() {
        let harness = video_harness(test_video_config(VideoPurpose::Camera)).await;
        let adapter =
            input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).expect("adapter");
        let staged = harness
            .controller
            .ensure_staged(VideoSourceRole::Primary, VideoPurpose::Camera, adapter)
            .await
            .expect("staging");
        harness
            .transport
            .set_remove_input_error(Some("OBS_DISCONNECTED"))
            .await;

        harness.controller.reconcile_selection_journal().await;

        assert!(harness.transport.input_exists(&staged.input_uuid).await);
        assert_eq!(
            harness
                .controller
                .journal
                .load_selection()
                .expect("selection journal")
                .entries
                .len(),
            1,
            "failed cleanup must remain journaled for retry"
        );

        harness.transport.set_remove_input_error(None).await;
        harness.controller.reconcile_selection_journal().await;

        assert!(!harness.transport.input_exists(&staged.input_uuid).await);
        assert!(harness
            .controller
            .journal
            .load_selection()
            .expect("selection journal")
            .entries
            .is_empty());
        cleanup(&harness);
    }

    #[tokio::test]
    async fn selection_journal_reconcile_preserves_configured_input() {
        let harness = video_harness(test_video_config(VideoPurpose::Camera)).await;
        let adapter =
            input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).expect("adapter");
        let staged = harness
            .controller
            .ensure_staged(VideoSourceRole::Primary, VideoPurpose::Camera, adapter)
            .await
            .expect("staging");
        let input = harness
            .transport
            .video_input(&staged.input_uuid)
            .await
            .expect("input lookup")
            .expect("staged input");
        harness
            .controller
            .update_video_config(|video| {
                video.primary = Some(ObsManagedSourceRef {
                    uuid: input.uuid,
                    name: input.name,
                    kind: VideoSourceKind::Camera,
                    role: VideoSourceRole::Primary,
                    ownership: SourceOwnership::Managed,
                });
            })
            .expect("configure staged input");

        harness.controller.reconcile_selection_journal().await;

        assert!(
            harness.transport.input_exists(&staged.input_uuid).await,
            "configured managed input must never be cleaned up as unadopted"
        );
        assert!(harness
            .controller
            .journal
            .load_selection()
            .expect("selection journal")
            .entries
            .is_empty());
        cleanup(&harness);
    }

    #[tokio::test]
    async fn repeated_prepare_keeps_one_base_and_primary_item_without_bounds() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("first prepare");
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("second prepare");
        let wrapper = harness
            .config
            .load()
            .studio
            .video
            .wrapper_scene
            .clone()
            .expect("wrapper");
        let items = harness
            .transport
            .video_scene_items(&wrapper.uuid)
            .await
            .expect("wrapper items");
        assert_eq!(
            items
                .iter()
                .filter(|item| item.source_uuid == BASE_SCENE_UUID)
                .count(),
            1
        );
        assert_eq!(
            items
                .iter()
                .filter(|item| item.source_uuid == PRIMARY_UUID)
                .count(),
            1
        );
        for item in items {
            let transform = harness
                .transport
                .video_scene_item_transform(&wrapper.uuid, item.item_id)
                .await
                .expect("transform");
            assert_eq!(transform.bounds_type, "OBS_BOUNDS_NONE");
            assert!(transform.bounds_width.is_none());
            assert!(transform.bounds_height.is_none());
        }
        cleanup(&harness);
    }

    #[tokio::test]
    async fn prepare_removes_stale_wrapper_items_without_deleting_sources_or_user_scene_items() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("initial prepare");
        let wrapper = harness
            .config
            .load()
            .studio
            .video
            .wrapper_scene
            .clone()
            .expect("wrapper");
        harness
            .transport
            .add_existing_input(
                "old-display",
                "NicoFlow Screen - OLD001",
                "screen_capture",
                json!({}),
            )
            .await;
        harness
            .transport
            .add_existing_input(
                "old-camera",
                "NicoFlow Camera Overlay - OLD002",
                "macos-avcapture",
                json!({}),
            )
            .await;
        harness
            .transport
            .add_existing_input("user-source", "User Source", "image_source", json!({}))
            .await;
        harness
            .transport
            .video_create_scene_item(&wrapper.uuid, "old-display", true)
            .await
            .expect("stale display item");
        harness
            .transport
            .video_create_scene_item(&wrapper.uuid, "old-camera", true)
            .await
            .expect("stale camera item");
        let user_item_id = harness
            .transport
            .video_create_scene_item("scene-alt", "user-source", true)
            .await
            .expect("user scene item");

        harness
            .controller
            .prepare(false, false)
            .await
            .expect("reconcile stale items");

        let wrapper_items = harness
            .transport
            .video_scene_items(&wrapper.uuid)
            .await
            .expect("wrapper items");
        assert_eq!(wrapper_items.len(), 2);
        assert_eq!(
            wrapper_items
                .iter()
                .filter(|item| item.source_uuid == BASE_SCENE_UUID)
                .count(),
            1
        );
        assert_eq!(
            wrapper_items
                .iter()
                .filter(|item| item.source_uuid == PRIMARY_UUID)
                .count(),
            1
        );
        assert!(!wrapper_items
            .iter()
            .any(|item| matches!(item.source_uuid.as_str(), "old-display" | "old-camera")));
        assert!(harness.transport.input_exists("old-display").await);
        assert!(harness.transport.input_exists("old-camera").await);
        assert!(harness
            .transport
            .video_scene_items("scene-alt")
            .await
            .expect("user scene")
            .iter()
            .any(|item| item.item_id == user_item_id && item.source_uuid == "user-source"));
        cleanup(&harness);
    }

    #[tokio::test]
    async fn migration_requires_consent_then_restore_returns_items_to_base() {
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.image_slots = vec![ImageSlotConfig {
            id: "slot-image".into(),
            label: "Main".into(),
            source_name: "NicoFlow Image".into(),
            source_uuid: Some(IMAGE_UUID.into()),
            scene_name: "User Scene".into(),
            mode: ImageSlotMode::Managed,
            fit: ImageFit::Contain,
            manage_transform: true,
            current_asset_id: None,
            transform_snapshot: None,
        }];
        let harness = video_harness(config).await;
        harness
            .transport
            .add_existing_input(IMAGE_UUID, "NicoFlow Image", "image_source", json!({}))
            .await;
        harness
            .transport
            .add_existing_input("input-comment", "NicoFlow", "browser_source", json!({}))
            .await;
        for (item_id, uuid, name, kind) in [
            (11, IMAGE_UUID, "NicoFlow Image", "image_source"),
            (12, "input-comment", "NicoFlow", "browser_source"),
        ] {
            harness
                .transport
                .add_existing_scene_item(
                    BASE_SCENE_UUID,
                    VideoSceneItem {
                        item_id,
                        index: item_id,
                        source_uuid: uuid.into(),
                        source_name: name.into(),
                        source_type: kind.into(),
                        input_kind: Some(kind.into()),
                        enabled: true,
                        is_group: false,
                    },
                )
                .await;
        }
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("connect");
        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("migration consent");
        assert_eq!(error.code(), "SCENE_MIGRATION_REQUIRED");
        assert!(harness.config.load().studio.video.wrapper_scene.is_none());
        assert_eq!(
            harness
                .transport
                .video_scene_items(BASE_SCENE_UUID)
                .await
                .unwrap()
                .len(),
            2
        );

        harness
            .transport
            .set_screenshot_data_url(test_screenshot_data_url([0, 0, 0]))
            .await;
        let error = harness
            .controller
            .prepare(false, true)
            .await
            .expect_err("black preview must roll back the migration");
        assert_eq!(error.code(), "VIDEO_PREVIEW_BLACK");
        assert!(harness.config.load().studio.video.wrapper_scene.is_none());
        assert_eq!(
            harness
                .transport
                .video_scene_items(BASE_SCENE_UUID)
                .await
                .unwrap()
                .len(),
            2
        );

        harness
            .transport
            .set_screenshot_data_url(test_screenshot_data_url([64, 128, 192]))
            .await;
        harness
            .controller
            .prepare(false, true)
            .await
            .expect("accepted prepare");
        let wrapper = harness
            .config
            .load()
            .studio
            .video
            .wrapper_scene
            .clone()
            .expect("wrapper");
        assert_eq!(
            harness.config.load().studio.image_slots[0].scene_name,
            wrapper.name
        );
        assert!(harness
            .transport
            .video_scene_items(BASE_SCENE_UUID)
            .await
            .unwrap()
            .is_empty());
        let wrapper_items = harness
            .transport
            .video_scene_items(&wrapper.uuid)
            .await
            .unwrap();
        assert_eq!(
            wrapper_items
                .iter()
                .filter(|item| item.source_uuid == IMAGE_UUID)
                .count(),
            1
        );
        assert_eq!(
            wrapper_items
                .iter()
                .filter(|item| item.source_uuid == "input-comment")
                .count(),
            1
        );

        harness
            .controller
            .set_enabled(false, false)
            .await
            .expect("restore v2");
        let restored = harness
            .transport
            .video_scene_items(BASE_SCENE_UUID)
            .await
            .unwrap();
        assert_eq!(
            restored
                .iter()
                .filter(|item| item.source_uuid == IMAGE_UUID)
                .count(),
            1
        );
        assert_eq!(
            restored
                .iter()
                .filter(|item| item.source_uuid == "input-comment")
                .count(),
            1
        );
        assert_eq!(
            harness.config.load().studio.image_slots[0].scene_name,
            "User Scene"
        );
        cleanup(&harness);
    }

    #[tokio::test]
    async fn disable_restores_overlay_sources_without_a_composition_journal() {
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.video.wrapper_scene = Some(ObsSceneRef {
            uuid: "00000000-0000-4000-8000-000000000020".into(),
            name: "NicoFlow Studio".into(),
        });
        config.studio.image_slots = vec![ImageSlotConfig {
            id: "slot-image".into(),
            label: "Main".into(),
            source_name: "NicoFlow Image".into(),
            source_uuid: None,
            scene_name: "NicoFlow Studio".into(),
            mode: ImageSlotMode::Managed,
            fit: ImageFit::Contain,
            manage_transform: true,
            current_asset_id: None,
            transform_snapshot: None,
        }];
        let harness = video_harness(config).await;
        harness
            .transport
            .add_existing_scene("00000000-0000-4000-8000-000000000020", "NicoFlow Studio")
            .await;
        harness
            .transport
            .add_existing_input(IMAGE_UUID, "NicoFlow Image", "image_source", json!({}))
            .await;
        harness
            .transport
            .add_existing_input("input-comment", "NicoFlow", "browser_source", json!({}))
            .await;
        for (id, uuid, name, kind) in [
            (31, IMAGE_UUID, "NicoFlow Image", "image_source"),
            (32, "input-comment", "NicoFlow", "browser_source"),
        ] {
            harness
                .transport
                .add_existing_scene_item(
                    "00000000-0000-4000-8000-000000000020",
                    VideoSceneItem {
                        item_id: id,
                        index: id,
                        source_uuid: uuid.into(),
                        source_name: name.into(),
                        source_type: kind.into(),
                        input_kind: Some(kind.into()),
                        enabled: true,
                        is_group: false,
                    },
                )
                .await;
        }
        harness
            .controller
            .state
            .lock()
            .snapshot
            .composition
            .prepared = true;

        harness
            .controller
            .restore_v2_inner(None)
            .await
            .expect("restore v2");

        let base_items = harness
            .transport
            .video_scene_items(BASE_SCENE_UUID)
            .await
            .unwrap();
        assert!(base_items.iter().any(|item| item.source_uuid == IMAGE_UUID));
        assert!(base_items
            .iter()
            .any(|item| item.source_uuid == "input-comment"));
        let wrapper_items = harness
            .transport
            .video_scene_items("00000000-0000-4000-8000-000000000020")
            .await
            .unwrap();
        assert!(wrapper_items
            .iter()
            .all(|item| item.source_uuid != IMAGE_UUID));
        assert!(wrapper_items
            .iter()
            .all(|item| item.source_uuid != "input-comment"));
        assert!(!harness.config.load().studio.video.enabled);
        assert_eq!(
            harness.config.load().studio.image_slots[0].scene_name,
            "User Scene"
        );
        cleanup(&harness);
    }

    #[tokio::test]
    async fn nested_group_image_is_detected_before_any_scene_mutation() {
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.image_slots = vec![ImageSlotConfig {
            id: "slot-image".into(),
            label: "Main".into(),
            source_name: "NicoFlow Image".into(),
            source_uuid: Some(IMAGE_UUID.into()),
            scene_name: "User Scene".into(),
            mode: ImageSlotMode::Managed,
            fit: ImageFit::Contain,
            manage_transform: true,
            current_asset_id: None,
            transform_snapshot: None,
        }];
        let harness = video_harness(config).await;
        harness
            .transport
            .add_existing_input(IMAGE_UUID, "NicoFlow Image", "image_source", json!({}))
            .await;
        harness
            .transport
            .add_existing_scene_item(BASE_SCENE_UUID, test_group_item(21, "group-a", "Group A"))
            .await;
        harness
            .transport
            .add_existing_scene_item("Group A", test_group_item(22, "group-b", "Group B"))
            .await;
        harness
            .transport
            .add_existing_scene_item(
                "Group B",
                VideoSceneItem {
                    item_id: 23,
                    index: 0,
                    source_uuid: IMAGE_UUID.into(),
                    source_name: "NicoFlow Image".into(),
                    source_type: "image_source".into(),
                    input_kind: Some("image_source".into()),
                    enabled: true,
                    is_group: false,
                },
            )
            .await;
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("connect");

        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("nested group migration");
        assert_eq!(error.code(), "BASE_SCENE_NESTED_CONFLICT");
        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::NeedsAttention);
        assert!(harness.config.load().studio.video.wrapper_scene.is_none());
        assert_eq!(
            harness
                .transport
                .video_scene_items(BASE_SCENE_UUID)
                .await
                .expect("base items")
                .len(),
            1
        );
        assert_eq!(
            harness
                .transport
                .video_group_items("Group B")
                .await
                .expect("nested group items")
                .len(),
            1
        );
        let start_error = harness
            .controller
            .before_start()
            .await
            .expect_err("nested conflict must block start");
        assert_eq!(start_error.code(), "VIDEO_NOT_PREPARED");
        cleanup(&harness);
    }

    #[tokio::test]
    async fn nested_group_wrapper_reference_fails_cycle_without_mutation() {
        const WRAPPER_UUID: &str = "00000000-0000-4000-8000-000000000099";
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.video.wrapper_scene = Some(ObsSceneRef {
            uuid: WRAPPER_UUID.into(),
            name: "NicoFlow Studio - CYCLE".into(),
        });
        let harness = video_harness(config).await;
        harness
            .transport
            .add_existing_scene(WRAPPER_UUID, "NicoFlow Studio - CYCLE")
            .await;
        harness
            .transport
            .add_existing_scene_item(BASE_SCENE_UUID, test_group_item(31, "group-a", "Group A"))
            .await;
        harness
            .transport
            .add_existing_scene_item("Group A", test_group_item(32, "group-b", "Group B"))
            .await;
        harness
            .transport
            .add_existing_scene_item(
                "Group B",
                test_nested_scene_item(33, WRAPPER_UUID, "NicoFlow Studio - CYCLE"),
            )
            .await;
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("connect");

        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("nested wrapper cycle");
        assert_eq!(error.code(), "BASE_SCENE_CYCLE");
        let snapshot = harness.controller.snapshot();
        assert_eq!(snapshot.phase, VideoPhase::Failed);
        assert!(harness
            .transport
            .video_scene_items(WRAPPER_UUID)
            .await
            .expect("wrapper items")
            .is_empty());
        assert_eq!(
            harness
                .transport
                .video_scene_items(BASE_SCENE_UUID)
                .await
                .expect("base items")
                .len(),
            1
        );
        let start_error = harness
            .controller
            .before_start()
            .await
            .expect_err("cycle must block start");
        assert_eq!(start_error.code(), "VIDEO_NOT_PREPARED");
        cleanup(&harness);
    }

    #[tokio::test]
    async fn microphone_mute_is_reflected_only_after_readback() {
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.video.microphone = Some(ObsManagedSourceRef {
            uuid: MICROPHONE_UUID.into(),
            name: "NicoFlow Microphone".into(),
            kind: VideoSourceKind::Microphone,
            role: VideoSourceRole::Microphone,
            ownership: SourceOwnership::Managed,
        });
        let harness = video_harness(config).await;
        harness
            .transport
            .add_existing_input(
                MICROPHONE_UUID,
                "NicoFlow Microphone",
                microphone_kind(),
                json!({"device_id": "device"}),
            )
            .await;
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("connect");
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare");
        harness
            .controller
            .set_microphone_muted(true, false)
            .await
            .expect("mute");
        assert_eq!(harness.controller.snapshot().microphone_muted, Some(true));
        cleanup(&harness);
    }

    #[tokio::test]
    async fn unrelated_same_microphone_in_inactive_scene_does_not_block_prepare() {
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.video.microphone = Some(ObsManagedSourceRef {
            uuid: MICROPHONE_UUID.into(),
            name: "NicoFlow Microphone".into(),
            kind: VideoSourceKind::Microphone,
            role: VideoSourceRole::Microphone,
            ownership: SourceOwnership::Managed,
        });
        let harness = video_harness(config).await;
        harness
            .transport
            .add_existing_input(
                MICROPHONE_UUID,
                "NicoFlow Microphone",
                microphone_kind(),
                json!({"device_id": "device"}),
            )
            .await;
        harness
            .transport
            .add_existing_input(
                "unrelated-microphone",
                "Existing Microphone",
                microphone_kind(),
                json!({"device_id": "device"}),
            )
            .await;
        harness
            .transport
            .add_existing_scene("unrelated-scene", "Unrelated Scene")
            .await;
        harness
            .transport
            .add_existing_scene_item(
                "unrelated-scene",
                VideoSceneItem {
                    item_id: 998,
                    index: 0,
                    source_uuid: "unrelated-microphone".into(),
                    source_name: "Existing Microphone".into(),
                    source_type: microphone_kind().into(),
                    input_kind: Some(microphone_kind().into()),
                    enabled: true,
                    is_group: false,
                },
            )
            .await;
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("connect");
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("unrelated scene audio must not block prepare");
        assert!(!harness
            .transport
            .video_input_mute("unrelated-microphone")
            .await
            .unwrap());
        cleanup(&harness);
    }

    #[tokio::test]
    async fn global_same_microphone_blocks_prepare_without_mutating_it() {
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.video.microphone = Some(ObsManagedSourceRef {
            uuid: MICROPHONE_UUID.into(),
            name: "NicoFlow Microphone".into(),
            kind: VideoSourceKind::Microphone,
            role: VideoSourceRole::Microphone,
            ownership: SourceOwnership::Managed,
        });
        let harness = video_harness(config).await;
        harness
            .transport
            .add_existing_input(
                MICROPHONE_UUID,
                "NicoFlow Microphone",
                microphone_kind(),
                json!({"device_id": "device"}),
            )
            .await;
        harness
            .transport
            .add_existing_input(
                "global-microphone",
                "Global Microphone",
                microphone_kind(),
                json!({"device_id": "device"}),
            )
            .await;
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("connect");
        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("global duplicate microphone");
        assert_eq!(error.code(), "DUPLICATE_AUDIO_DEVICE");
        assert!(!harness
            .transport
            .video_input_mute("global-microphone")
            .await
            .unwrap());
        cleanup(&harness);
    }

    #[tokio::test]
    async fn duplicate_microphone_inside_base_scene_blocks_prepare_without_mutating_it() {
        let mut config = test_video_config(VideoPurpose::Camera);
        config.studio.video.microphone = Some(ObsManagedSourceRef {
            uuid: MICROPHONE_UUID.into(),
            name: "NicoFlow Microphone".into(),
            kind: VideoSourceKind::Microphone,
            role: VideoSourceRole::Microphone,
            ownership: SourceOwnership::Managed,
        });
        let harness = video_harness(config).await;
        harness
            .transport
            .add_existing_input(
                MICROPHONE_UUID,
                "NicoFlow Microphone",
                microphone_kind(),
                json!({"device_id": "device"}),
            )
            .await;
        harness
            .transport
            .add_existing_input(
                "base-microphone",
                "Existing Microphone",
                microphone_kind(),
                json!({"device_id": "device"}),
            )
            .await;
        harness
            .transport
            .add_existing_scene_item(
                BASE_SCENE_UUID,
                VideoSceneItem {
                    item_id: 999,
                    index: 0,
                    source_uuid: "base-microphone".into(),
                    source_name: "Existing Microphone".into(),
                    source_type: microphone_kind().into(),
                    input_kind: Some(microphone_kind().into()),
                    enabled: true,
                    is_group: false,
                },
            )
            .await;
        harness
            .controller
            .on_connected(1, false)
            .await
            .expect("connect");
        let error = harness
            .controller
            .prepare(false, false)
            .await
            .expect_err("duplicate base scene microphone");
        assert_eq!(error.code(), "DUPLICATE_AUDIO_DEVICE");
        assert!(!harness
            .transport
            .video_input_mute("base-microphone")
            .await
            .unwrap());
        cleanup(&harness);
    }

    #[tokio::test]
    async fn reconnect_reconciles_without_duplicate_items_or_auto_start() {
        let harness = connected_harness(VideoPurpose::Camera).await;
        harness
            .controller
            .prepare(false, false)
            .await
            .expect("prepare");
        let wrapper = harness
            .config
            .load()
            .studio
            .video
            .wrapper_scene
            .clone()
            .expect("wrapper");
        harness.controller.on_disconnected();
        harness
            .controller
            .on_connected(2, false)
            .await
            .expect("reconnect");
        assert_eq!(
            harness.controller.snapshot().phase,
            VideoPhase::NeedsPreview
        );
        let items = harness
            .transport
            .video_scene_items(&wrapper.uuid)
            .await
            .unwrap();
        assert_eq!(
            items
                .iter()
                .filter(|item| item.source_uuid == BASE_SCENE_UUID)
                .count(),
            1
        );
        assert_eq!(
            items
                .iter()
                .filter(|item| item.source_uuid == PRIMARY_UUID)
                .count(),
            1
        );
        cleanup(&harness);
    }
}
