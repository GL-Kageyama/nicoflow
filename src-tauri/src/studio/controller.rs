use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use arc_swap::ArcSwap;
use parking_lot::Mutex;
use tokio::sync::{broadcast, mpsc, Mutex as AsyncMutex};

use crate::config::{
    self, Config, FieldError, ImageFit, ImageSlotConfig, ImageSlotMode, StudioConfig,
};

use super::error::StudioError;
use super::image_store::{ApplyIntent, ApplyIntentPhase, ImageStore, MAX_IMAGE_BYTES};
use super::obs_image_transport::ObsImageTransport;
use super::obs_process::ObsProcessManager;
use super::obws_image_transport::ObwsImageTransport;
use super::types::{
    ApplyResult, CanvasSize, ImageApplySnapshot, ImportedAsset, ObsConnectionPhase,
    ObsConnectionSnapshot, ObsEvent, ObsEventKind, ObsTransform, SceneItemRef, SlotId, StreamPhase,
    StreamSnapshot, StudioEvent, StudioSnapshot,
};
use super::video::{
    CaptureTargetOption, PreviewFrame, SceneOption, UnsupportedVideoTransport, VideoController,
    VideoJournalStore, VideoPrepareResult,
};
use super::window_control::WindowAttentionState;

#[cfg(not(test))]
const RECONNECT_BACKOFF_MS: [u64; 5] = [500, 1000, 2000, 4000, 5000];
#[cfg(test)]
const RECONNECT_BACKOFF_MS: [u64; 5] = [20, 40, 80, 160, 320];
#[cfg(not(test))]
const RECONNECT_ATTENTION_AFTER_ATTEMPTS: usize = 5;
#[cfg(test)]
const RECONNECT_ATTENTION_AFTER_ATTEMPTS: usize = 3;
const WINDOW_ATTENTION_MESSAGE: &str =
    "OBS 側で更新確認または権限ダイアログが表示されている可能性があります。OBS を表示して確認してください。";
const RECONNECT_ATTENTION_MESSAGE: &str =
    "OBS の準備に時間がかかっています。OBS を表示して状態を確認してください。ダイアログは自動操作しません。";
// OBS can take several seconds to finish tearing down the RTMP connection,
// especially while its window is minimized or the encoder is under load.
const STOP_STREAM_CONFIRM_TIMEOUT: Duration = Duration::from_secs(12);

struct AtomicFlagGuard<'a>(&'a AtomicBool);

impl Drop for AtomicFlagGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

struct ControllerState {
    revision: u64,
    snapshot: StudioSnapshot,
}

pub struct StudioController {
    config: Arc<ArcSwap<Config>>,
    config_path: PathBuf,
    state: Mutex<ControllerState>,
    events: broadcast::Sender<StudioEvent>,
    process: Arc<ObsProcessManager>,
    transport: Arc<dyn ObsImageTransport>,
    video: Arc<VideoController>,
    images: ImageStore,
    slot_locks: Mutex<HashMap<SlotId, Arc<AsyncMutex<()>>>>,
    image_operation_lock: AsyncMutex<()>,
    stream_operation_lock: AsyncMutex<()>,
    connection_lock: Arc<AsyncMutex<()>>,
    config_write_lock: Arc<Mutex<()>>,
    window_attention_previous: Mutex<Option<(ObsConnectionPhase, Option<String>)>>,
    window_attention_probe_running: AtomicBool,
    event_loop_started: AtomicBool,
    reconnect_running: AtomicBool,
    reconnect_generation: AtomicU64,
    connection_epoch: AtomicU64,
}

impl StudioController {
    pub fn new(config: StudioConfig) -> Arc<Self> {
        let full = Config {
            studio: config,
            ..Config::default()
        };
        let config = Arc::new(ArcSwap::from_pointee(full));
        Self::with_config_store(config, config::path())
    }

    pub fn with_config_store(config: Arc<ArcSwap<Config>>, config_path: PathBuf) -> Arc<Self> {
        Self::with_config_store_and_lock(config, config_path, Arc::new(Mutex::new(())))
    }

    pub(crate) fn with_config_store_and_lock(
        config: Arc<ArcSwap<Config>>,
        config_path: PathBuf,
        config_write_lock: Arc<Mutex<()>>,
    ) -> Arc<Self> {
        let transport = Arc::new(ObwsImageTransport::new());
        Self::with_dependencies_and_config_lock(
            config,
            config_path,
            Arc::new(ObsProcessManager::default()),
            transport.clone(),
            transport,
            ImageStore::new(ImageStore::default_root()),
            config_write_lock,
        )
    }

    pub fn with_dependencies(
        config: Arc<ArcSwap<Config>>,
        config_path: PathBuf,
        process: Arc<ObsProcessManager>,
        transport: Arc<dyn ObsImageTransport>,
        images: ImageStore,
    ) -> Arc<Self> {
        let video_transport: Arc<dyn super::video::ObsVideoTransport> =
            Arc::new(UnsupportedVideoTransport);
        Self::with_dependencies_and_video_transport(
            config,
            config_path,
            process,
            transport,
            video_transport,
            images,
        )
    }

    pub(crate) fn with_dependencies_and_video_transport(
        config: Arc<ArcSwap<Config>>,
        config_path: PathBuf,
        process: Arc<ObsProcessManager>,
        transport: Arc<dyn ObsImageTransport>,
        video_transport: Arc<dyn super::video::ObsVideoTransport>,
        images: ImageStore,
    ) -> Arc<Self> {
        Self::with_dependencies_and_config_lock(
            config,
            config_path,
            process,
            transport,
            video_transport,
            images,
            Arc::new(Mutex::new(())),
        )
    }

    fn with_dependencies_and_config_lock(
        config: Arc<ArcSwap<Config>>,
        config_path: PathBuf,
        process: Arc<ObsProcessManager>,
        transport: Arc<dyn ObsImageTransport>,
        video_transport: Arc<dyn super::video::ObsVideoTransport>,
        images: ImageStore,
        config_write_lock: Arc<Mutex<()>>,
    ) -> Arc<Self> {
        let (events, _) = broadcast::channel(128);
        let studio = config.load().studio.clone();
        let mut snapshot = StudioSnapshot::disabled(studio);
        snapshot.enabled = snapshot.config.enabled;
        let journal_root = config_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("studio");
        let video = VideoController::new(
            config.clone(),
            config_path.clone(),
            config_write_lock.clone(),
            video_transport,
            VideoJournalStore::new(journal_root),
        );
        snapshot.video = video.snapshot();
        Arc::new(Self {
            config,
            config_path,
            state: Mutex::new(ControllerState {
                revision: 0,
                snapshot,
            }),
            events,
            process,
            transport,
            video,
            images,
            slot_locks: Mutex::new(HashMap::new()),
            image_operation_lock: AsyncMutex::new(()),
            stream_operation_lock: AsyncMutex::new(()),
            connection_lock: Arc::new(AsyncMutex::new(())),
            config_write_lock,
            window_attention_previous: Mutex::new(None),
            window_attention_probe_running: AtomicBool::new(false),
            event_loop_started: AtomicBool::new(false),
            reconnect_running: AtomicBool::new(false),
            reconnect_generation: AtomicU64::new(0),
            connection_epoch: AtomicU64::new(0),
        })
    }

    pub fn refresh_config(&self) {
        let studio = self.studio_config();
        self.video.sync_config();
        let video = self.video.snapshot();
        let mut state = self.state.lock();
        let was_enabled = state.snapshot.enabled;
        state.revision = state.revision.saturating_add(1);
        state.snapshot.revision = state.revision;
        state.snapshot.config = studio.clone();
        state.snapshot.enabled = studio.enabled;
        state.snapshot.video = video;
        if !studio.enabled {
            state.snapshot.obs = ObsConnectionSnapshot::default();
            state.snapshot.stream = StreamSnapshot::default();
            state.snapshot.image.apply = ImageApplySnapshot::Idle;
            *self.window_attention_previous.lock() = None;
        }
        let event = StudioEvent {
            revision: state.revision,
            snapshot: state.snapshot.clone(),
        };
        drop(state);
        let _ = self.events.send(event);
        if !studio.enabled {
            self.connection_epoch.fetch_add(1, Ordering::AcqRel);
            self.cancel_reconnect();
        }
        if was_enabled && !studio.enabled {
            self.rollback_disabled_studio();
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<StudioEvent> {
        self.events.subscribe()
    }

    pub fn snapshot_sync(&self) -> StudioSnapshot {
        self.state.lock().snapshot.clone()
    }

    pub async fn snapshot(self: &Arc<Self>) -> StudioSnapshot {
        let snapshot = self.snapshot_sync();
        if !snapshot.enabled
            || !matches!(
                snapshot.obs.phase,
                ObsConnectionPhase::Launching
                    | ObsConnectionPhase::Connecting
                    | ObsConnectionPhase::Ready
                    | ObsConnectionPhase::NeedsAttention
                    | ObsConnectionPhase::Reconnecting
            )
        {
            return snapshot;
        }
        self.poll_window_attention().await;
        let snapshot = self.snapshot_sync();
        if snapshot.obs.phase != ObsConnectionPhase::Ready {
            return snapshot;
        }
        match tokio::time::timeout(Duration::from_millis(700), self.transport.stream_status()).await
        {
            Ok(Ok(status)) => {
                let active = status.active;
                let was_live = matches!(
                    snapshot.stream.phase,
                    StreamPhase::Live | StreamPhase::Unknown
                );
                self.apply_stream_status(status);
                if was_live && !active {
                    if let Err(error) = self.video.after_stop().await {
                        tracing::debug!(
                            code = error.code(),
                            "video stream-stop reconciliation needs attention"
                        );
                    }
                    self.sync_video_snapshot();
                }
                self.snapshot_sync()
            }
            _ => snapshot,
        }
    }

    async fn poll_window_attention(self: &Arc<Self>) {
        if self
            .window_attention_probe_running
            .swap(true, Ordering::AcqRel)
        {
            return;
        }
        let _probe_running = AtomicFlagGuard(&self.window_attention_probe_running);
        let process = self.process.clone();
        let attention = tokio::task::spawn_blocking(move || process.attention_state())
            .await
            .unwrap_or(WindowAttentionState::Unknown);
        if !self.studio_config().enabled {
            return;
        }
        match attention {
            WindowAttentionState::SuspectedModal => {
                let current = self.snapshot_sync();
                let mut previous = self.window_attention_previous.lock();
                if previous.is_none() {
                    *previous = Some((current.obs.phase, current.obs.message.clone()));
                }
                drop(previous);
                if current.obs.phase != ObsConnectionPhase::NeedsAttention
                    || current.obs.message.as_deref() != Some(WINDOW_ATTENTION_MESSAGE)
                {
                    self.publish_obs(
                        ObsConnectionPhase::NeedsAttention,
                        Some(WINDOW_ATTENTION_MESSAGE.into()),
                    );
                }
            }
            WindowAttentionState::Clear => {
                let previous = self.window_attention_previous.lock().take();
                if let Some((phase, message)) = previous {
                    self.restore_after_window_attention(phase, message).await;
                }
            }
            WindowAttentionState::Unknown => {}
        }
    }

    async fn restore_after_window_attention(
        self: &Arc<Self>,
        previous_phase: ObsConnectionPhase,
        previous_message: Option<String>,
    ) {
        if previous_phase != ObsConnectionPhase::Ready {
            self.publish_obs(previous_phase, previous_message);
            return;
        }
        match tokio::time::timeout(Duration::from_millis(700), self.transport.stream_status()).await
        {
            Ok(Ok(status)) => {
                self.apply_stream_status(status);
                self.publish_obs(ObsConnectionPhase::Ready, None);
                self.refresh_slots().await;
            }
            _ => {
                self.publish_obs(
                    ObsConnectionPhase::Reconnecting,
                    Some("OBS の確認ダイアログは閉じましたが、接続を再確認しています。".into()),
                );
                self.schedule_reconnect(Arc::downgrade(self));
            }
        }
    }

    pub async fn prepare(self: &Arc<Self>) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        self.cancel_reconnect();
        self.publish_obs(
            ObsConnectionPhase::Launching,
            Some("OBS を確認しています。".into()),
        );
        let config = self.studio_config();
        let process = self.process.clone();
        let collection = config.scene_collection.clone();
        let scene = config.scene_name.clone();
        let background = config.hide_obs_when_ready;
        let running = match tokio::task::spawn_blocking(move || {
            if let Some(pid) = process.running_pid() {
                return Ok((pid, false));
            }
            if !config.launch_obs {
                return Err(StudioError::ObsNotRunning);
            }
            let pid =
                process.ensure_running(collection.as_deref(), scene.as_deref(), background)?;
            if process.wait_until_running(pid, Duration::from_secs(10)) {
                Ok((pid, true))
            } else {
                Err(StudioError::ObsNotRunning)
            }
        })
        .await
        .map_err(|_| StudioError::ObsNotRunning)
        .and_then(|result| result)
        {
            Ok(running) => running,
            Err(error) => {
                self.publish_obs_failure(&error);
                return Err(error);
            }
        };
        let (_pid, launched) = running;
        if launched {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        self.connect_after_process_ready().await
    }

    async fn connect_after_process_ready(self: &Arc<Self>) -> Result<StudioSnapshot, StudioError> {
        self.publish_obs(
            ObsConnectionPhase::Connecting,
            Some("OBS WebSocket へ接続しています。".into()),
        );
        if let Err(error) = self.start_event_loop().await {
            self.publish_obs_failure(&error);
            if Self::should_retry_connection(&error) {
                self.schedule_reconnect(Arc::downgrade(self));
            }
            return Err(error);
        }
        if let Err(error) = self.connect_and_sync().await {
            self.publish_obs_failure(&error);
            if Self::should_retry_connection(&error) {
                self.schedule_reconnect(Arc::downgrade(self));
            }
            return Err(error);
        }
        let owned_pid = self.process.owned_pid();
        self.mutate_snapshot(|snapshot| {
            snapshot.obs.owned_pid = owned_pid;
            snapshot.obs.phase = ObsConnectionPhase::Ready;
            snapshot.obs.message = None;
        });
        self.refresh_slots().await;
        self.hide_owned_obs_if_configured().await;
        Ok(self.snapshot().await)
    }

    async fn hide_owned_obs_if_configured(self: &Arc<Self>) {
        let config = self.studio_config();
        if !config.hide_obs_when_ready || self.process.owned_pid().is_none() {
            return;
        }
        let process = self.process.clone();
        let minimized = tokio::task::spawn_blocking(move || process.minimize_owned()).await;
        if !matches!(minimized, Ok(Ok(()))) {
            self.mutate_snapshot(|snapshot| {
                snapshot.obs.message = Some(
                    "OBS は準備済みですが、この環境では自動最小化できません。OBS を表示で前面へ戻せます。"
                        .into(),
                );
            });
        }
    }

    pub async fn show_obs(self: &Arc<Self>) -> Result<(), StudioError> {
        self.ensure_enabled()?;
        let process = self.process.clone();
        let config = self.studio_config();
        let _pid = tokio::task::spawn_blocking(move || {
            process.show(
                config.scene_collection.as_deref(),
                config.scene_name.as_deref(),
            )
        })
        .await
        .map_err(|_| StudioError::ObsNotRunning)??;
        self.mutate_snapshot(|snapshot| {
            snapshot.obs.owned_pid = self.process.owned_pid();
            snapshot.obs.message = Some("OBS を前面へ表示しました。".into());
        });
        Ok(())
    }

    pub fn shutdown_owned_obs(&self) -> Result<(), StudioError> {
        self.process.shutdown_owned()
    }

    pub async fn start_stream(self: &Arc<Self>) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        let _stream_guard = self
            .stream_operation_lock
            .try_lock()
            .map_err(|_| StudioError::Busy)?;
        let current = self.snapshot_sync();
        if !matches!(current.stream.phase, StreamPhase::Idle | StreamPhase::Error) {
            return Err(StudioError::StreamStartFailed("stream is not idle".into()));
        }
        self.video.before_start().await?;
        self.sync_video_snapshot();
        self.mutate_snapshot(|snapshot| {
            snapshot.stream.phase = StreamPhase::Starting;
            snapshot.stream.message = None;
        });
        if let Err(error) = self.transport.start_stream().await {
            self.video.cancel_start().await;
            self.sync_video_snapshot();
            self.publish_stream(StreamPhase::Error, Some(error.safe_message().into()));
            return Err(error);
        }
        let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
        while tokio::time::Instant::now() < deadline {
            if let Ok(status) = self.transport.stream_status().await {
                if status.active {
                    self.apply_stream_status(status);
                    self.sync_video_snapshot();
                    self.start_event_loop().await?;
                    return Ok(self.snapshot().await);
                }
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        self.publish_stream(
            StreamPhase::Error,
            Some("配信開始を確認できませんでした。OBS を表示してください。".into()),
        );
        self.sync_video_snapshot();
        Err(StudioError::StreamStartFailed(
            "OBS did not report an active stream".into(),
        ))
    }

    pub async fn stop_stream(self: &Arc<Self>) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        let _stream_guard = self
            .stream_operation_lock
            .try_lock()
            .map_err(|_| StudioError::Busy)?;
        let current = self.snapshot_sync();
        if !matches!(
            current.stream.phase,
            StreamPhase::Live | StreamPhase::Unknown
        ) {
            return Err(StudioError::StreamStopFailed("stream is not live".into()));
        }
        self.mutate_snapshot(|snapshot| {
            snapshot.stream.phase = StreamPhase::Stopping;
            snapshot.stream.message = None;
        });
        if let Err(error) = self.transport.stop_stream().await {
            self.publish_stream(StreamPhase::Error, Some(error.safe_message().into()));
            return Err(error);
        }
        let deadline = tokio::time::Instant::now() + STOP_STREAM_CONFIRM_TIMEOUT;
        while tokio::time::Instant::now() < deadline {
            if let Ok(status) = self.transport.stream_status().await {
                if !status.active {
                    self.apply_stream_status(status);
                    self.video.after_stop().await?;
                    self.sync_video_snapshot();
                    return Ok(self.snapshot().await);
                }
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        self.publish_stream(
            StreamPhase::Error,
            Some("配信停止を確認できませんでした。OBS を表示してください。".into()),
        );
        self.sync_video_snapshot();
        Err(StudioError::StreamStopFailed(
            "OBS did not report an inactive stream".into(),
        ))
    }

    pub async fn create_managed_slot(
        self: &Arc<Self>,
        label: String,
        fit: ImageFit,
    ) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        self.ensure_image_configuration_unlocked()?;
        let label = label.trim();
        if label.is_empty() || label.chars().count() > 64 {
            return Err(StudioError::InvalidInput(
                "slot label must be 1..=64 characters".into(),
            ));
        }
        let scene = self
            .studio_config()
            .scene_name
            .or_else(|| self.snapshot_sync().obs.scene)
            .unwrap_or_else(|| "NicoFlow".into());
        let source_name = format!("NicoFlow Image - {label}");
        if self
            .studio_config()
            .image_slots
            .iter()
            .any(|slot| slot.source_name == source_name)
        {
            return Err(StudioError::InvalidInput(
                "slot source name already exists".into(),
            ));
        }
        let slot = ImageSlotConfig {
            id: uuid::Uuid::new_v4().to_string(),
            label: label.into(),
            source_name,
            source_uuid: None,
            scene_name: scene,
            mode: ImageSlotMode::Managed,
            fit,
            manage_transform: true,
            current_asset_id: None,
            transform_snapshot: None,
        };
        self.update_studio_config(|studio| studio.image_slots.push(slot))?;
        self.video.invalidate_image_composition();
        self.sync_video_snapshot();
        self.refresh_slots().await;
        Ok(self.snapshot().await)
    }

    pub async fn bind_image_source(
        self: &Arc<Self>,
        slot_id: &str,
        source_name: &str,
        scene_name: Option<String>,
        manage_transform: bool,
    ) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        self.ensure_image_configuration_unlocked()?;
        if self
            .studio_config()
            .image_slots
            .iter()
            .any(|slot| slot.id != slot_id && slot.source_name == source_name)
        {
            return Err(StudioError::InvalidInput(
                "OBS source is already bound to another slot".into(),
            ));
        }
        let kind = self
            .transport
            .input_kind(source_name)
            .await?
            .ok_or_else(|| StudioError::SourceNotFound(source_name.into()))?;
        if kind != "image_source" {
            return Err(StudioError::SourceKindMismatch(source_name.into()));
        }
        let scene = scene_name
            .filter(|value| !value.trim().is_empty())
            .or_else(|| self.studio_config().scene_name)
            .or_else(|| self.snapshot_sync().obs.scene)
            .ok_or_else(|| StudioError::InvalidInput("scene name is required".into()))?;
        let item = self
            .transport
            .scene_item(&scene, source_name)
            .await?
            .ok_or_else(|| StudioError::SourceNotFound(source_name.into()))?;
        let transform_snapshot = if manage_transform {
            let transform = self.transport.transform(&scene, item.item_id).await?;
            Some(crate::config::ObsTransformSnapshot {
                position_x: transform.position_x,
                position_y: transform.position_y,
                scale_x: transform.scale_x,
                scale_y: transform.scale_y,
                rotation: transform.rotation,
                alignment: transform.alignment,
                bounds_type: transform.bounds_type,
                bounds_alignment: transform.bounds_alignment,
                bounds_width: transform.bounds_width,
                bounds_height: transform.bounds_height,
                crop_left: transform.crop_left,
                crop_right: transform.crop_right,
                crop_top: transform.crop_top,
                crop_bottom: transform.crop_bottom,
            })
        } else {
            None
        };
        self.update_studio_config(|studio| {
            if let Some(slot) = studio
                .image_slots
                .iter_mut()
                .find(|slot| slot.id == slot_id)
            {
                slot.source_name = source_name.into();
                slot.scene_name = scene.clone();
                slot.mode = ImageSlotMode::Bound;
                slot.manage_transform = manage_transform;
                slot.transform_snapshot = transform_snapshot.clone();
            } else {
                studio.image_slots.push(ImageSlotConfig {
                    id: slot_id.into(),
                    label: source_name.into(),
                    source_name: source_name.into(),
                    source_uuid: None,
                    scene_name: scene.clone(),
                    mode: ImageSlotMode::Bound,
                    fit: ImageFit::Contain,
                    manage_transform,
                    current_asset_id: None,
                    transform_snapshot: transform_snapshot.clone(),
                });
            }
        })?;
        self.video.invalidate_image_composition();
        self.sync_video_snapshot();
        self.refresh_slots().await;
        Ok(self.snapshot().await)
    }

    pub async fn import_image(
        self: &Arc<Self>,
        slot_id: String,
        original_name: String,
        bytes: Vec<u8>,
    ) -> Result<ImportedAsset, StudioError> {
        self.ensure_enabled()?;
        let _operation_guard = self
            .image_operation_lock
            .try_lock()
            .map_err(|_| StudioError::Busy)?;
        self.slot_config(&slot_id)?;
        if bytes.len() as u64 > MAX_IMAGE_BYTES {
            return Err(StudioError::ImageTooLarge);
        }
        self.publish_apply(ImageApplySnapshot::Importing {
            slot_id: slot_id.clone(),
            progress: None,
        });
        let store = self.images.clone();
        let retain = self.studio_config().retain_image_versions;
        let task_slot = slot_id.clone();
        let result = tokio::task::spawn_blocking(move || {
            store.import_bytes(&task_slot, &original_name, &bytes, retain)
        })
        .await
        .map_err(|_| StudioError::ImageStoreWriteFailed)?;
        match result {
            Ok(imported) => {
                self.publish_apply(ImageApplySnapshot::Idle);
                self.refresh_slots().await;
                Ok(imported)
            }
            Err(error) => {
                self.publish_apply(ImageApplySnapshot::Failed {
                    slot_id,
                    code: error.code().into(),
                    previous_preserved: true,
                    message: Some(error.safe_message().into()),
                });
                Err(error)
            }
        }
    }

    pub async fn apply_image(
        self: &Arc<Self>,
        slot_id: &str,
        asset_id: &str,
    ) -> Result<ApplyResult, StudioError> {
        self.ensure_enabled()?;
        let _operation_guard = self
            .image_operation_lock
            .try_lock()
            .map_err(|_| StudioError::Busy)?;
        let lock = self.slot_lock(slot_id);
        let _guard = lock.try_lock().map_err(|_| StudioError::Busy)?;
        if let Some(intent) = self.images.load_apply_intent()? {
            self.reconcile_intent(intent).await?;
        }
        self.publish_apply(ImageApplySnapshot::Applying {
            slot_id: slot_id.into(),
            asset_id: asset_id.into(),
        });
        let result = self.apply_asset(slot_id, asset_id).await;
        match &result {
            Ok(applied) => {
                self.publish_apply(ImageApplySnapshot::Applied {
                    slot_id: slot_id.into(),
                    asset_id: asset_id.into(),
                    operation_id: Some(applied.operation_id.clone()),
                });
                self.refresh_slots().await;
            }
            Err(StudioError::ImageApplyUncertain) => {
                self.publish_apply(ImageApplySnapshot::Uncertain {
                    slot_id: slot_id.into(),
                    message: StudioError::ImageApplyUncertain.safe_message().into(),
                });
            }
            Err(error) => {
                self.publish_apply(ImageApplySnapshot::Failed {
                    slot_id: slot_id.into(),
                    code: error.code().into(),
                    previous_preserved: true,
                    message: Some(error.safe_message().into()),
                });
            }
        }
        result
    }

    pub async fn restore_image(
        self: &Arc<Self>,
        slot_id: &str,
        asset_id: &str,
    ) -> Result<ApplyResult, StudioError> {
        self.apply_image(slot_id, asset_id).await
    }

    pub async fn set_image_fit(
        self: &Arc<Self>,
        slot_id: &str,
        fit: ImageFit,
    ) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        self.ensure_image_configuration_unlocked()?;
        let _operation_guard = self
            .image_operation_lock
            .try_lock()
            .map_err(|_| StudioError::Busy)?;
        let lock = self.slot_lock(slot_id);
        let _guard = lock.try_lock().map_err(|_| StudioError::Busy)?;
        let slot = self.slot_config(slot_id)?;
        if !slot.manage_transform {
            return Err(StudioError::InvalidInput(
                "transform management is disabled for this slot".into(),
            ));
        }
        let previous_fit = slot.fit;
        let previous_transform = if let Some(item) = self
            .transport
            .scene_item(&slot.scene_name, &slot.source_name)
            .await?
        {
            Some(
                self.transport
                    .transform(&slot.scene_name, item.item_id)
                    .await?,
            )
        } else {
            None
        };
        if let Some(asset_id) = slot.current_asset_id.as_deref() {
            let asset = self.images.load_asset(slot_id, asset_id)?;
            let item = self
                .transport
                .scene_item(&slot.scene_name, &slot.source_name)
                .await?
                .ok_or_else(|| StudioError::SourceNotFound(slot.source_name.clone()))?;
            let canvas = self.transport.canvas_size(&slot.scene_name).await?;
            let transform = fit_transform(&asset, canvas, fit);
            if let Err(error) = self
                .transport
                .set_transform(&slot.scene_name, item.item_id, &transform)
                .await
            {
                if let Some(previous) = previous_transform {
                    let _ = self
                        .transport
                        .set_transform(&slot.scene_name, item.item_id, &previous)
                        .await;
                }
                return Err(error);
            }
        }
        if let Err(error) = self.update_studio_config(|studio| {
            if let Some(slot) = studio
                .image_slots
                .iter_mut()
                .find(|slot| slot.id == slot_id)
            {
                slot.fit = fit;
            }
        }) {
            if let Some(transform) = previous_transform {
                if let Ok(Some(item)) = self
                    .transport
                    .scene_item(&slot.scene_name, &slot.source_name)
                    .await
                {
                    let _ = self
                        .transport
                        .set_transform(&slot.scene_name, item.item_id, &transform)
                        .await;
                }
            }
            self.set_slot_fit_in_memory(slot_id, previous_fit);
            return Err(error);
        }
        self.video.invalidate_image_composition();
        self.sync_video_snapshot();
        self.refresh_slots().await;
        Ok(self.snapshot().await)
    }

    pub fn image_data_url(
        &self,
        slot_id: &str,
        asset_id: &str,
        thumbnail: bool,
    ) -> Result<String, StudioError> {
        let asset = self.images.load_asset(slot_id, asset_id)?;
        let relative = if thumbnail {
            asset
                .thumbnail_path
                .as_deref()
                .unwrap_or(asset.path.as_str())
        } else {
            asset.path.as_str()
        };
        let path = if Path::new(relative).is_absolute() {
            PathBuf::from(relative)
        } else {
            self.images.root().join(relative)
        };
        let path = canonical_existing(&path)?;
        let root = canonical_existing(self.images.root())?;
        if !path.starts_with(&root) {
            return Err(StudioError::ImageCorrupt);
        }
        let bytes = std::fs::read(&path).map_err(|_| StudioError::ImageCorrupt)?;
        let media_type = match path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("png") => "image/png",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("webp") => "image/webp",
            _ => "application/octet-stream",
        };
        use base64::Engine;
        Ok(format!(
            "data:{media_type};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ))
    }

    async fn apply_asset(&self, slot_id: &str, asset_id: &str) -> Result<ApplyResult, StudioError> {
        let slot = self.slot_config(slot_id)?;
        let asset = self.images.load_asset(slot_id, asset_id)?;
        let canonical_target = canonical_existing(Path::new(&asset.path))?;
        let canonical_root = canonical_existing(self.images.root())?;
        if !canonical_target.starts_with(&canonical_root) {
            return Err(StudioError::InvalidInput(
                "asset path is outside the managed root".into(),
            ));
        }
        let kind = self.transport.input_kind(&slot.source_name).await?;
        let mut created_source = false;
        if kind.is_none() {
            if slot.mode == ImageSlotMode::Managed {
                self.transport
                    .create_image_input(&slot.scene_name, &slot.source_name, &canonical_target)
                    .await?;
                created_source = true;
            } else {
                return Err(StudioError::SourceNotFound(slot.source_name.clone()));
            }
        } else if kind.as_deref() != Some("image_source") {
            return Err(StudioError::SourceKindMismatch(slot.source_name.clone()));
        }
        let item = match self
            .transport
            .ensure_scene_item(&slot.scene_name, &slot.source_name)
            .await
        {
            Ok(item) => item,
            Err(error) => {
                if created_source {
                    let _ = self.transport.remove_input(&slot.source_name).await;
                }
                return Err(error);
            }
        };
        let from_file = match self.transport.image_file(&slot.source_name).await {
            Ok(path) => Some(path),
            Err(StudioError::SourceKindMismatch(_)) => None,
            Err(error) => {
                if created_source {
                    let _ = self.transport.remove_input(&slot.source_name).await;
                }
                return Err(error);
            }
        };
        if from_file
            .as_deref()
            .is_some_and(|path| same_file(path, &canonical_target))
            && slot.current_asset_id.as_deref() == Some(asset_id)
            && !created_source
        {
            return Ok(ApplyResult {
                operation_id: uuid::Uuid::new_v4().to_string(),
                slot_id: slot_id.into(),
                asset_id: asset_id.into(),
                already_applied: true,
                message: "同じ画像が適用済みです。".into(),
            });
        }

        let (target_transform, previous_transform) = if slot.manage_transform {
            let canvas = match self.transport.canvas_size(&slot.scene_name).await {
                Ok(canvas) => canvas,
                Err(error) => {
                    if created_source {
                        let _ = self.transport.remove_input(&slot.source_name).await;
                    }
                    return Err(error);
                }
            };
            let previous = match self
                .transport
                .transform(&slot.scene_name, item.item_id)
                .await
            {
                Ok(transform) => transform,
                Err(error) => {
                    if created_source {
                        let _ = self.transport.remove_input(&slot.source_name).await;
                    }
                    return Err(error);
                }
            };
            (
                Some(fit_transform(&asset, canvas, slot.fit)),
                Some(previous),
            )
        } else {
            (None, None)
        };
        let operation_id = uuid::Uuid::new_v4().to_string();
        let mut intent = ApplyIntent {
            operation_id: operation_id.clone(),
            slot_id: slot_id.into(),
            from_asset_id: slot.current_asset_id.clone(),
            from_file: from_file
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
            from_transform: previous_transform.as_ref().map(transform_to_snapshot),
            to_asset_id: asset_id.into(),
            to_file: canonical_target.to_string_lossy().into_owned(),
            to_transform: target_transform.as_ref().map(transform_to_snapshot),
            phase: ApplyIntentPhase::Prepared,
            created_at: now_rfc3339(),
        };
        if let Err(error) = self.images.save_apply_intent(&intent) {
            if created_source {
                let _ = self.transport.remove_input(&slot.source_name).await;
            }
            return Err(error);
        }

        if let Err(error) = self
            .transport
            .set_image_file(&slot.source_name, &canonical_target)
            .await
        {
            return self
                .finish_apply_failure(&intent, &slot.source_name, created_source, error)
                .await;
        }
        let observed = match self.transport.image_file(&slot.source_name).await {
            Ok(path) => path,
            Err(error) => {
                return self
                    .rollback_or_uncertain(
                        &intent,
                        &slot,
                        item,
                        created_source,
                        previous_transform.clone(),
                        error,
                    )
                    .await;
            }
        };
        if !same_file(&observed, &canonical_target) {
            return self
                .rollback_or_uncertain(
                    &intent,
                    &slot,
                    item,
                    created_source,
                    previous_transform.clone(),
                    StudioError::ImageApplyFailed("file readback mismatch".into()),
                )
                .await;
        }
        intent.phase = ApplyIntentPhase::ObsApplied;
        if let Err(error) = self.images.save_apply_intent(&intent) {
            return self
                .rollback_or_uncertain(
                    &intent,
                    &slot,
                    item,
                    created_source,
                    previous_transform.clone(),
                    error,
                )
                .await;
        }

        if let Some(target_transform) = target_transform.as_ref() {
            if let Err(error) = self
                .transport
                .set_transform(&slot.scene_name, item.item_id, target_transform)
                .await
            {
                return self
                    .rollback_or_uncertain(
                        &intent,
                        &slot,
                        item,
                        created_source,
                        previous_transform.clone(),
                        error,
                    )
                    .await;
            }
        }

        if let Err(error) = self.images.commit_current(
            slot_id,
            asset_id,
            self.studio_config().retain_image_versions,
            &HashSet::from([asset_id.to_string()]),
        ) {
            return self
                .rollback_or_uncertain(
                    &intent,
                    &slot,
                    item,
                    created_source,
                    previous_transform.clone(),
                    StudioError::ConfigWriteFailed(error.to_string()),
                )
                .await;
        }
        if let Err(error) = self.update_slot_current_asset(slot_id, Some(asset_id)) {
            let _ = self
                .images
                .reset_current(slot_id, slot.current_asset_id.as_deref());
            return self
                .rollback_or_uncertain(
                    &intent,
                    &slot,
                    item,
                    created_source,
                    previous_transform,
                    error,
                )
                .await;
        }
        intent.phase = ApplyIntentPhase::Persisted;
        if let Err(error) = self.images.save_apply_intent(&intent) {
            tracing::warn!(
                %error,
                connection_epoch = self.connection_epoch.load(Ordering::Acquire),
                operation_id = %operation_id,
                slot_id = %slot_id,
                asset_id = %asset_id,
                "studio could not persist the final apply intent phase; keeping the applied image"
            );
        }
        if let Err(error) = self.images.clear_apply_intent() {
            tracing::warn!(
                %error,
                connection_epoch = self.connection_epoch.load(Ordering::Acquire),
                operation_id = %operation_id,
                slot_id = %slot_id,
                asset_id = %asset_id,
                "studio apply intent cleanup was deferred to reconciliation"
            );
        }
        Ok(ApplyResult {
            operation_id,
            slot_id: slot_id.into(),
            asset_id: asset_id.into(),
            already_applied: false,
            message: "画像を適用しました。".into(),
        })
    }

    async fn finish_apply_failure(
        &self,
        intent: &ApplyIntent,
        source_name: &str,
        created_source: bool,
        error: StudioError,
    ) -> Result<ApplyResult, StudioError> {
        let old_restored = match (
            self.transport.image_file(source_name).await,
            &intent.from_file,
        ) {
            (Ok(current), Some(from)) => same_file(&current, Path::new(from)),
            (Ok(_), None) => created_source,
            (Err(_), _) => true,
        };
        if created_source {
            let _ = self.transport.remove_input(source_name).await;
        }
        if old_restored {
            let _ = self.images.clear_apply_intent();
            Err(error)
        } else {
            Err(StudioError::ImageApplyUncertain)
        }
    }

    async fn rollback_or_uncertain(
        &self,
        intent: &ApplyIntent,
        slot: &ImageSlotConfig,
        item: SceneItemRef,
        created_source: bool,
        previous_transform: Option<ObsTransform>,
        original_error: StudioError,
    ) -> Result<ApplyResult, StudioError> {
        let rollback_ok = if let Some(from_file) = &intent.from_file {
            self.transport
                .set_image_file(&slot.source_name, Path::new(from_file))
                .await
                .is_ok()
                && self
                    .transport
                    .image_file(&slot.source_name)
                    .await
                    .is_ok_and(|path| same_file(&path, Path::new(from_file)))
        } else if created_source {
            self.transport.remove_input(&slot.source_name).await.is_ok()
        } else {
            false
        };
        if rollback_ok {
            if let Some(previous_transform) = previous_transform {
                let _ = self
                    .transport
                    .set_transform(&slot.scene_name, item.item_id, &previous_transform)
                    .await;
            }
            let _ = self.images.clear_apply_intent();
            Err(original_error)
        } else {
            Err(StudioError::ImageApplyUncertain)
        }
    }

    async fn reconcile_intent(&self, intent: ApplyIntent) -> Result<(), StudioError> {
        let slot = self.slot_config(&intent.slot_id)?;
        let observed = self.transport.image_file(&slot.source_name).await;
        let studio = self.studio_config();
        let configured = studio
            .image_slots
            .iter()
            .find(|slot| slot.id == intent.slot_id)
            .and_then(|slot| slot.current_asset_id.as_deref());
        match observed {
            Ok(file) if same_file(&file, Path::new(&intent.to_file)) => {
                if let Some(transform) = intent.to_transform.as_ref() {
                    let item = self
                        .transport
                        .scene_item(&slot.scene_name, &slot.source_name)
                        .await?
                        .ok_or_else(|| StudioError::SourceNotFound(slot.source_name.clone()))?;
                    self.transport
                        .set_transform(
                            &slot.scene_name,
                            item.item_id,
                            &transform_from_snapshot(transform),
                        )
                        .await?;
                }
                if configured != Some(intent.to_asset_id.as_str()) {
                    self.images.commit_current(
                        &intent.slot_id,
                        &intent.to_asset_id,
                        studio.retain_image_versions,
                        &HashSet::from([intent.to_asset_id.clone()]),
                    )?;
                    self.update_slot_current_asset(&intent.slot_id, Some(&intent.to_asset_id))?;
                }
                if let Err(error) = self.images.clear_apply_intent() {
                    tracing::warn!(
                        %error,
                        connection_epoch = self.connection_epoch.load(Ordering::Acquire),
                        operation_id = %intent.operation_id,
                        slot_id = %intent.slot_id,
                        asset_id = %intent.to_asset_id,
                        "studio reconciled apply intent cleanup failed"
                    );
                }
                Ok(())
            }
            Ok(file)
                if intent
                    .from_file
                    .as_deref()
                    .is_some_and(|from| same_file(&file, Path::new(from))) =>
            {
                if configured != intent.from_asset_id.as_deref() {
                    let _ = self
                        .images
                        .reset_current(&intent.slot_id, intent.from_asset_id.as_deref());
                    self.update_slot_current_asset(
                        &intent.slot_id,
                        intent.from_asset_id.as_deref(),
                    )?;
                }
                if let Some(transform) = intent.from_transform.as_ref() {
                    if let Some(item) = self
                        .transport
                        .scene_item(&slot.scene_name, &slot.source_name)
                        .await?
                    {
                        self.transport
                            .set_transform(
                                &slot.scene_name,
                                item.item_id,
                                &transform_from_snapshot(transform),
                            )
                            .await?;
                    }
                }
                if let Err(error) = self.images.clear_apply_intent() {
                    tracing::warn!(
                        %error,
                        connection_epoch = self.connection_epoch.load(Ordering::Acquire),
                        operation_id = %intent.operation_id,
                        slot_id = %intent.slot_id,
                        asset_id = %intent.to_asset_id,
                        "studio reconciled rollback intent cleanup failed"
                    );
                }
                Ok(())
            }
            _ => {
                self.publish_apply(ImageApplySnapshot::Uncertain {
                    slot_id: intent.slot_id,
                    message: StudioError::ImageApplyUncertain.safe_message().into(),
                });
                Err(StudioError::ImageApplyUncertain)
            }
        }
    }

    async fn refresh_slots(&self) {
        let config = self.studio_config();
        let ready = self.snapshot_sync().obs.phase == ObsConnectionPhase::Ready;
        let mut slots = Vec::with_capacity(config.image_slots.len());
        for slot in &config.image_slots {
            let (available, message) = if ready {
                let kind = self
                    .transport
                    .input_kind(&slot.source_name)
                    .await
                    .ok()
                    .flatten();
                let item = self
                    .transport
                    .scene_item(&slot.scene_name, &slot.source_name)
                    .await
                    .ok()
                    .flatten();
                if kind.as_deref() != Some("image_source") {
                    let awaiting_first_apply = kind.is_none()
                        && slot.mode == ImageSlotMode::Managed
                        && slot.current_asset_id.is_none();
                    let message = if awaiting_first_apply {
                        None
                    } else if kind.is_some() {
                        Some("画像ソースではありません。再登録してください。")
                    } else {
                        Some("管理対象ソースが見つかりません。再作成してください。")
                    };
                    (awaiting_first_apply, message.map(Into::into))
                } else if item.is_none() {
                    (false, Some("シーン内の画像ソースが見つかりません。".into()))
                } else {
                    (true, None)
                }
            } else {
                (false, None)
            };
            slots.push(self.images.slot_snapshot(slot, available, message));
        }
        self.mutate_snapshot(|snapshot| {
            snapshot.image.slots = slots;
            if snapshot.image.active_slot_id.is_none() {
                snapshot.image.active_slot_id =
                    snapshot.image.slots.first().map(|slot| slot.id.clone());
            }
        });
    }

    fn publish_apply(&self, apply: ImageApplySnapshot) {
        self.mutate_snapshot(|snapshot| snapshot.image.apply = apply);
    }

    fn publish_stream(&self, phase: StreamPhase, message: Option<String>) {
        self.mutate_snapshot(|snapshot| {
            snapshot.stream.phase = phase;
            snapshot.stream.message = message;
        });
    }

    fn publish_obs(&self, phase: ObsConnectionPhase, message: Option<String>) {
        self.mutate_snapshot(|snapshot| {
            snapshot.obs.owned_pid = self.process.owned_pid();
            snapshot.obs.phase = phase;
            snapshot.obs.message = message;
        });
    }

    fn apply_stream_status(&self, status: super::types::StreamStatus) {
        let phase = if status.reconnecting {
            StreamPhase::Unknown
        } else if status.active {
            StreamPhase::Live
        } else {
            StreamPhase::Idle
        };
        let changed = {
            let state = self.state.lock();
            state.snapshot.stream.phase != phase
                || state.snapshot.stream.elapsed_ms != status.duration_ms
                || state.snapshot.stream.kbps != status.kbps
                || state.snapshot.stream.dropped_frames != Some(status.dropped_frames)
        };
        if changed {
            self.mutate_snapshot(|snapshot| {
                snapshot.stream.phase = phase;
                snapshot.stream.elapsed_ms = status.duration_ms;
                snapshot.stream.kbps = status.kbps;
                snapshot.stream.dropped_frames = Some(status.dropped_frames);
                snapshot.stream.message = None;
            });
        }
    }

    async fn connect_and_sync(&self) -> Result<(), StudioError> {
        let _connection_guard = self.connection_lock.lock().await;
        self.ensure_enabled()?;
        let connection_epoch = self
            .connection_epoch
            .fetch_add(1, Ordering::AcqRel)
            .saturating_add(1);
        tokio::time::timeout(
            Duration::from_secs(8),
            self.transport.connect(connection_epoch),
        )
        .await
        .map_err(|_| StudioError::ObsDisconnected)??;
        self.ensure_enabled()?;
        let scene = self.transport.current_scene().await?;
        let status = self.transport.stream_status().await?;
        self.ensure_enabled()?;
        self.mutate_snapshot(|snapshot| {
            snapshot.obs.owned_pid = self.process.owned_pid();
            snapshot.obs.phase = ObsConnectionPhase::Ready;
            snapshot.obs.scene = Some(scene.clone());
            snapshot.obs.message = None;
            snapshot.stream.elapsed_ms = status.duration_ms;
            snapshot.stream.kbps = status.kbps;
            snapshot.stream.dropped_frames = Some(status.dropped_frames);
            snapshot.stream.phase = if status.reconnecting {
                StreamPhase::Unknown
            } else if status.active {
                StreamPhase::Live
            } else {
                StreamPhase::Idle
            };
        });
        if let Err(error) = self
            .video
            .on_connected(connection_epoch, status.active)
            .await
        {
            tracing::debug!(
                code = error.code(),
                "video capability probe did not block the v2 studio connection"
            );
        }
        self.sync_video_snapshot();
        if let Some(intent) = self.images.load_apply_intent()? {
            self.reconcile_intent(intent).await?;
        }
        Ok(())
    }

    fn publish_obs_failure(&self, error: &StudioError) {
        let proposed = Self::obs_failure_phase(error);
        let current = self.snapshot_sync().obs;
        let keep_attention = matches!(
            current.phase,
            ObsConnectionPhase::NeedsAttention | ObsConnectionPhase::Incompatible
        ) && proposed == ObsConnectionPhase::Reconnecting;
        let message = if keep_attention {
            current.message
        } else {
            Some(error.safe_message().into())
        };
        self.publish_obs(
            if keep_attention {
                current.phase
            } else {
                proposed
            },
            message,
        );
    }

    fn obs_failure_phase(error: &StudioError) -> ObsConnectionPhase {
        match error {
            StudioError::Disabled => ObsConnectionPhase::Stopped,
            StudioError::ObsNotFound => ObsConnectionPhase::NotInstalled,
            StudioError::ObsVersionUnsupported => ObsConnectionPhase::Incompatible,
            StudioError::ObsDisconnected | StudioError::Io(_) | StudioError::Protocol(_) => {
                ObsConnectionPhase::Reconnecting
            }
            StudioError::InvalidInput(_)
            | StudioError::ObsNotRunning
            | StudioError::ObsAuthFailed
            | StudioError::SourceNotFound(_)
            | StudioError::SourceKindMismatch(_)
            | StudioError::ImageFormatUnsupported
            | StudioError::ImageTooLarge
            | StudioError::ImageCorrupt
            | StudioError::ImageStoreWriteFailed
            | StudioError::ImageApplyFailed(_)
            | StudioError::ImageApplyUncertain
            | StudioError::ConfigWriteFailed(_)
            | StudioError::Busy
            | StudioError::StreamStartFailed(_)
            | StudioError::StreamStopFailed(_)
            | StudioError::WindowUnsupported
            | StudioError::Video(_)
            | StudioError::VideoProtocol(_) => ObsConnectionPhase::NeedsAttention,
        }
    }

    fn should_retry_connection(error: &StudioError) -> bool {
        !matches!(
            error,
            StudioError::Disabled
                | StudioError::InvalidInput(_)
                | StudioError::ObsNotFound
                | StudioError::ObsVersionUnsupported
                | StudioError::WindowUnsupported
        )
    }

    async fn start_event_loop(self: &Arc<Self>) -> Result<(), StudioError> {
        if self.event_loop_started.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        let (sender, mut receiver) = mpsc::channel(128);
        let transport = self.transport.clone();
        let weak = Arc::downgrade(self);
        if let Err(error) = transport.subscribe(sender).await {
            self.event_loop_started.store(false, Ordering::Release);
            return Err(error);
        }
        tokio::spawn(async move {
            while let Some(event) = receiver.recv().await {
                let Some(controller) = weak.upgrade() else {
                    break;
                };
                controller.handle_obs_event(event).await;
            }
        });
        Ok(())
    }

    async fn handle_obs_event(self: &Arc<Self>, event: ObsEvent) {
        if !self.studio_config().enabled {
            return;
        }
        if event.connection_epoch != self.connection_epoch.load(Ordering::Acquire) {
            return;
        }
        match event.event {
            ObsEventKind::StreamState {
                active,
                reconnecting,
                state,
            } => {
                if let Ok(status) = self.transport.stream_status().await {
                    let active = status.active;
                    let was_live = matches!(
                        self.snapshot_sync().stream.phase,
                        StreamPhase::Live | StreamPhase::Unknown
                    );
                    self.apply_stream_status(status);
                    if was_live && !active {
                        let _ = self.video.after_stop().await;
                        self.sync_video_snapshot();
                    }
                } else {
                    let phase = if reconnecting || state.contains("reconnect") {
                        StreamPhase::Unknown
                    } else if active {
                        StreamPhase::Live
                    } else {
                        StreamPhase::Idle
                    };
                    self.publish_stream(phase, None);
                }
            }
            ObsEventKind::CurrentScene { scene } => {
                self.video.on_current_scene_changed(&scene);
                self.mutate_snapshot(|snapshot| snapshot.obs.scene = Some(scene));
            }
            ObsEventKind::InputChanged {
                input_name,
                kind,
                file,
            } => {
                if kind.as_deref().is_some_and(|kind| kind != "image_source") {
                    return;
                }
                if file.is_some() {
                    self.mutate_snapshot(|snapshot| {
                        if let Some(slot) = snapshot
                            .image
                            .slots
                            .iter_mut()
                            .find(|slot| slot.source_name == input_name)
                        {
                            slot.available = true;
                            slot.message = None;
                        }
                    });
                }
            }
            ObsEventKind::InputRemoved { input_name } => {
                self.mutate_snapshot(|snapshot| {
                    if let Some(slot) = snapshot
                        .image
                        .slots
                        .iter_mut()
                        .find(|slot| slot.source_name == input_name)
                    {
                        slot.available = false;
                        slot.message =
                            Some("管理対象ソースが削除されました。再作成してください。".into());
                    }
                });
            }
            ObsEventKind::ExitStarted | ObsEventKind::Disconnected => {
                self.connection_epoch.fetch_add(1, Ordering::AcqRel);
                self.video.on_disconnected();
                self.publish_obs(
                    ObsConnectionPhase::Reconnecting,
                    Some("OBS との接続が切れました。再接続しています。".into()),
                );
                if self.snapshot_sync().stream.phase == StreamPhase::Live {
                    self.publish_stream(
                        StreamPhase::Unknown,
                        Some("OBS の終了により配信状態を確認できません。".into()),
                    );
                }
                self.schedule_reconnect(Arc::downgrade(self));
            }
        }
    }

    fn schedule_reconnect(self: &Arc<Self>, weak: Weak<Self>) {
        if self.reconnect_running.swap(true, Ordering::AcqRel) {
            return;
        }
        let generation = self
            .reconnect_generation
            .fetch_add(1, Ordering::AcqRel)
            .saturating_add(1);
        tokio::spawn(async move {
            let mut attempt = 0usize;
            loop {
                let delay = RECONNECT_BACKOFF_MS[attempt.min(RECONNECT_BACKOFF_MS.len() - 1)];
                tokio::time::sleep(Duration::from_millis(delay)).await;
                let Some(controller) = weak.upgrade() else {
                    break;
                };
                if !controller.reconnect_is_current(generation) {
                    break;
                }
                if !controller.studio_config().enabled {
                    controller.finish_reconnect(generation);
                    break;
                }
                match controller.start_event_loop().await {
                    Ok(()) => match controller.connect_and_sync().await {
                        Ok(()) => {
                            if !controller.reconnect_is_current(generation) {
                                break;
                            }
                            controller.refresh_slots().await;
                            controller.hide_owned_obs_if_configured().await;
                            controller.publish_obs(ObsConnectionPhase::Ready, None);
                            tracing::debug!(
                                attempt = attempt.saturating_add(1),
                                "OBS reconnect recovered"
                            );
                            controller.finish_reconnect(generation);
                            break;
                        }
                        Err(error) => {
                            tracing::debug!(
                                attempt = attempt.saturating_add(1),
                                code = error.code(),
                                "OBS reconnect attempt failed"
                            );
                            controller.publish_obs_failure(&error);
                            if !Self::should_retry_connection(&error) {
                                controller.finish_reconnect(generation);
                                break;
                            }
                            attempt = attempt.saturating_add(1);
                            if Self::reconnect_requires_attention(&error, attempt) {
                                controller.publish_obs(
                                    ObsConnectionPhase::NeedsAttention,
                                    Some(RECONNECT_ATTENTION_MESSAGE.into()),
                                );
                            }
                        }
                    },
                    Err(error) => {
                        tracing::debug!(
                            attempt = attempt.saturating_add(1),
                            code = error.code(),
                            "OBS reconnect subscription failed"
                        );
                        controller.publish_obs_failure(&error);
                        if !Self::should_retry_connection(&error) {
                            controller.finish_reconnect(generation);
                            break;
                        }
                        attempt = attempt.saturating_add(1);
                        if Self::reconnect_requires_attention(&error, attempt) {
                            controller.publish_obs(
                                ObsConnectionPhase::NeedsAttention,
                                Some(RECONNECT_ATTENTION_MESSAGE.into()),
                            );
                        }
                    }
                }
            }
        });
    }

    fn reconnect_requires_attention(error: &StudioError, attempt: usize) -> bool {
        attempt >= RECONNECT_ATTENTION_AFTER_ATTEMPTS
            && matches!(
                error,
                StudioError::ObsNotRunning
                    | StudioError::ObsDisconnected
                    | StudioError::Io(_)
                    | StudioError::Protocol(_)
            )
    }

    fn reconnect_is_current(&self, generation: u64) -> bool {
        self.reconnect_generation.load(Ordering::Acquire) == generation
    }

    fn finish_reconnect(&self, generation: u64) {
        if self.reconnect_is_current(generation) {
            self.reconnect_running.store(false, Ordering::Release);
        }
    }

    fn cancel_reconnect(&self) {
        self.reconnect_generation.fetch_add(1, Ordering::AcqRel);
        self.reconnect_running.store(false, Ordering::Release);
    }

    pub fn can_disable_studio(&self) -> Result<(), StudioError> {
        self.video.can_disable_studio()
    }

    pub async fn video_accept_terms(
        self: &Arc<Self>,
        consent_version: &str,
    ) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        let result = self.video.accept_terms(consent_version).await;
        self.sync_video_snapshot();
        result.map(|_| self.snapshot_sync())
    }

    pub async fn video_set_enabled(
        self: &Arc<Self>,
        enabled: bool,
    ) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        let live = self.stream_operator_locked();
        let result = self.video.set_enabled(enabled, live).await;
        self.sync_video_snapshot();
        result.map(|_| self.snapshot_sync())
    }

    pub async fn video_list_base_scenes(self: &Arc<Self>) -> Result<Vec<SceneOption>, StudioError> {
        self.ensure_enabled()?;
        let result = self.video.list_base_scenes().await;
        self.sync_video_snapshot();
        result
    }

    pub async fn video_set_purpose(
        self: &Arc<Self>,
        purpose: crate::config::VideoPurpose,
        base_scene_selection_id: &str,
    ) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        let result = self
            .video
            .set_purpose(
                purpose,
                base_scene_selection_id,
                self.stream_operator_locked(),
            )
            .await;
        self.sync_video_snapshot();
        result.map(|_| self.snapshot_sync())
    }

    pub async fn video_list_targets(
        self: &Arc<Self>,
        role: crate::config::VideoSourceRole,
    ) -> Result<Vec<CaptureTargetOption>, StudioError> {
        self.ensure_enabled()?;
        let result = self
            .video
            .list_targets(role, self.stream_operator_locked())
            .await;
        self.sync_video_snapshot();
        result
    }

    pub async fn video_select_target(
        self: &Arc<Self>,
        role: crate::config::VideoSourceRole,
        selection_id: &str,
    ) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        let result = self
            .video
            .select_target(role, selection_id, self.stream_operator_locked())
            .await;
        self.sync_video_snapshot();
        result.map(|_| self.snapshot_sync())
    }

    pub async fn video_confirm_obs_target(self: &Arc<Self>) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        let result = self
            .video
            .confirm_obs_configured_target(
                crate::config::VideoSourceRole::Primary,
                self.stream_operator_locked(),
            )
            .await;
        self.sync_video_snapshot();
        result.map(|_| self.snapshot_sync())
    }

    pub async fn video_clear_role(
        self: &Arc<Self>,
        role: crate::config::VideoSourceRole,
    ) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        let result = self
            .video
            .clear_role(role, self.stream_operator_locked())
            .await;
        self.sync_video_snapshot();
        result.map(|_| self.snapshot_sync())
    }

    pub fn video_set_overlay_preset(
        self: &Arc<Self>,
        preset: crate::config::CameraOverlayPreset,
    ) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        let result = self
            .video
            .set_overlay_preset(preset, self.stream_operator_locked());
        self.sync_video_snapshot();
        result.map(|_| self.snapshot_sync())
    }

    pub async fn video_prepare(
        self: &Arc<Self>,
        migration_accepted: bool,
    ) -> Result<VideoPrepareResult, StudioError> {
        self.ensure_enabled()?;
        let result = self
            .video
            .prepare(self.stream_operator_locked(), migration_accepted)
            .await;
        self.sync_video_snapshot();
        result
    }

    pub async fn video_preview(self: &Arc<Self>) -> Result<PreviewFrame, StudioError> {
        self.ensure_enabled()?;
        let result = self.video.preview(self.stream_operator_locked()).await;
        self.sync_video_snapshot();
        result
    }

    pub async fn video_set_microphone_muted(
        self: &Arc<Self>,
        muted: bool,
    ) -> Result<StudioSnapshot, StudioError> {
        self.ensure_enabled()?;
        let result = self
            .video
            .set_microphone_muted(muted, self.stream_operator_locked())
            .await;
        self.sync_video_snapshot();
        result.map(|_| self.snapshot_sync())
    }

    fn stream_operator_locked(&self) -> bool {
        matches!(
            self.snapshot_sync().stream.phase,
            StreamPhase::Starting
                | StreamPhase::Live
                | StreamPhase::Stopping
                | StreamPhase::Unknown
        )
    }

    fn sync_video_snapshot(&self) {
        if self.studio_config().enabled {
            self.mutate_snapshot(|_| {});
        }
    }

    fn mutate_snapshot(&self, update: impl FnOnce(&mut StudioSnapshot)) {
        let config = self.studio_config();
        if !config.enabled {
            return;
        }
        let video = self.video.snapshot();
        let mut state = self.state.lock();
        state.snapshot.video = video;
        update(&mut state.snapshot);
        state.revision = state.revision.saturating_add(1);
        state.snapshot.revision = state.revision;
        state.snapshot.enabled = true;
        state.snapshot.config = config;
        let event = StudioEvent {
            revision: state.revision,
            snapshot: state.snapshot.clone(),
        };
        drop(state);
        let _ = self.events.send(event);
    }

    fn update_studio_config(
        &self,
        update: impl FnOnce(&mut StudioConfig),
    ) -> Result<(), StudioError> {
        let _config_guard = self.config_write_lock.lock();
        let mut next = (*self.config.load_full()).clone();
        update(&mut next.studio);
        next.version = config::CURRENT_VERSION;
        config::validate(&next)
            .map_err(|errors| StudioError::ConfigWriteFailed(format_field_errors(&errors)))?;
        config::save_to(&self.config_path, &next)
            .map_err(|error| StudioError::ConfigWriteFailed(error.to_string()))?;
        self.config.store(Arc::new(next));
        self.refresh_config_snapshot();
        Ok(())
    }

    fn update_slot_current_asset(
        &self,
        slot_id: &str,
        asset_id: Option<&str>,
    ) -> Result<(), StudioError> {
        self.update_studio_config(|studio| {
            if let Some(slot) = studio
                .image_slots
                .iter_mut()
                .find(|slot| slot.id == slot_id)
            {
                slot.current_asset_id = asset_id.map(str::to_owned);
            }
        })
    }

    fn set_slot_fit_in_memory(&self, slot_id: &str, fit: ImageFit) {
        let mut state = self.state.lock();
        if let Some(slot) = state
            .snapshot
            .image
            .slots
            .iter_mut()
            .find(|slot| slot.id == slot_id)
        {
            slot.fit = fit;
        }
    }

    fn refresh_config_snapshot(&self) {
        let config = self.studio_config();
        self.video.sync_config();
        let video = self.video.snapshot();
        let mut state = self.state.lock();
        state.snapshot.video = video;
        state.snapshot.config = config;
        state.snapshot.enabled = state.snapshot.config.enabled;
    }

    fn ensure_enabled(&self) -> Result<(), StudioError> {
        if self.studio_config().enabled {
            Ok(())
        } else {
            Err(StudioError::Disabled)
        }
    }

    fn ensure_image_configuration_unlocked(&self) -> Result<(), StudioError> {
        let video = self.studio_config().video;
        if video.enabled && self.stream_operator_locked() {
            return Err(StudioError::Video("IMAGE_COMPOSITION_LOCKED"));
        }
        Ok(())
    }

    fn rollback_disabled_studio(&self) {
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let config = self.config.clone();
        let connection_lock = self.connection_lock.clone();
        let transport = self.transport.clone();
        let process = self.process.clone();
        handle.spawn(async move {
            let _connection_guard = connection_lock.lock().await;
            if config.load().studio.enabled {
                return;
            }
            transport.disconnect().await;
            let _ = tokio::task::spawn_blocking(move || {
                if let Some(pid) = process.owned_pid() {
                    let _ = process.activate(pid);
                }
            })
            .await;
        });
    }

    fn studio_config(&self) -> StudioConfig {
        self.config.load().studio.clone()
    }

    fn slot_config(&self, slot_id: &str) -> Result<ImageSlotConfig, StudioError> {
        self.studio_config()
            .image_slots
            .into_iter()
            .find(|slot| slot.id == slot_id)
            .ok_or_else(|| StudioError::InvalidInput("slot not found".into()))
    }

    fn slot_lock(&self, slot_id: &str) -> Arc<AsyncMutex<()>> {
        self.slot_locks
            .lock()
            .entry(slot_id.into())
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone()
    }
}

fn fit_transform(
    asset: &super::types::ImageAsset,
    canvas: CanvasSize,
    fit: ImageFit,
) -> ObsTransform {
    let image_width = asset.width.max(1) as f32;
    let image_height = asset.height.max(1) as f32;
    let canvas_width = canvas.width.max(1) as f32;
    let canvas_height = canvas.height.max(1) as f32;
    let (scale_x, scale_y) = match fit {
        ImageFit::Contain => {
            let scale = (canvas_width / image_width).min(canvas_height / image_height);
            (scale, scale)
        }
        ImageFit::Cover => {
            let scale = (canvas_width / image_width).max(canvas_height / image_height);
            (scale, scale)
        }
        ImageFit::Stretch => (canvas_width / image_width, canvas_height / image_height),
    };
    ObsTransform {
        position_x: canvas_width / 2.0,
        position_y: canvas_height / 2.0,
        scale_x,
        scale_y,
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
        source_width: image_width,
        source_height: image_height,
    }
}

fn transform_to_snapshot(transform: &ObsTransform) -> crate::config::ObsTransformSnapshot {
    crate::config::ObsTransformSnapshot {
        position_x: transform.position_x,
        position_y: transform.position_y,
        scale_x: transform.scale_x,
        scale_y: transform.scale_y,
        rotation: transform.rotation,
        alignment: transform.alignment,
        bounds_type: transform.bounds_type.clone(),
        bounds_alignment: transform.bounds_alignment,
        bounds_width: transform.bounds_width,
        bounds_height: transform.bounds_height,
        crop_left: transform.crop_left,
        crop_right: transform.crop_right,
        crop_top: transform.crop_top,
        crop_bottom: transform.crop_bottom,
    }
}

fn transform_from_snapshot(transform: &crate::config::ObsTransformSnapshot) -> ObsTransform {
    ObsTransform {
        position_x: transform.position_x,
        position_y: transform.position_y,
        scale_x: transform.scale_x,
        scale_y: transform.scale_y,
        rotation: transform.rotation,
        alignment: transform.alignment,
        bounds_type: transform.bounds_type.clone(),
        bounds_alignment: transform.bounds_alignment,
        bounds_width: transform.bounds_width,
        bounds_height: transform.bounds_height,
        crop_left: transform.crop_left,
        crop_right: transform.crop_right,
        crop_top: transform.crop_top,
        crop_bottom: transform.crop_bottom,
        source_width: 0.0,
        source_height: 0.0,
    }
}

fn canonical_existing(path: &Path) -> Result<PathBuf, StudioError> {
    path.canonicalize().map_err(|_| StudioError::ImageCorrupt)
}

fn same_file(left: &Path, right: &Path) -> bool {
    let left = left.canonicalize().unwrap_or_else(|_| left.to_path_buf());
    let right = right.canonicalize().unwrap_or_else(|_| right.to_path_buf());
    #[cfg(target_os = "windows")]
    {
        left.to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy())
    }
    #[cfg(not(target_os = "windows"))]
    {
        left == right
    }
}

fn format_field_errors(errors: &[FieldError]) -> String {
    errors
        .iter()
        .map(|error| format!("{}: {}", error.path, error.message))
        .collect::<Vec<_>>()
        .join("; ")
}

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    #[cfg(unix)]
    use std::process::{Command, Stdio};

    use arc_swap::ArcSwap;
    use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

    use super::*;
    use crate::studio::obs_image_transport::MockObsTransport;
    use crate::studio::window_control::fake::FakeWindowControl;

    fn test_config(images: &ImageStore) -> Arc<ArcSwap<Config>> {
        let mut config = Config::default();
        config.studio.enabled = true;
        config.studio.image_slots = vec![ImageSlotConfig {
            id: "slot-1".into(),
            label: "メイン".into(),
            source_name: "NicoFlow Image - Main".into(),
            source_uuid: None,
            scene_name: "NicoFlow".into(),
            mode: ImageSlotMode::Managed,
            fit: ImageFit::Contain,
            manage_transform: true,
            current_asset_id: None,
            transform_snapshot: None,
        }];
        let path = images.root().join("config.json");
        Arc::new(ArcSwap::from_pointee(config_with_path(config, path)))
    }

    #[tokio::test]
    async fn image_configuration_is_editable_while_video_is_idle() {
        let (controller, _mock, images) = harness().await;
        let mut config = (*controller.config.load_full()).clone();
        config.studio.video.enabled = true;
        controller.config.store(Arc::new(config));
        controller.refresh_config();

        let snapshot = controller
            .create_managed_slot("追加".into(), ImageFit::Contain)
            .await
            .expect("create slot while stream is idle");

        assert_eq!(snapshot.config.image_slots.len(), 2);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn image_configuration_change_is_rejected_while_stream_is_live() {
        let (controller, _mock, images) = harness().await;
        let mut config = (*controller.config.load_full()).clone();
        config.studio.video.enabled = true;
        controller.config.store(Arc::new(config));
        controller.refresh_config();
        controller.publish_stream(StreamPhase::Live, None);

        let error = controller
            .create_managed_slot("追加".into(), ImageFit::Contain)
            .await
            .expect_err("live stream must reject image slot creation");

        assert_eq!(error.code(), "IMAGE_COMPOSITION_LOCKED");
        assert_eq!(controller.studio_config().image_slots.len(), 1);
        let _ = std::fs::remove_dir_all(images.root());
    }

    fn config_with_path(config: Config, _path: PathBuf) -> Config {
        config
    }

    async fn harness() -> (Arc<StudioController>, Arc<MockObsTransport>, ImageStore) {
        harness_with_config_path(None).await
    }

    async fn harness_with_config_path(
        config_path: Option<PathBuf>,
    ) -> (Arc<StudioController>, Arc<MockObsTransport>, ImageStore) {
        let images = ImageStore::new(
            std::env::temp_dir().join(format!("nicoflow-controller-test-{}", uuid::Uuid::new_v4())),
        );
        let mock = Arc::new(MockObsTransport::new());
        let transport: Arc<dyn ObsImageTransport> = mock.clone();
        let process = Arc::new(ObsProcessManager::new(Arc::new(
            FakeWindowControl::default(),
        )));
        let config = test_config(&images);
        let controller = StudioController::with_dependencies(
            config,
            config_path.unwrap_or_else(|| images.root().join("config.json")),
            process,
            transport,
            images.clone(),
        );
        (controller, mock, images)
    }

    async fn rollback_harness() -> (
        Arc<StudioController>,
        Arc<MockObsTransport>,
        Arc<FakeWindowControl>,
        ImageStore,
    ) {
        let images = ImageStore::new(
            std::env::temp_dir().join(format!("nicoflow-controller-test-{}", uuid::Uuid::new_v4())),
        );
        let mock = Arc::new(MockObsTransport::new());
        let transport: Arc<dyn ObsImageTransport> = mock.clone();
        let window = Arc::new(FakeWindowControl::default());
        let process = Arc::new(ObsProcessManager::new(window.clone()));
        let config = test_config(&images);
        let controller = StudioController::with_dependencies(
            config,
            images.root().join("config.json"),
            process,
            transport,
            images.clone(),
        );
        (controller, mock, window, images)
    }

    fn set_studio_enabled(controller: &StudioController, enabled: bool) {
        let mut config = (*controller.config.load_full()).clone();
        config.studio.enabled = enabled;
        controller.config.store(Arc::new(config));
        controller.refresh_config();
    }

    fn png(color: Rgba<u8>) -> Vec<u8> {
        let mut output = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(40, 20, color))
            .write_to(&mut output, ImageFormat::Png)
            .expect("png");
        output.into_inner()
    }

    fn assert_close(left: f32, right: f32) {
        assert!((left - right).abs() < 0.0001, "{left} != {right}");
    }

    async fn wait_for_obs_phase(controller: &Arc<StudioController>, phase: ObsConnectionPhase) {
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if controller.snapshot_sync().obs.phase == phase {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("OBS phase timeout");
    }

    async fn wait_for_stream_phase(controller: &Arc<StudioController>, phase: StreamPhase) {
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if controller.snapshot_sync().stream.phase == phase {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("stream phase timeout");
    }

    async fn wait_for_subscriber(mock: &MockObsTransport) {
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if mock.subscriber_count() > 0 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("subscriber timeout");
    }

    async fn wait_for_connect_attempts(mock: &MockObsTransport, attempts: usize) {
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if mock.connect_attempts().await >= attempts {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("connect attempt timeout");
    }

    async fn wait_for_disconnect(mock: &MockObsTransport) {
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if mock.disconnect_calls().await > 0 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("disconnect timeout");
    }

    #[tokio::test]
    async fn disabled_controller_is_noop_and_reports_disabled() {
        let controller = StudioController::new(StudioConfig::default());
        let snapshot = controller.snapshot().await;
        assert!(!snapshot.enabled);
        assert!(matches!(
            controller.prepare().await,
            Err(StudioError::Disabled)
        ));
    }

    #[test]
    fn revision_increases_monotonically() {
        let controller = StudioController::new(StudioConfig {
            enabled: true,
            ..StudioConfig::default()
        });
        assert!(controller.snapshot_sync().enabled);
        let first = controller.snapshot_sync().revision;
        controller.refresh_config();
        let second = controller.snapshot_sync().revision;
        controller.publish_apply(ImageApplySnapshot::Idle);
        let third = controller.snapshot_sync().revision;
        assert!(second > first);
        assert!(third > second);
    }

    #[tokio::test]
    async fn repeated_disconnect_events_schedule_one_reconnect() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;

        mock.emit_event(ObsEventKind::Disconnected);
        mock.emit_event(ObsEventKind::ExitStarted);

        wait_for_connect_attempts(&mock, 2).await;
        wait_for_obs_phase(&controller, ObsConnectionPhase::Ready).await;
        assert_eq!(mock.connect_attempts().await, 2);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn sustained_disconnect_failures_report_attention_and_recover() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;

        mock.set_disconnected_failures(true).await;
        mock.emit_event(ObsEventKind::Disconnected);

        wait_for_connect_attempts(&mock, RECONNECT_ATTENTION_AFTER_ATTEMPTS + 1).await;
        wait_for_obs_phase(&controller, ObsConnectionPhase::NeedsAttention).await;
        assert_eq!(
            controller.snapshot_sync().obs.message.as_deref(),
            Some(RECONNECT_ATTENTION_MESSAGE)
        );

        mock.set_disconnected_failures(false).await;
        wait_for_obs_phase(&controller, ObsConnectionPhase::Ready).await;
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn reconnect_success_hides_the_owned_obs_after_initial_connect_failure() {
        let (controller, mock, window, images) = rollback_harness().await;
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read value"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn owned test child");
        let _stdin = child.stdin.take().expect("test child stdin");
        let pid = controller.process.adopt_child_for_test(child);

        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;

        mock.emit_event(ObsEventKind::Disconnected);
        wait_for_connect_attempts(&mock, 2).await;
        wait_for_obs_phase(&controller, ObsConnectionPhase::Ready).await;
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if window.minimized.lock().expect("minimized").contains(&pid) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("hidden after reconnect");

        controller
            .shutdown_owned_obs()
            .expect("cleanup owned child");
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn stale_events_from_previous_connection_epoch_are_ignored() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        let stale_epoch = controller.connection_epoch.load(Ordering::Acquire);

        mock.emit_event(ObsEventKind::Disconnected);
        mock.emit_event_for_epoch(
            stale_epoch,
            ObsEventKind::CurrentScene {
                scene: "Scene during reconnect backoff".into(),
            },
        );
        wait_for_connect_attempts(&mock, 2).await;
        wait_for_obs_phase(&controller, ObsConnectionPhase::Ready).await;
        assert!(controller.connection_epoch.load(Ordering::Acquire) > stale_epoch);

        mock.emit_event_for_epoch(
            stale_epoch,
            ObsEventKind::CurrentScene {
                scene: "Old connection scene".into(),
            },
        );
        tokio::time::sleep(Duration::from_millis(50)).await;

        assert_eq!(
            controller.snapshot_sync().obs.scene.as_deref(),
            Some("NicoFlow")
        );
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn initial_authentication_failure_keeps_attention_and_retries_to_ready() {
        let (controller, mock, images) = harness().await;
        mock.set_failures(true, false, false, false).await;

        let error = controller
            .connect_after_process_ready()
            .await
            .expect_err("initial authentication failure");

        assert!(matches!(error, StudioError::ObsAuthFailed));
        assert_eq!(
            controller.snapshot_sync().obs.phase,
            ObsConnectionPhase::NeedsAttention
        );
        wait_for_connect_attempts(&mock, 2).await;
        assert_eq!(
            controller.snapshot_sync().obs.phase,
            ObsConnectionPhase::NeedsAttention
        );

        mock.set_failures(false, false, false, false).await;
        wait_for_obs_phase(&controller, ObsConnectionPhase::Ready).await;
        wait_for_subscriber(&mock).await;
        assert!(mock.connect_attempts().await >= 3);
        assert_eq!(mock.start_calls().await, 0);
        assert_eq!(mock.stop_calls().await, 0);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn initial_subscription_failure_retries_connection_and_subscribes() {
        let (controller, mock, images) = harness().await;
        mock.fail_next_subscribe().await;

        let error = controller
            .connect_after_process_ready()
            .await
            .expect_err("initial subscription failure");

        assert!(matches!(error, StudioError::ObsDisconnected));
        assert_eq!(
            controller.snapshot_sync().obs.phase,
            ObsConnectionPhase::Reconnecting
        );
        wait_for_connect_attempts(&mock, 1).await;
        wait_for_obs_phase(&controller, ObsConnectionPhase::Ready).await;
        wait_for_subscriber(&mock).await;

        assert!(mock.subscribe_attempts().await >= 2);
        assert_eq!(mock.start_calls().await, 0);
        assert_eq!(mock.stop_calls().await, 0);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn reconnect_retries_after_authentication_failure_preserving_attention() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        mock.set_failures(true, false, false, false).await;

        mock.emit_event(ObsEventKind::Disconnected);
        wait_for_connect_attempts(&mock, 2).await;
        assert_eq!(
            controller.snapshot_sync().obs.phase,
            ObsConnectionPhase::NeedsAttention
        );

        mock.set_failures(false, false, false, false).await;
        wait_for_obs_phase(&controller, ObsConnectionPhase::Ready).await;
        assert!(mock.connect_attempts().await >= 3);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn suspected_obs_modal_sets_attention_without_stopping_live_stream() {
        let (controller, mock, window, images) = rollback_harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        mock.set_stream_active(true).await;
        wait_for_stream_phase(&controller, StreamPhase::Live).await;

        window.set_attention(WindowAttentionState::Unknown);
        let unknown = controller.snapshot().await;
        assert_eq!(unknown.obs.phase, ObsConnectionPhase::Ready);
        assert_eq!(unknown.stream.phase, StreamPhase::Live);

        window.set_attention(WindowAttentionState::SuspectedModal);
        let attention = controller.snapshot().await;

        assert_eq!(attention.obs.phase, ObsConnectionPhase::NeedsAttention);
        assert_eq!(attention.stream.phase, StreamPhase::Live);
        assert_eq!(
            attention.obs.message.as_deref(),
            Some(WINDOW_ATTENTION_MESSAGE)
        );
        assert_eq!(mock.start_calls().await, 0);
        assert_eq!(mock.stop_calls().await, 0);

        window.set_attention(WindowAttentionState::Clear);
        let recovered = controller.snapshot().await;

        assert_eq!(recovered.obs.phase, ObsConnectionPhase::Ready);
        assert_eq!(recovered.stream.phase, StreamPhase::Live);
        assert!(mock.stream_status().await.expect("stream status").active);
        assert_eq!(mock.start_calls().await, 0);
        assert_eq!(mock.stop_calls().await, 0);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn suspected_obs_modal_is_reported_during_launch() {
        let (controller, _mock, window, images) = rollback_harness().await;
        controller.publish_obs(
            ObsConnectionPhase::Launching,
            Some("OBS を起動しています。".into()),
        );
        window.set_attention(WindowAttentionState::SuspectedModal);

        let attention = controller.snapshot().await;
        assert_eq!(attention.obs.phase, ObsConnectionPhase::NeedsAttention);
        assert_eq!(
            attention.obs.message.as_deref(),
            Some(WINDOW_ATTENTION_MESSAGE)
        );

        window.set_attention(WindowAttentionState::Clear);
        let resumed = controller.snapshot().await;
        assert_eq!(resumed.obs.phase, ObsConnectionPhase::Launching);
        assert_eq!(
            resumed.obs.message.as_deref(),
            Some("OBS を起動しています。")
        );
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn overlapping_snapshots_probe_window_attention_once() {
        let (controller, _mock, window, images) = rollback_harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        window.set_attention_delay(Duration::from_millis(100));

        let first = {
            let controller = controller.clone();
            tokio::spawn(async move { controller.snapshot().await })
        };
        tokio::time::sleep(Duration::from_millis(20)).await;
        let second = {
            let controller = controller.clone();
            tokio::spawn(async move { controller.snapshot().await })
        };

        first.await.expect("first snapshot");
        second.await.expect("second snapshot");
        assert_eq!(window.attention_probe_count(), 1);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn cancelled_attention_probe_allows_the_next_probe() {
        let (controller, _mock, window, images) = rollback_harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        window.set_attention_delay(Duration::from_millis(150));

        let cancelled = {
            let controller = controller.clone();
            tokio::spawn(async move { controller.snapshot().await })
        };
        tokio::time::sleep(Duration::from_millis(20)).await;
        cancelled.abort();
        let _ = cancelled.await;

        let recovered = controller.snapshot().await;
        assert_eq!(recovered.obs.phase, ObsConnectionPhase::Ready);
        assert_eq!(window.attention_probe_count(), 2);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[test]
    fn connection_failure_phase_distinguishes_incompatible_and_attention() {
        assert_eq!(
            StudioController::obs_failure_phase(&StudioError::ObsVersionUnsupported),
            ObsConnectionPhase::Incompatible
        );
        assert!(!StudioController::should_retry_connection(
            &StudioError::ObsVersionUnsupported
        ));
        assert_eq!(
            StudioController::obs_failure_phase(&StudioError::ObsAuthFailed),
            ObsConnectionPhase::NeedsAttention
        );
        assert!(StudioController::should_retry_connection(
            &StudioError::ObsAuthFailed
        ));
    }

    #[test]
    fn sustained_connection_failures_require_attention_without_stopping_retries() {
        let disconnected = StudioError::ObsDisconnected;
        assert!(!StudioController::reconnect_requires_attention(
            &disconnected,
            RECONNECT_ATTENTION_AFTER_ATTEMPTS - 1,
        ));
        assert!(StudioController::reconnect_requires_attention(
            &disconnected,
            RECONNECT_ATTENTION_AFTER_ATTEMPTS,
        ));
        assert!(!StudioController::reconnect_requires_attention(
            &StudioError::InvalidInput("invalid".into()),
            RECONNECT_ATTENTION_AFTER_ATTEMPTS,
        ));
        assert!(StudioController::should_retry_connection(&disconnected));
    }

    #[tokio::test]
    async fn disconnect_marks_live_stream_unknown_while_reconnecting() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        mock.set_stream_active(true).await;
        wait_for_stream_phase(&controller, StreamPhase::Live).await;
        mock.set_failures(true, false, false, false).await;

        mock.emit_event(ObsEventKind::Disconnected);

        wait_for_stream_phase(&controller, StreamPhase::Unknown).await;
        assert_eq!(
            controller.snapshot_sync().obs.phase,
            ObsConnectionPhase::Reconnecting
        );
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn unknown_stream_can_attempt_stop_after_disconnect() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        mock.set_stream_active(true).await;
        wait_for_stream_phase(&controller, StreamPhase::Live).await;
        mock.set_failures(true, false, false, false).await;

        mock.emit_event(ObsEventKind::Disconnected);
        wait_for_stream_phase(&controller, StreamPhase::Unknown).await;

        let snapshot = controller.stop_stream().await.expect("stop unknown stream");
        assert_eq!(snapshot.stream.phase, StreamPhase::Idle);
        assert_eq!(mock.stop_calls().await, 1);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn concurrent_stream_operations_return_busy() {
        let (controller, mock, images) = harness().await;
        mock.set_start_delay(Duration::from_millis(150)).await;
        let first_controller = controller.clone();
        let first = tokio::spawn(async move { first_controller.start_stream().await });
        wait_for_stream_phase(&controller, StreamPhase::Starting).await;

        assert!(matches!(
            controller.start_stream().await,
            Err(StudioError::Busy)
        ));
        let snapshot = first
            .await
            .expect("start join")
            .expect("first start succeeds");
        assert_eq!(snapshot.stream.phase, StreamPhase::Live);
        assert_eq!(mock.start_calls().await, 1);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn disabling_studio_disconnects_and_shows_only_owned_obs() {
        let (controller, mock, window, images) = rollback_harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read value"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn test child");
        let _stdin = child.stdin.take().expect("test child stdin");
        let pid = controller.process.adopt_child_for_test(child);

        set_studio_enabled(&controller, false);
        wait_for_disconnect(&mock).await;
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if !window.activated.lock().expect("activated").is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("activation timeout");

        assert_eq!(mock.disconnect_calls().await, 1);
        assert_eq!(*window.activated.lock().expect("activated"), vec![pid]);
        assert!(window.minimized.lock().expect("minimized").is_empty());
        assert_eq!(mock.stop_calls().await, 0);
        assert!(!controller.snapshot_sync().enabled);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn events_after_disable_are_ignored_and_reenable_can_reconnect() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        let stale_epoch = controller.connection_epoch.load(Ordering::Acquire);

        set_studio_enabled(&controller, false);
        wait_for_disconnect(&mock).await;
        let revision = controller.snapshot_sync().revision;
        let attempts = mock.connect_attempts().await;
        mock.emit_event(ObsEventKind::Disconnected);
        mock.emit_event(ObsEventKind::StreamState {
            active: true,
            reconnecting: false,
            state: "started".into(),
        });
        tokio::time::sleep(Duration::from_millis(100)).await;

        assert_eq!(controller.snapshot_sync().revision, revision);
        assert_eq!(mock.connect_attempts().await, attempts);
        set_studio_enabled(&controller, true);
        let reenabled_revision = controller.snapshot_sync().revision;
        mock.emit_event_for_epoch(
            stale_epoch,
            ObsEventKind::StreamState {
                active: true,
                reconnecting: false,
                state: "started".into(),
            },
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(controller.snapshot_sync().revision, reenabled_revision);
        assert_eq!(controller.snapshot_sync().stream.phase, StreamPhase::Idle);
        controller
            .connect_and_sync()
            .await
            .expect("reactivated connect");
        assert!(controller.snapshot_sync().enabled);
        assert_eq!(mock.connect_attempts().await, attempts + 1);
        assert_eq!(
            controller.snapshot_sync().obs.phase,
            ObsConnectionPhase::Ready
        );
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn disabling_without_owned_obs_does_not_activate_another_process() {
        let (controller, mock, window, images) = rollback_harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");

        set_studio_enabled(&controller, false);
        wait_for_disconnect(&mock).await;
        tokio::time::sleep(Duration::from_millis(50)).await;

        assert!(window.activated.lock().expect("activated").is_empty());
        assert_eq!(mock.stop_calls().await, 0);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn dropping_controller_does_not_stop_active_obs_stream() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        mock.set_stream_active(true).await;
        wait_for_stream_phase(&controller, StreamPhase::Live).await;

        drop(controller);
        tokio::task::yield_now().await;

        assert_eq!(mock.stop_calls().await, 0);
        assert!(mock.stream_status().await.expect("stream status").active);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn explicit_shutdown_terminates_owned_obs_without_calling_stop_stream() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        mock.set_stream_active(true).await;
        wait_for_stream_phase(&controller, StreamPhase::Live).await;
        let child = Command::new("/bin/sh")
            .args(["-c", "read value"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn test child");
        controller.process.adopt_child_for_test(child);

        controller.shutdown_owned_obs().expect("shutdown owned OBS");

        assert!(controller.process.owned_pid().is_none());
        assert_eq!(mock.stop_calls().await, 0);
        assert!(mock.stream_status().await.expect("stream status").active);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[test]
    fn fit_uses_center_and_never_sets_bounds_dimensions() {
        let asset = super::super::types::ImageAsset {
            id: "a".into(),
            slot_id: "s".into(),
            sha256: "h".into(),
            path: "/tmp/a.png".into(),
            media_type: "image/png".into(),
            width: 100,
            height: 200,
            byte_size: 1,
            original_name: "a.png".into(),
            imported_at: "now".into(),
            thumbnail_path: None,
        };
        let canvas = CanvasSize {
            width: 400,
            height: 400,
        };
        let contain = fit_transform(&asset, canvas.clone(), ImageFit::Contain);
        assert_close(contain.scale_x, 2.0);
        assert_close(contain.scale_y, 2.0);
        assert_close(contain.position_x, 200.0);
        assert_close(contain.position_y, 200.0);
        assert!(contain.bounds_width.is_none());
        assert!(contain.bounds_height.is_none());

        let cover = fit_transform(&asset, canvas.clone(), ImageFit::Cover);
        assert_close(cover.scale_x, 4.0);
        assert_close(cover.scale_y, 4.0);

        let stretch = fit_transform(&asset, canvas, ImageFit::Stretch);
        assert_close(stretch.scale_x, 4.0);
        assert_close(stretch.scale_y, 2.0);
    }

    #[tokio::test]
    async fn apply_updates_only_image_and_keeps_old_image_on_failure() {
        let (controller, mock, images) = harness().await;
        let first = images
            .import_bytes("slot-1", "first.png", &png(Rgba([1, 2, 3, 255])), 5)
            .expect("first");
        let second = images
            .import_bytes("slot-1", "second.png", &png(Rgba([9, 8, 7, 255])), 5)
            .expect("second");
        mock.add_image_source(
            "NicoFlow",
            "NicoFlow Image - Main",
            Path::new(&first.asset.path),
        )
        .await;
        controller
            .apply_image("slot-1", &first.asset.id)
            .await
            .expect("apply first");
        let current_first = mock
            .image_file("NicoFlow Image - Main")
            .await
            .expect("first file");
        mock.set_failures(false, true, false, false).await;
        let result = controller.apply_image("slot-1", &second.asset.id).await;
        assert!(result.is_err());
        let current_after = mock
            .image_file("NicoFlow Image - Main")
            .await
            .expect("after file");
        assert!(same_file(&current_first, &current_after));
        let snapshot = controller.snapshot_sync();
        assert_eq!(
            snapshot.image.slots[0].current_asset_id.as_deref(),
            Some(first.asset.id.as_str())
        );
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn twenty_live_swaps_never_restart_or_stop_the_stream() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        mock.set_stream_active(true).await;
        wait_for_stream_phase(&controller, StreamPhase::Live).await;

        for index in 0u8..20 {
            let imported = controller
                .import_image(
                    "slot-1".into(),
                    format!("swap-{index}.png"),
                    png(Rgba([index, 255 - index, 42, 255])),
                )
                .await
                .expect("import swap image");
            let applied = controller
                .apply_image("slot-1", &imported.asset.id)
                .await
                .expect("apply swap image");
            assert!(
                !applied.already_applied,
                "swap {index} must change the source"
            );
            assert!(
                mock.stream_status().await.expect("stream status").active,
                "swap {index} stopped the stream"
            );
            assert_eq!(
                controller.snapshot_sync().stream.phase,
                StreamPhase::Live,
                "swap {index} changed the Studio stream state"
            );
        }

        assert_eq!(mock.start_calls().await, 0);
        assert_eq!(mock.stop_calls().await, 0);
        assert_eq!(
            controller.snapshot_sync().image.slots[0]
                .history
                .first()
                .map(|entry| entry.original_name.as_str()),
            Some("swap-19.png")
        );
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn intent_save_failure_after_file_change_restores_previous_image() {
        let (controller, mock, images) = harness().await;
        let first = images
            .import_bytes("slot-1", "first.png", &png(Rgba([1, 2, 3, 255])), 5)
            .expect("first");
        let second = images
            .import_bytes("slot-1", "second.png", &png(Rgba([9, 8, 7, 255])), 5)
            .expect("second");
        mock.add_image_source(
            "NicoFlow",
            "NicoFlow Image - Main",
            Path::new(&first.asset.path),
        )
        .await;
        controller
            .apply_image("slot-1", &first.asset.id)
            .await
            .expect("apply first");
        images.fail_apply_intent_write_after(1);

        let result = controller.apply_image("slot-1", &second.asset.id).await;
        assert!(matches!(result, Err(StudioError::ImageStoreWriteFailed)));
        let observed = mock
            .image_file("NicoFlow Image - Main")
            .await
            .expect("observed file");
        assert!(same_file(&observed, Path::new(&first.asset.path)));
        assert_eq!(
            controller.snapshot_sync().image.slots[0]
                .current_asset_id
                .as_deref(),
            Some(first.asset.id.as_str())
        );
        assert!(images.load_apply_intent().expect("intent").is_none());
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn final_intent_save_failure_keeps_the_committed_image() {
        let (controller, mock, images) = harness().await;
        let first = images
            .import_bytes("slot-1", "first.png", &png(Rgba([1, 2, 3, 255])), 5)
            .expect("first");
        let second = images
            .import_bytes("slot-1", "second.png", &png(Rgba([9, 8, 7, 255])), 5)
            .expect("second");
        mock.add_image_source(
            "NicoFlow",
            "NicoFlow Image - Main",
            Path::new(&first.asset.path),
        )
        .await;
        controller
            .apply_image("slot-1", &first.asset.id)
            .await
            .expect("apply first");
        images.fail_apply_intent_write_after(2);

        controller
            .apply_image("slot-1", &second.asset.id)
            .await
            .expect("apply second");
        let observed = mock
            .image_file("NicoFlow Image - Main")
            .await
            .expect("observed file");
        assert!(same_file(&observed, Path::new(&second.asset.path)));
        assert_eq!(
            controller.snapshot_sync().image.slots[0]
                .current_asset_id
                .as_deref(),
            Some(second.asset.id.as_str())
        );
        assert!(images.load_apply_intent().expect("intent").is_none());
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn managed_apply_creates_only_the_configured_image_source() {
        let (controller, mock, images) = harness().await;
        let imported = images
            .import_bytes("slot-1", "new.png", &png(Rgba([3, 4, 5, 255])), 5)
            .expect("image");
        let result = controller
            .apply_image("slot-1", &imported.asset.id)
            .await
            .expect("apply");
        assert!(!result.already_applied);
        assert_eq!(
            mock.input_kind("NicoFlow Image - Main")
                .await
                .expect("kind"),
            Some("image_source".into())
        );
        let observed = mock
            .image_file("NicoFlow Image - Main")
            .await
            .expect("file");
        assert!(observed.is_absolute());
        assert_eq!(
            observed,
            Path::new(&imported.asset.path)
                .canonicalize()
                .expect("canonical managed asset")
        );
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn managed_slot_without_an_input_is_ready_for_its_first_apply() {
        let (controller, _mock, images) = harness().await;
        controller.connect_and_sync().await.expect("connect");
        controller.mutate_snapshot(|snapshot| {
            snapshot.obs.phase = ObsConnectionPhase::Ready;
        });
        assert_eq!(
            controller.snapshot_sync().obs.phase,
            ObsConnectionPhase::Ready
        );
        controller.refresh_slots().await;

        let snapshot = controller.snapshot_sync();
        let slot = &snapshot.image.slots[0];
        assert!(
            slot.available,
            "{slot:?} phase={:?} mode={:?}",
            snapshot.obs.phase,
            controller.studio_config().image_slots[0].mode
        );
        assert!(slot.message.is_none());
        assert!(slot.current_asset_id.is_none());
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn apply_requires_readable_current_file_before_replacing_it() {
        let (controller, mock, images) = harness().await;
        let first = images
            .import_bytes("slot-1", "first.png", &png(Rgba([1, 2, 3, 255])), 5)
            .expect("first image");
        controller
            .apply_image("slot-1", &first.asset.id)
            .await
            .expect("first apply");
        let second = images
            .import_bytes("slot-1", "second.png", &png(Rgba([4, 5, 6, 255])), 5)
            .expect("second image");

        mock.set_read_failures(true, false).await;
        assert!(matches!(
            controller.apply_image("slot-1", &second.asset.id).await,
            Err(StudioError::Protocol(_))
        ));
        mock.set_read_failures(false, false).await;

        assert!(same_file(
            &mock
                .image_file("NicoFlow Image - Main")
                .await
                .expect("unchanged file"),
            Path::new(&first.asset.path)
        ));
        assert_eq!(mock.set_file_calls().await, 1);
        assert!(images.load_apply_intent().expect("intent").is_none());
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn preflight_failures_remove_a_created_managed_source() {
        let (controller, mock, images) = harness().await;
        let imported = images
            .import_bytes("slot-1", "new.png", &png(Rgba([7, 8, 9, 255])), 5)
            .expect("image");
        mock.set_read_failures(true, false).await;

        assert!(controller
            .apply_image("slot-1", &imported.asset.id)
            .await
            .is_err());
        assert_eq!(
            mock.input_kind("NicoFlow Image - Main")
                .await
                .expect("kind"),
            None
        );
        assert_eq!(mock.set_file_calls().await, 0);
        assert!(images.load_apply_intent().expect("intent").is_none());
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn initial_intent_failure_removes_a_created_managed_source() {
        let (controller, mock, images) = harness().await;
        let imported = images
            .import_bytes("slot-1", "new.png", &png(Rgba([10, 11, 12, 255])), 5)
            .expect("image");
        images.fail_apply_intent_write_after(0);

        assert!(matches!(
            controller.apply_image("slot-1", &imported.asset.id).await,
            Err(StudioError::ImageStoreWriteFailed)
        ));
        assert_eq!(
            mock.input_kind("NicoFlow Image - Main")
                .await
                .expect("kind"),
            None
        );
        assert_eq!(mock.set_file_calls().await, 0);
        assert!(images.load_apply_intent().expect("intent").is_none());
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn apply_without_transform_management_preserves_existing_transform() {
        let (controller, mock, images) = harness().await;
        let initial = images
            .import_bytes("slot-1", "initial.png", &png(Rgba([1, 2, 3, 255])), 5)
            .expect("initial image");
        mock.add_image_source("NicoFlow", "Existing image", Path::new(&initial.asset.path))
            .await;
        controller
            .bind_image_source(
                "bound-slot",
                "Existing image",
                Some("NicoFlow".into()),
                false,
            )
            .await
            .expect("bind");
        let item = mock
            .scene_item("NicoFlow", "Existing image")
            .await
            .expect("scene item")
            .expect("item");
        let mut original = mock
            .transform("NicoFlow", item.item_id)
            .await
            .expect("transform");
        original.position_x = 123.0;
        original.position_y = 456.0;
        original.scale_x = 1.75;
        original.scale_y = 1.75;
        mock.set_transform("NicoFlow", item.item_id, &original)
            .await
            .expect("set transform");
        let imported = images
            .import_bytes("bound-slot", "new.png", &png(Rgba([4, 5, 6, 255])), 5)
            .expect("image");

        controller
            .apply_image("bound-slot", &imported.asset.id)
            .await
            .expect("apply");
        assert_eq!(
            mock.transform("NicoFlow", item.item_id)
                .await
                .expect("transform"),
            original
        );
        assert!(matches!(
            controller
                .set_image_fit("bound-slot", ImageFit::Cover)
                .await,
            Err(StudioError::InvalidInput(_))
        ));
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn existing_image_source_registration_and_kind_guard() {
        let (controller, mock, images) = harness().await;
        let imported = images
            .import_bytes("slot-1", "existing.png", &png(Rgba([3, 4, 5, 255])), 5)
            .expect("image");
        mock.add_image_source(
            "NicoFlow",
            "Existing image",
            Path::new(&imported.asset.path),
        )
        .await;
        controller
            .bind_image_source(
                "bound-slot",
                "Existing image",
                Some("NicoFlow".into()),
                true,
            )
            .await
            .expect("bind");
        assert!(controller
            .snapshot_sync()
            .config
            .image_slots
            .iter()
            .any(|slot| slot.id == "bound-slot" && slot.scene_name == "NicoFlow"));
        assert!(matches!(
            controller
                .bind_image_source("duplicate-slot", "Existing image", None, false)
                .await,
            Err(StudioError::InvalidInput(_))
        ));
        assert!(!controller
            .snapshot_sync()
            .config
            .image_slots
            .iter()
            .any(|slot| slot.id == "duplicate-slot"));

        mock.add_image_source("NicoFlow", "Browser image", Path::new(&imported.asset.path))
            .await;
        mock.set_input_kind("Browser image", "browser_source").await;
        assert!(matches!(
            controller
                .bind_image_source("other-slot", "Browser image", None, false)
                .await,
            Err(StudioError::SourceKindMismatch(_))
        ));
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn concurrent_apply_to_same_slot_returns_busy() {
        let (controller, mock, images) = harness().await;
        let imported = images
            .import_bytes("slot-1", "busy.png", &png(Rgba([3, 4, 5, 255])), 5)
            .expect("image");
        mock.set_set_file_delay(Duration::from_millis(120)).await;
        let first_controller = controller.clone();
        let first_slot = "slot-1".to_string();
        let first_asset = imported.asset.id.clone();
        let first = tokio::spawn(async move {
            first_controller
                .apply_image(&first_slot, &first_asset)
                .await
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        let second = controller.apply_image("slot-1", &imported.asset.id).await;
        assert!(matches!(second, Err(StudioError::Busy)));
        first.await.expect("join").expect("first apply");
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn stream_stop_is_not_blocked_by_a_slow_image_apply() {
        let (controller, mock, images) = harness().await;
        let imported = images
            .import_bytes("slot-1", "slow.png", &png(Rgba([3, 4, 5, 255])), 5)
            .expect("image");
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        mock.set_stream_active(true).await;
        wait_for_stream_phase(&controller, StreamPhase::Live).await;
        mock.set_set_file_delay(Duration::from_millis(500)).await;

        let apply_controller = controller.clone();
        let asset_id = imported.asset.id;
        let apply =
            tokio::spawn(async move { apply_controller.apply_image("slot-1", &asset_id).await });
        tokio::time::sleep(Duration::from_millis(20)).await;

        tokio::time::timeout(Duration::from_millis(200), controller.stop_stream())
            .await
            .expect("stream stop waited for image apply")
            .expect("stream stop");
        apply.await.expect("apply join").expect("apply completes");

        assert!(!mock.stream_status().await.expect("stream status").active);
        assert_eq!(mock.stop_calls().await, 1);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn stream_stop_waits_for_delayed_obs_inactive_status() {
        let (controller, mock, images) = harness().await;
        controller
            .connect_and_sync()
            .await
            .expect("initial connect");
        controller.start_event_loop().await.expect("event loop");
        wait_for_subscriber(&mock).await;
        mock.set_stream_active(true).await;
        wait_for_stream_phase(&controller, StreamPhase::Live).await;
        mock.set_stop_delay(Duration::from_millis(250)).await;

        let snapshot = controller.stop_stream().await.expect("delayed stop");

        assert_eq!(snapshot.stream.phase, StreamPhase::Idle);
        assert!(!mock.stream_status().await.expect("stream status").active);
        assert_eq!(mock.stop_calls().await, 1);
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn image_operation_on_another_slot_is_serialized() {
        let (controller, mock, images) = harness().await;
        let imported = images
            .import_bytes("slot-1", "busy.png", &png(Rgba([3, 4, 5, 255])), 5)
            .expect("image");
        let mut config = (*controller.config.load_full()).clone();
        config.studio.image_slots.push(ImageSlotConfig {
            id: "slot-2".into(),
            label: "Second".into(),
            source_name: "NicoFlow Image - Second".into(),
            scene_name: "NicoFlow".into(),
            ..ImageSlotConfig::default()
        });
        controller.config.store(Arc::new(config));
        mock.set_set_file_delay(Duration::from_millis(120)).await;
        let first_controller = controller.clone();
        let first_asset = imported.asset.id.clone();
        let first =
            tokio::spawn(async move { first_controller.apply_image("slot-1", &first_asset).await });
        tokio::time::sleep(Duration::from_millis(20)).await;

        let second = controller
            .import_image(
                "slot-2".into(),
                "second.png".into(),
                png(Rgba([9, 8, 7, 255])),
            )
            .await;
        assert!(matches!(second, Err(StudioError::Busy)));
        first.await.expect("join").expect("first apply");
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn config_save_failure_restores_previous_obs_file() {
        let (controller, mock, images) = harness().await;
        let first = images
            .import_bytes("slot-1", "first.png", &png(Rgba([1, 2, 3, 255])), 5)
            .expect("first");
        let second = images
            .import_bytes("slot-1", "second.png", &png(Rgba([9, 8, 7, 255])), 5)
            .expect("second");
        mock.add_image_source(
            "NicoFlow",
            "NicoFlow Image - Main",
            Path::new(&first.asset.path),
        )
        .await;
        let invalid_config_path = images.root().join("config-directory");
        std::fs::create_dir_all(&invalid_config_path).expect("config directory");
        let controller_with_failed_config =
            controller_with_config_path(&controller, invalid_config_path);

        let result = controller_with_failed_config
            .apply_image("slot-1", &second.asset.id)
            .await;
        assert!(matches!(result, Err(StudioError::ConfigWriteFailed(_))));
        let observed = mock
            .image_file("NicoFlow Image - Main")
            .await
            .expect("observed file");
        assert!(same_file(&observed, Path::new(&first.asset.path)));
        assert!(controller_with_failed_config
            .images
            .load_apply_intent()
            .expect("intent")
            .is_none());
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn rollback_failure_reports_uncertain() {
        let (controller, mock, images) = harness().await;
        let first = images
            .import_bytes("slot-1", "first.png", &png(Rgba([1, 2, 3, 255])), 5)
            .expect("first");
        let second = images
            .import_bytes("slot-1", "second.png", &png(Rgba([9, 8, 7, 255])), 5)
            .expect("second");
        mock.add_image_source(
            "NicoFlow",
            "NicoFlow Image - Main",
            Path::new(&first.asset.path),
        )
        .await;
        mock.fail_set_file_on_call(2).await;
        let invalid_config_path = images.root().join("config-directory");
        std::fs::create_dir_all(&invalid_config_path).expect("config directory");
        let controller = controller_with_config_path(&controller, invalid_config_path);

        let result = controller.apply_image("slot-1", &second.asset.id).await;
        assert!(matches!(result, Err(StudioError::ImageApplyUncertain)));
        assert!(matches!(
            controller.snapshot_sync().image.apply,
            ImageApplySnapshot::Uncertain { .. }
        ));
        let observed = mock
            .image_file("NicoFlow Image - Main")
            .await
            .expect("observed file");
        assert!(same_file(&observed, Path::new(&second.asset.path)));
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn restart_reconcile_accepts_observed_target_file() {
        let (controller, mock, images) = harness().await;
        let first = images
            .import_bytes("slot-1", "first.png", &png(Rgba([1, 2, 3, 255])), 5)
            .expect("first");
        let second = images
            .import_bytes("slot-1", "second.png", &png(Rgba([9, 8, 7, 255])), 5)
            .expect("second");
        images
            .commit_current(
                "slot-1",
                &first.asset.id,
                5,
                &HashSet::from([first.asset.id.clone()]),
            )
            .expect("current");
        controller
            .update_slot_current_asset("slot-1", Some(&first.asset.id))
            .expect("configured current");
        mock.add_image_source(
            "NicoFlow",
            "NicoFlow Image - Main",
            Path::new(&second.asset.path),
        )
        .await;
        images
            .save_apply_intent(&ApplyIntent {
                operation_id: "restart-op".into(),
                slot_id: "slot-1".into(),
                from_asset_id: Some(first.asset.id.clone()),
                from_file: Some(first.asset.path.clone()),
                from_transform: None,
                to_asset_id: second.asset.id.clone(),
                to_file: second.asset.path.clone(),
                to_transform: None,
                phase: ApplyIntentPhase::ObsApplied,
                created_at: now_rfc3339(),
            })
            .expect("intent");

        controller.connect_and_sync().await.expect("reconcile");
        assert_eq!(
            controller.snapshot_sync().config.image_slots[0]
                .current_asset_id
                .as_deref(),
            Some(second.asset.id.as_str())
        );
        assert!(images.load_apply_intent().expect("intent").is_none());
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn restart_reconcile_restores_journaled_transform() {
        let (controller, mock, images) = harness().await;
        let imported = images
            .import_bytes("slot-1", "target.png", &png(Rgba([9, 8, 7, 255])), 5)
            .expect("image");
        mock.add_image_source(
            "NicoFlow",
            "NicoFlow Image - Main",
            Path::new(&imported.asset.path),
        )
        .await;
        let target_transform = ObsTransform {
            position_x: 321.0,
            position_y: 123.0,
            scale_x: 2.0,
            scale_y: 3.0,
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
            source_width: imported.asset.width as f32,
            source_height: imported.asset.height as f32,
        };
        images
            .save_apply_intent(&ApplyIntent {
                operation_id: "restart-transform-op".into(),
                slot_id: "slot-1".into(),
                from_asset_id: None,
                from_file: None,
                from_transform: None,
                to_asset_id: imported.asset.id.clone(),
                to_file: imported.asset.path.clone(),
                to_transform: Some(transform_to_snapshot(&target_transform)),
                phase: ApplyIntentPhase::ObsApplied,
                created_at: now_rfc3339(),
            })
            .expect("intent");

        controller.connect_and_sync().await.expect("reconcile");
        let item = mock
            .scene_item("NicoFlow", "NicoFlow Image - Main")
            .await
            .expect("scene item")
            .expect("item");
        let observed = mock
            .transform("NicoFlow", item.item_id)
            .await
            .expect("transform");
        assert_close(observed.position_x, target_transform.position_x);
        assert_close(observed.position_y, target_transform.position_y);
        assert_close(observed.scale_x, target_transform.scale_x);
        assert_close(observed.scale_y, target_transform.scale_y);
        assert_eq!(
            controller.snapshot_sync().config.image_slots[0]
                .current_asset_id
                .as_deref(),
            Some(imported.asset.id.as_str())
        );
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[tokio::test]
    async fn source_removal_does_not_switch_to_another_source() {
        let (controller, mock, images) = harness().await;
        let imported = images
            .import_bytes("slot-1", "standby.png", &png(Rgba([1, 2, 3, 255])), 5)
            .expect("image");
        controller.connect_and_sync().await.expect("connect");
        controller.mutate_snapshot(|snapshot| {
            snapshot.obs.phase = ObsConnectionPhase::Ready;
        });
        controller
            .apply_image("slot-1", &imported.asset.id)
            .await
            .expect("apply");
        controller.refresh_slots().await;
        assert!(
            controller.snapshot_sync().image.slots[0].available,
            "{:?}",
            controller.snapshot_sync().image.slots[0]
        );

        mock.remove_source("NicoFlow Image - Main").await;
        controller.refresh_slots().await;
        let slot = &controller.snapshot_sync().image.slots[0];
        assert!(!slot.available, "{slot:?}");
        assert!(slot.message.is_some());
        assert_eq!(slot.source_name, "NicoFlow Image - Main");
        let _ = std::fs::remove_dir_all(images.root());
    }

    #[test]
    fn image_data_url_contains_only_managed_bytes() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let (controller, _mock, images) = runtime.block_on(harness());
        let imported = images
            .import_bytes("slot-1", "standby.png", &png(Rgba([1, 2, 3, 255])), 5)
            .expect("image");
        let data_url = controller
            .image_data_url("slot-1", &imported.asset.id, false)
            .expect("data url");
        assert!(data_url.starts_with("data:image/png;base64,"));
        assert!(!data_url.contains(&imported.asset.path));
        let _ = std::fs::remove_dir_all(images.root());
    }

    fn controller_with_config_path(
        controller: &Arc<StudioController>,
        config_path: PathBuf,
    ) -> Arc<StudioController> {
        StudioController::with_dependencies(
            controller.config.clone(),
            config_path,
            controller.process.clone(),
            controller.transport.clone(),
            controller.images.clone(),
        )
    }
}
