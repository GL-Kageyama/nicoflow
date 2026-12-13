use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::{broadcast, mpsc};

use super::error::StudioError;
use super::types::{
    CanvasSize, ObsCapabilities, ObsEvent, ObsEventKind, ObsTransform, SceneItemRef, StreamStatus,
};

#[async_trait]
pub trait ObsImageTransport: Send + Sync {
    async fn connect(&self, connection_epoch: u64) -> Result<ObsCapabilities, StudioError>;
    async fn disconnect(&self) {}
    async fn subscribe(&self, sender: mpsc::Sender<ObsEvent>) -> Result<(), StudioError>;
    async fn current_scene(&self) -> Result<String, StudioError>;
    async fn canvas_size(&self, scene: &str) -> Result<CanvasSize, StudioError>;
    async fn input_kind(&self, input_name: &str) -> Result<Option<String>, StudioError>;
    async fn input_settings(&self, input_name: &str) -> Result<serde_json::Value, StudioError>;
    async fn image_file(&self, input_name: &str) -> Result<std::path::PathBuf, StudioError>;
    async fn set_image_file(&self, input_name: &str, path: &Path) -> Result<(), StudioError>;
    async fn create_image_input(
        &self,
        scene: &str,
        input_name: &str,
        path: &Path,
    ) -> Result<(), StudioError>;
    async fn remove_input(&self, input_name: &str) -> Result<(), StudioError>;
    async fn scene_item(
        &self,
        scene: &str,
        source: &str,
    ) -> Result<Option<SceneItemRef>, StudioError>;
    async fn ensure_scene_item(
        &self,
        scene: &str,
        source: &str,
    ) -> Result<SceneItemRef, StudioError>;
    async fn transform(&self, scene: &str, item_id: i64) -> Result<ObsTransform, StudioError>;
    async fn set_transform(
        &self,
        scene: &str,
        item_id: i64,
        transform: &ObsTransform,
    ) -> Result<(), StudioError>;
    async fn stream_status(&self) -> Result<StreamStatus, StudioError>;
    async fn start_stream(&self) -> Result<(), StudioError>;
    async fn stop_stream(&self) -> Result<(), StudioError>;
}

pub struct MockObsTransport {
    inner: tokio::sync::Mutex<MockState>,
    events: broadcast::Sender<ObsEvent>,
    connection_epoch: AtomicU64,
}

impl Default for MockObsTransport {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Default)]
struct MockState {
    scene: String,
    canvas: Option<CanvasSize>,
    inputs: HashMap<String, (String, serde_json::Value)>,
    items: HashMap<(String, String), SceneItemRef>,
    transforms: HashMap<(String, i64), ObsTransform>,
    stream: Option<StreamStatus>,
    fail_connect: bool,
    fail_connect_as_disconnected: bool,
    fail_set_file: bool,
    fail_set_file_at: Option<usize>,
    fail_image_file: bool,
    fail_transform: bool,
    set_file_calls: usize,
    set_file_delay: Option<Duration>,
    fail_start: bool,
    fail_stop: bool,
    start_delay: Option<Duration>,
    stop_delay: Option<Duration>,
    fail_subscribe_once: bool,
    connect_attempts: usize,
    subscribe_attempts: usize,
    start_calls: usize,
    stop_calls: usize,
    disconnect_calls: usize,
}

impl MockObsTransport {
    pub fn new() -> Self {
        let (events, _) = broadcast::channel(64);
        Self {
            inner: tokio::sync::Mutex::new(MockState {
                scene: "NicoFlow".into(),
                canvas: Some(CanvasSize {
                    width: 1920,
                    height: 1080,
                }),
                stream: Some(StreamStatus {
                    active: false,
                    reconnecting: false,
                    duration_ms: 0,
                    kbps: Some(6000),
                    dropped_frames: 0,
                    total_frames: 0,
                }),
                ..MockState::default()
            }),
            events,
            connection_epoch: AtomicU64::new(0),
        }
    }

    pub async fn set_failures(&self, connect: bool, set_file: bool, start: bool, stop: bool) {
        let mut state = self.inner.lock().await;
        state.fail_connect = connect;
        state.fail_set_file = set_file;
        state.fail_start = start;
        state.fail_stop = stop;
    }

    pub async fn fail_set_file_on_call(&self, call: usize) {
        self.inner.lock().await.fail_set_file_at = Some(call);
    }

    pub async fn set_read_failures(&self, image_file: bool, transform: bool) {
        let mut state = self.inner.lock().await;
        state.fail_image_file = image_file;
        state.fail_transform = transform;
    }

    pub async fn set_set_file_delay(&self, delay: Duration) {
        self.inner.lock().await.set_file_delay = Some(delay);
    }

    pub async fn set_start_delay(&self, delay: Duration) {
        self.inner.lock().await.start_delay = Some(delay);
    }

    pub async fn set_stop_delay(&self, delay: Duration) {
        self.inner.lock().await.stop_delay = Some(delay);
    }

    pub async fn fail_next_subscribe(&self) {
        self.inner.lock().await.fail_subscribe_once = true;
    }

    pub async fn set_disconnected_failures(&self, fail: bool) {
        self.inner.lock().await.fail_connect_as_disconnected = fail;
    }

    pub async fn set_stream_active(&self, active: bool) {
        let mut state = self.inner.lock().await;
        if let Some(stream) = state.stream.as_mut() {
            stream.active = active;
        }
        self.emit_event(ObsEventKind::StreamState {
            active,
            reconnecting: false,
            state: if active { "started" } else { "stopped" }.into(),
        });
    }

    pub fn emit_event(&self, event: ObsEventKind) {
        let _ = self.events.send(ObsEvent::new(
            self.connection_epoch.load(Ordering::Acquire),
            event,
        ));
    }

    pub fn emit_event_for_epoch(&self, connection_epoch: u64, event: ObsEventKind) {
        let _ = self.events.send(ObsEvent::new(connection_epoch, event));
    }

    pub async fn connect_attempts(&self) -> usize {
        self.inner.lock().await.connect_attempts
    }

    pub async fn subscribe_attempts(&self) -> usize {
        self.inner.lock().await.subscribe_attempts
    }

    pub async fn stop_calls(&self) -> usize {
        self.inner.lock().await.stop_calls
    }

    pub async fn set_file_calls(&self) -> usize {
        self.inner.lock().await.set_file_calls
    }

    pub async fn start_calls(&self) -> usize {
        self.inner.lock().await.start_calls
    }

    pub async fn disconnect_calls(&self) -> usize {
        self.inner.lock().await.disconnect_calls
    }

    pub fn subscriber_count(&self) -> usize {
        self.events.receiver_count()
    }

    pub async fn remove_source(&self, name: &str) {
        let mut state = self.inner.lock().await;
        state.inputs.remove(name);
        state.items.retain(|(_, source), _| source != name);
        drop(state);
        self.emit_event(ObsEventKind::InputRemoved {
            input_name: name.into(),
        });
    }

    pub async fn add_image_source(&self, scene: &str, name: &str, file: &Path) {
        let mut state = self.inner.lock().await;
        state.inputs.insert(
            name.into(),
            (
                "image_source".into(),
                serde_json::json!({"file": file.to_string_lossy()}),
            ),
        );
        state.items.insert(
            (scene.into(), name.into()),
            SceneItemRef {
                item_id: 1,
                enabled: true,
            },
        );
        state.transforms.insert(
            (scene.into(), 1),
            ObsTransform {
                position_x: 960.0,
                position_y: 540.0,
                scale_x: 1.0,
                scale_y: 1.0,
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
                source_width: 1920.0,
                source_height: 1080.0,
            },
        );
    }

    pub async fn set_input_kind(&self, input_name: &str, kind: &str) {
        if let Some((current_kind, _)) = self.inner.lock().await.inputs.get_mut(input_name) {
            *current_kind = kind.into();
        }
    }
}

#[async_trait]
impl ObsImageTransport for MockObsTransport {
    async fn connect(&self, connection_epoch: u64) -> Result<ObsCapabilities, StudioError> {
        let mut state = self.inner.lock().await;
        state.connect_attempts = state.connect_attempts.saturating_add(1);
        if state.fail_connect {
            return Err(StudioError::ObsAuthFailed);
        }
        if state.fail_connect_as_disconnected {
            return Err(StudioError::ObsDisconnected);
        }
        self.connection_epoch
            .store(connection_epoch, Ordering::Release);
        Ok(ObsCapabilities {
            obs_version: "33.0.3".into(),
            web_socket_version: "5.7.6".into(),
            rpc_version: 1,
        })
    }

    async fn disconnect(&self) {
        let mut state = self.inner.lock().await;
        state.disconnect_calls = state.disconnect_calls.saturating_add(1);
    }

    async fn subscribe(&self, sender: mpsc::Sender<ObsEvent>) -> Result<(), StudioError> {
        let mut state = self.inner.lock().await;
        state.subscribe_attempts = state.subscribe_attempts.saturating_add(1);
        if state.fail_subscribe_once {
            state.fail_subscribe_once = false;
            return Err(StudioError::ObsDisconnected);
        }
        drop(state);
        let mut events = self.events.subscribe();
        tokio::spawn(async move {
            while let Ok(event) = events.recv().await {
                if sender.send(event).await.is_err() {
                    break;
                }
            }
        });
        Ok(())
    }

    async fn current_scene(&self) -> Result<String, StudioError> {
        Ok(self.inner.lock().await.scene.clone())
    }

    async fn canvas_size(&self, _scene: &str) -> Result<CanvasSize, StudioError> {
        self.inner
            .lock()
            .await
            .canvas
            .clone()
            .ok_or_else(|| StudioError::Protocol("missing canvas".into()))
    }

    async fn input_kind(&self, input_name: &str) -> Result<Option<String>, StudioError> {
        Ok(self
            .inner
            .lock()
            .await
            .inputs
            .get(input_name)
            .map(|(kind, _)| kind.clone()))
    }

    async fn input_settings(&self, input_name: &str) -> Result<serde_json::Value, StudioError> {
        self.inner
            .lock()
            .await
            .inputs
            .get(input_name)
            .map(|(_, settings)| settings.clone())
            .ok_or_else(|| StudioError::SourceNotFound(input_name.into()))
    }

    async fn image_file(&self, input_name: &str) -> Result<std::path::PathBuf, StudioError> {
        let state = self.inner.lock().await;
        if state.fail_image_file {
            return Err(StudioError::Protocol(
                "injected image file read failure".into(),
            ));
        }
        let settings = state
            .inputs
            .get(input_name)
            .map(|(_, settings)| settings)
            .ok_or_else(|| StudioError::SourceNotFound(input_name.into()))?;
        settings
            .get("file")
            .and_then(serde_json::Value::as_str)
            .map(std::path::PathBuf::from)
            .ok_or_else(|| StudioError::SourceKindMismatch(input_name.into()))
    }

    async fn set_image_file(&self, input_name: &str, path: &Path) -> Result<(), StudioError> {
        let delay = {
            let mut state = self.inner.lock().await;
            state.set_file_calls = state.set_file_calls.saturating_add(1);
            if state.fail_set_file {
                return Err(StudioError::ImageApplyFailed("injected failure".into()));
            }
            if state.fail_set_file_at == Some(state.set_file_calls) {
                return Err(StudioError::ImageApplyFailed(
                    "injected rollback failure".into(),
                ));
            }
            state.set_file_delay
        };
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
        let mut state = self.inner.lock().await;
        let (_, settings) = state
            .inputs
            .get_mut(input_name)
            .ok_or_else(|| StudioError::SourceNotFound(input_name.into()))?;
        settings["file"] = serde_json::Value::String(path.to_string_lossy().into_owned());
        drop(state);
        self.emit_event(ObsEventKind::InputChanged {
            input_name: input_name.into(),
            kind: Some("image_source".into()),
            file: Some(path.to_path_buf()),
        });
        Ok(())
    }

    async fn create_image_input(
        &self,
        scene: &str,
        input_name: &str,
        path: &Path,
    ) -> Result<(), StudioError> {
        self.add_image_source(scene, input_name, path).await;
        Ok(())
    }

    async fn remove_input(&self, input_name: &str) -> Result<(), StudioError> {
        self.remove_source(input_name).await;
        Ok(())
    }

    async fn scene_item(
        &self,
        scene: &str,
        source: &str,
    ) -> Result<Option<SceneItemRef>, StudioError> {
        Ok(self
            .inner
            .lock()
            .await
            .items
            .get(&(scene.into(), source.into()))
            .cloned())
    }

    async fn ensure_scene_item(
        &self,
        scene: &str,
        source: &str,
    ) -> Result<SceneItemRef, StudioError> {
        let mut state = self.inner.lock().await;
        if !state.inputs.contains_key(source) {
            return Err(StudioError::SourceNotFound(source.into()));
        }
        Ok(state
            .items
            .entry((scene.into(), source.into()))
            .or_insert(SceneItemRef {
                item_id: 1,
                enabled: true,
            })
            .clone())
    }

    async fn transform(&self, scene: &str, item_id: i64) -> Result<ObsTransform, StudioError> {
        let state = self.inner.lock().await;
        if state.fail_transform {
            return Err(StudioError::Protocol(
                "injected transform read failure".into(),
            ));
        }
        state
            .transforms
            .get(&(scene.into(), item_id))
            .cloned()
            .ok_or_else(|| StudioError::Protocol("missing transform".into()))
    }

    async fn set_transform(
        &self,
        scene: &str,
        item_id: i64,
        transform: &ObsTransform,
    ) -> Result<(), StudioError> {
        self.inner
            .lock()
            .await
            .transforms
            .insert((scene.into(), item_id), transform.clone());
        Ok(())
    }

    async fn stream_status(&self) -> Result<StreamStatus, StudioError> {
        self.inner
            .lock()
            .await
            .stream
            .clone()
            .ok_or_else(|| StudioError::Protocol("missing stream status".into()))
    }

    async fn start_stream(&self) -> Result<(), StudioError> {
        let delay = {
            let mut state = self.inner.lock().await;
            state.start_calls = state.start_calls.saturating_add(1);
            if state.fail_start {
                return Err(StudioError::StreamStartFailed("injected failure".into()));
            }
            state.start_delay
        };
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
        let mut state = self.inner.lock().await;
        if let Some(stream) = state.stream.as_mut() {
            stream.active = true;
        }
        drop(state);
        self.emit_event(ObsEventKind::StreamState {
            active: true,
            reconnecting: false,
            state: "started".into(),
        });
        Ok(())
    }

    async fn stop_stream(&self) -> Result<(), StudioError> {
        let delay = {
            let mut state = self.inner.lock().await;
            state.stop_calls = state.stop_calls.saturating_add(1);
            if state.fail_stop {
                return Err(StudioError::StreamStopFailed("injected failure".into()));
            }
            state.stop_delay
        };
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
        let mut state = self.inner.lock().await;
        if let Some(stream) = state.stream.as_mut() {
            stream.active = false;
            stream.duration_ms = 0;
        }
        drop(state);
        self.emit_event(ObsEventKind::StreamState {
            active: false,
            reconnecting: false,
            state: "stopped".into(),
        });
        Ok(())
    }
}
