use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use obws::client::DangerousConnectConfig;
use obws::common::{Alignment, BoundsType};
use obws::requests::inputs::{Create, InputId, SetSettings};
use obws::requests::scene_items::{
    Bounds, CreateSceneItem, Crop, Position, Scale, SceneItemTransform, SetTransform,
};
use obws::requests::scenes::SceneId;
use obws::requests::sources::SourceId;
use obws::requests::EventSubscription;
use obws::Client;
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio::sync::{broadcast, mpsc, Mutex};
use tokio_tungstenite::{
    connect_async, tungstenite::Message as WsMessage, MaybeTlsStream, WebSocketStream,
};

use super::error::StudioError;
use super::obs_image_transport::ObsImageTransport;
use super::types::{
    CanvasSize, ObsCapabilities, ObsEvent, ObsEventKind, ObsTransform, SceneItemRef, StreamStatus,
};
use super::video::{
    CaptureTargetItem, CreatedVideoInput, ObsVideoTransport, VideoCapabilities, VideoInputInfo,
    VideoSceneInfo, VideoSceneItem,
};

const OBS_HOST: &str = "127.0.0.1";
const OBS_WEBSOCKET_PORT: u16 = 4455;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

pub struct ObwsImageTransport {
    client: Mutex<Option<Arc<Client>>>,
    endpoint: Mutex<Option<(String, u16)>>,
    event_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    events: broadcast::Sender<ObsEvent>,
}

impl Default for ObwsImageTransport {
    fn default() -> Self {
        let (events, _) = broadcast::channel(256);
        Self {
            client: Mutex::new(None),
            endpoint: Mutex::new(None),
            event_task: Mutex::new(None),
            events,
        }
    }
}

impl ObwsImageTransport {
    pub fn new() -> Self {
        Self::default()
    }

    async fn raw_query(
        &self,
        request_type: &str,
        request_data: Value,
    ) -> Result<Value, StudioError> {
        let (host, port) = self
            .endpoint
            .lock()
            .await
            .clone()
            .ok_or(StudioError::ObsDisconnected)?;
        let mut socket = open_raw_obs(&host, port, 0).await?;
        socket
            .send(WsMessage::Text(
                json!({
                    "op": 6,
                    "d": {
                        "requestType": request_type,
                        "requestId": "nicoflow-compat-query",
                        "requestData": request_data
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .map_err(protocol_message_error)?;
        let response = loop {
            let response = receive_obs_json(&mut socket).await?;
            if response.get("op").and_then(Value::as_u64) == Some(7)
                && response.pointer("/d/requestId").and_then(Value::as_str)
                    == Some("nicoflow-compat-query")
            {
                break response;
            }
            if response.get("op").and_then(Value::as_u64) == Some(9) {
                return Err(StudioError::Protocol(format!(
                    "OBS {request_type} failed: {}",
                    response
                        .pointer("/d/requestStatus/comment")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown error")
                )));
            }
        };
        let _ = socket.close(None).await;
        if response
            .pointer("/d/requestStatus/result")
            .and_then(Value::as_bool)
            != Some(true)
        {
            let code = response
                .pointer("/d/requestStatus/code")
                .and_then(Value::as_u64)
                .unwrap_or_default();
            return Err(StudioError::Protocol(format!(
                "OBS rejected {request_type} ({code})"
            )));
        }
        Ok(response
            .pointer("/d/responseData")
            .cloned()
            .unwrap_or(Value::Null))
    }

    async fn client(&self) -> Result<Arc<Client>, StudioError> {
        self.client
            .lock()
            .await
            .clone()
            .ok_or(StudioError::ObsDisconnected)
    }

    async fn reset_connection(&self) {
        self.client.lock().await.take();
        self.endpoint.lock().await.take();
        if let Some(task) = self.event_task.lock().await.take() {
            task.abort();
        }
    }
}

#[async_trait]
impl ObsImageTransport for ObwsImageTransport {
    async fn connect(&self, connection_epoch: u64) -> Result<ObsCapabilities, StudioError> {
        self.connect_endpoint(OBS_HOST, OBS_WEBSOCKET_PORT, connection_epoch)
            .await
    }

    async fn disconnect(&self) {
        self.reset_connection().await;
    }

    async fn subscribe(&self, sender: mpsc::Sender<ObsEvent>) -> Result<(), StudioError> {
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
        let response = self
            .raw_query("GetCurrentProgramScene", Value::Null)
            .await?;
        let scene = response
            .get("currentProgramSceneName")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if scene.is_empty() {
            return Err(StudioError::Protocol("empty scene name".into()));
        }
        Ok(scene.to_owned())
    }

    async fn canvas_size(&self, _scene: &str) -> Result<CanvasSize, StudioError> {
        let client = self.client().await?;
        let video = client
            .config()
            .video_settings()
            .await
            .map_err(protocol_error)?;
        Ok(CanvasSize {
            width: video.base_width,
            height: video.base_height,
        })
    }

    async fn input_kind(&self, input_name: &str) -> Result<Option<String>, StudioError> {
        let response = self.raw_query("GetInputList", Value::Null).await?;
        Ok(response
            .get("inputs")
            .and_then(Value::as_array)
            .and_then(|inputs| {
                inputs.iter().find(|input| {
                    input.get("inputName").and_then(Value::as_str) == Some(input_name)
                })
            })
            .and_then(|input| {
                input
                    .get("unversionedInputKind")
                    .or_else(|| input.get("inputKind"))
            })
            .and_then(Value::as_str)
            .map(str::to_owned))
    }

    async fn input_settings(&self, input_name: &str) -> Result<Value, StudioError> {
        let client = self.client().await?;
        client
            .inputs()
            .settings::<Value>(InputId::Name(input_name))
            .await
            .map(|response| response.settings)
            .map_err(protocol_error)
    }

    async fn image_file(&self, input_name: &str) -> Result<PathBuf, StudioError> {
        self.input_settings(input_name)
            .await?
            .get("file")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .ok_or_else(|| StudioError::SourceKindMismatch(input_name.into()))
    }

    async fn set_image_file(&self, input_name: &str, path: &Path) -> Result<(), StudioError> {
        let client = self.client().await?;
        let path = path
            .to_str()
            .ok_or_else(|| StudioError::InvalidInput("image path is not UTF-8".into()))?;
        client
            .inputs()
            .set_settings(SetSettings {
                input: InputId::Name(input_name),
                settings: &json!({"file": path}),
                overlay: Some(true),
            })
            .await
            .map_err(|error| StudioError::ImageApplyFailed(error.to_string()))
    }

    async fn create_image_input(
        &self,
        scene: &str,
        input_name: &str,
        path: &Path,
    ) -> Result<(), StudioError> {
        let client = self.client().await?;
        let file = path
            .to_str()
            .ok_or_else(|| StudioError::InvalidInput("image path is not UTF-8".into()))?;
        client
            .inputs()
            .create(Create {
                scene: SceneId::Name(scene),
                input: input_name,
                kind: "image_source",
                settings: Some(json!({"file": file})),
                enabled: Some(true),
            })
            .await
            .map(|_| ())
            .map_err(protocol_error)
    }

    async fn remove_input(&self, input_name: &str) -> Result<(), StudioError> {
        let client = self.client().await?;
        client
            .inputs()
            .remove(InputId::Name(input_name))
            .await
            .map_err(protocol_error)
    }

    async fn scene_item(
        &self,
        scene: &str,
        source: &str,
    ) -> Result<Option<SceneItemRef>, StudioError> {
        let client = self.client().await?;
        let response = self
            .raw_query("GetSceneItemList", json!({"sceneName": scene}))
            .await?;
        let Some(item_id) = response
            .get("sceneItems")
            .and_then(Value::as_array)
            .and_then(|items| {
                items
                    .iter()
                    .find(|item| item.get("sourceName").and_then(Value::as_str) == Some(source))
            })
            .and_then(|item| item.get("sceneItemId"))
            .and_then(Value::as_i64)
        else {
            return Ok(None);
        };
        let enabled = client
            .scene_items()
            .enabled(SceneId::Name(scene), item_id)
            .await
            .map_err(protocol_error)?;
        Ok(Some(SceneItemRef { item_id, enabled }))
    }

    async fn ensure_scene_item(
        &self,
        scene: &str,
        source: &str,
    ) -> Result<SceneItemRef, StudioError> {
        if let Some(item) = self.scene_item(scene, source).await? {
            return Ok(item);
        }
        let client = self.client().await?;
        let item_id = client
            .scene_items()
            .create(CreateSceneItem {
                scene: SceneId::Name(scene),
                source: SourceId::Name(source),
                enabled: Some(true),
            })
            .await
            .map_err(protocol_error)?;
        Ok(SceneItemRef {
            item_id,
            enabled: true,
        })
    }

    async fn transform(&self, scene: &str, item_id: i64) -> Result<ObsTransform, StudioError> {
        let client = self.client().await?;
        let transform = client
            .scene_items()
            .transform(SceneId::Name(scene), item_id)
            .await
            .map_err(protocol_error)?;
        Ok(ObsTransform {
            position_x: transform.position_x,
            position_y: transform.position_y,
            scale_x: transform.scale_x,
            scale_y: transform.scale_y,
            rotation: transform.rotation,
            alignment: u8::from(transform.alignment).into(),
            bounds_type: bounds_type_name(transform.bounds_type).into(),
            bounds_alignment: u8::from(transform.bounds_alignment).into(),
            bounds_width: Some(transform.bounds_width),
            bounds_height: Some(transform.bounds_height),
            crop_left: transform.crop_left as i32,
            crop_right: transform.crop_right as i32,
            crop_top: transform.crop_top as i32,
            crop_bottom: transform.crop_bottom as i32,
            source_width: transform.source_width,
            source_height: transform.source_height,
        })
    }

    async fn set_transform(
        &self,
        scene: &str,
        item_id: i64,
        transform: &ObsTransform,
    ) -> Result<(), StudioError> {
        let client = self.client().await?;
        client
            .scene_items()
            .set_transform(SetTransform {
                scene: SceneId::Name(scene),
                item_id,
                transform: scene_item_transform(transform),
            })
            .await
            .map_err(protocol_error)
    }

    async fn stream_status(&self) -> Result<StreamStatus, StudioError> {
        let client = self.client().await?;
        let status = client.streaming().status().await.map_err(protocol_error)?;
        let duration_ms = status.duration.whole_milliseconds().max(0) as u64;
        let kbps = status.bytes.saturating_mul(8).checked_div(duration_ms);
        Ok(StreamStatus {
            active: status.active,
            reconnecting: status.reconnecting,
            duration_ms,
            kbps,
            dropped_frames: u64::from(status.skipped_frames),
            total_frames: u64::from(status.total_frames),
        })
    }

    async fn start_stream(&self) -> Result<(), StudioError> {
        let client = self.client().await?;
        client
            .streaming()
            .start()
            .await
            .map_err(|error| StudioError::StreamStartFailed(error.to_string()))
    }

    async fn stop_stream(&self) -> Result<(), StudioError> {
        let client = self.client().await?;
        client
            .streaming()
            .stop()
            .await
            .map_err(|error| StudioError::StreamStopFailed(error.to_string()))
    }
}

#[async_trait]
impl ObsVideoTransport for ObwsImageTransport {
    async fn video_capabilities(&self) -> Result<VideoCapabilities, StudioError> {
        let version = self.video_query("GetVersion", Value::Null).await?;
        let input_kinds = self
            .video_query("GetInputKindList", json!({"unversioned": false}))
            .await?;
        Ok(VideoCapabilities {
            obs_version: version
                .get("obsVersion")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            available_requests: string_array(version.get("availableRequests")),
            input_kinds: string_array(input_kinds.get("inputKinds")),
            supported_image_formats: string_array(version.get("supportedImageFormats")),
        })
    }

    async fn video_canvas_size(&self) -> Result<CanvasSize, StudioError> {
        let response = self.video_query("GetVideoSettings", Value::Null).await?;
        let width = response
            .get("baseWidth")
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| StudioError::VideoProtocol("video width is missing".into()))?;
        let height = response
            .get("baseHeight")
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| StudioError::VideoProtocol("video height is missing".into()))?;
        Ok(CanvasSize { width, height })
    }

    async fn video_input_default_settings(&self, kind: &str) -> Result<Value, StudioError> {
        let response = self
            .video_query("GetInputDefaultSettings", json!({"inputKind": kind}))
            .await?;
        Ok(response
            .get("inputDefaultSettings")
            .cloned()
            .unwrap_or(Value::Null))
    }

    async fn video_list_inputs(&self) -> Result<Vec<VideoInputInfo>, StudioError> {
        let response = self.video_query("GetInputList", Value::Null).await?;
        Ok(objects(response.get("inputs"))
            .into_iter()
            .filter_map(|input| {
                Some(VideoInputInfo {
                    uuid: input.get("inputUuid")?.as_str()?.to_owned(),
                    name: input.get("inputName")?.as_str()?.to_owned(),
                    kind: input
                        .get("unversionedInputKind")
                        .or_else(|| input.get("inputKind"))
                        .and_then(Value::as_str)?
                        .to_owned(),
                })
            })
            .collect())
    }

    async fn video_list_scenes(&self) -> Result<Vec<VideoSceneInfo>, StudioError> {
        let response = self.video_query("GetSceneList", Value::Null).await?;
        Ok(objects(response.get("scenes"))
            .into_iter()
            .filter_map(video_scene_from_value)
            .collect())
    }

    async fn video_scene(&self, uuid: &str) -> Result<Option<VideoSceneInfo>, StudioError> {
        Ok(self
            .video_list_scenes()
            .await?
            .into_iter()
            .find(|scene| scene.uuid == uuid))
    }

    async fn video_current_scene(&self) -> Result<VideoSceneInfo, StudioError> {
        let response = self
            .video_query("GetCurrentProgramScene", Value::Null)
            .await?;
        let uuid = response
            .get("currentProgramSceneUuid")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let name = response
            .get("currentProgramSceneName")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if uuid.is_empty() || name.is_empty() {
            return Err(StudioError::Video("BASE_SCENE_REQUIRED"));
        }
        Ok(VideoSceneInfo {
            uuid: uuid.to_owned(),
            name: name.to_owned(),
        })
    }

    async fn video_set_current_scene(&self, uuid: &str) -> Result<(), StudioError> {
        self.video_query("SetCurrentProgramScene", json!({"sceneUuid": uuid}))
            .await
            .map(|_| ())
    }

    async fn video_create_scene(&self, name: &str) -> Result<VideoSceneInfo, StudioError> {
        let response = self
            .video_query("CreateScene", json!({"sceneName": name}))
            .await?;
        let uuid = response
            .get("sceneUuid")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or(StudioError::Video("SOURCE_UUID_UNAVAILABLE"))?;
        Ok(VideoSceneInfo {
            uuid: uuid.to_owned(),
            name: name.to_owned(),
        })
    }

    async fn video_remove_scene(&self, uuid: &str) -> Result<(), StudioError> {
        self.video_query("RemoveScene", json!({"sceneUuid": uuid}))
            .await
            .map(|_| ())
    }

    async fn video_create_input(
        &self,
        staging_scene_uuid: &str,
        name: &str,
        kind: &str,
        settings: Value,
    ) -> Result<CreatedVideoInput, StudioError> {
        let response = self
            .video_query(
                "CreateInput",
                json!({
                    "sceneUuid": staging_scene_uuid,
                    "inputName": name,
                    "inputKind": kind,
                    "inputSettings": settings,
                    "sceneItemEnabled": true
                }),
            )
            .await?;
        let input_uuid = response
            .get("inputUuid")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or(StudioError::Video("SOURCE_UUID_UNAVAILABLE"))?;
        let scene_item_id = response
            .get("sceneItemId")
            .and_then(Value::as_i64)
            .ok_or(StudioError::Video("SOURCE_UUID_UNAVAILABLE"))?;
        Ok(CreatedVideoInput {
            input_uuid: input_uuid.to_owned(),
            input_name: name.to_owned(),
            scene_uuid: staging_scene_uuid.to_owned(),
            scene_item_id,
        })
    }

    async fn video_input(&self, uuid: &str) -> Result<Option<VideoInputInfo>, StudioError> {
        Ok(self
            .video_list_inputs()
            .await?
            .into_iter()
            .find(|input| input.uuid == uuid))
    }

    async fn video_input_settings(&self, uuid: &str) -> Result<Value, StudioError> {
        let response = self
            .video_query("GetInputSettings", json!({"inputUuid": uuid}))
            .await?;
        Ok(response
            .get("inputSettings")
            .cloned()
            .unwrap_or(Value::Null))
    }

    async fn video_set_input_settings(
        &self,
        uuid: &str,
        settings: Value,
    ) -> Result<(), StudioError> {
        self.video_query(
            "SetInputSettings",
            json!({"inputUuid": uuid, "inputSettings": settings, "overlay": true}),
        )
        .await
        .map(|_| ())
    }

    async fn video_target_items(
        &self,
        input_uuid: &str,
        property: &str,
    ) -> Result<Vec<CaptureTargetItem>, StudioError> {
        let input = self
            .video_input(input_uuid)
            .await?
            .ok_or(StudioError::Video("SOURCE_MISSING"))?;
        // This property-list API crashes obs-websocket for macOS screen_capture.
        if input.kind == "screen_capture" {
            return Err(StudioError::Video("VIDEO_TARGET_CATALOG_UNSAFE"));
        }
        let response = self
            .video_query(
                "GetInputPropertiesListPropertyItems",
                json!({"inputUuid": input_uuid, "propertyName": property}),
            )
            .await?;
        Ok(objects(response.get("propertyItems"))
            .into_iter()
            .filter_map(|item| {
                Some(CaptureTargetItem {
                    label: item.get("itemName")?.as_str()?.to_owned(),
                    value: item.get("itemValue")?.clone(),
                    enabled: item
                        .get("itemEnabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(true),
                })
            })
            .collect())
    }

    async fn video_remove_input(&self, uuid: &str) -> Result<(), StudioError> {
        self.video_query("RemoveInput", json!({"inputUuid": uuid}))
            .await
            .map(|_| ())
    }

    async fn video_create_scene_item(
        &self,
        scene_uuid: &str,
        source_uuid: &str,
        enabled: bool,
    ) -> Result<i64, StudioError> {
        let response = self
            .video_query(
                "CreateSceneItem",
                json!({
                    "sceneUuid": scene_uuid,
                    "sourceUuid": source_uuid,
                    "sceneItemEnabled": enabled
                }),
            )
            .await?;
        response
            .get("sceneItemId")
            .and_then(Value::as_i64)
            .ok_or_else(|| StudioError::VideoProtocol("scene item id is missing".into()))
    }

    async fn video_remove_scene_item(
        &self,
        scene_uuid: &str,
        item_id: i64,
    ) -> Result<(), StudioError> {
        self.video_query(
            "RemoveSceneItem",
            json!({"sceneUuid": scene_uuid, "sceneItemId": item_id}),
        )
        .await
        .map(|_| ())
    }

    async fn video_set_scene_item_index(
        &self,
        scene_uuid: &str,
        item_id: i64,
        index: i64,
    ) -> Result<(), StudioError> {
        self.video_query(
            "SetSceneItemIndex",
            json!({
                "sceneUuid": scene_uuid,
                "sceneItemId": item_id,
                "sceneItemIndex": index
            }),
        )
        .await
        .map(|_| ())
    }

    async fn video_scene_items(
        &self,
        scene_uuid: &str,
    ) -> Result<Vec<VideoSceneItem>, StudioError> {
        let response = self
            .video_query("GetSceneItemList", json!({"sceneUuid": scene_uuid}))
            .await?;
        Ok(objects(response.get("sceneItems"))
            .into_iter()
            .filter_map(video_scene_item_from_value)
            .collect())
    }

    async fn video_group_items(
        &self,
        group_name: &str,
    ) -> Result<Vec<VideoSceneItem>, StudioError> {
        let response = self
            .video_query("GetGroupSceneItemList", json!({"sceneName": group_name}))
            .await?;
        Ok(objects(response.get("sceneItems"))
            .into_iter()
            .filter_map(video_scene_item_from_value)
            .collect())
    }

    async fn video_scene_item_transform(
        &self,
        scene_uuid: &str,
        item_id: i64,
    ) -> Result<ObsTransform, StudioError> {
        let response = self
            .video_query(
                "GetSceneItemTransform",
                json!({"sceneUuid": scene_uuid, "sceneItemId": item_id}),
            )
            .await?;
        observation_transform_from_value(
            response
                .get("sceneItemTransform")
                .ok_or_else(|| StudioError::VideoProtocol("transform is missing".into()))?,
        )
    }

    async fn video_set_scene_item_transform(
        &self,
        scene_uuid: &str,
        item_id: i64,
        transform: &ObsTransform,
    ) -> Result<(), StudioError> {
        self.video_query(
            "SetSceneItemTransform",
            json!({
                "sceneUuid": scene_uuid,
                "sceneItemId": item_id,
                "sceneItemTransform": observation_transform_to_value(transform)
            }),
        )
        .await
        .map(|_| ())
    }

    async fn video_input_mute(&self, input_uuid: &str) -> Result<bool, StudioError> {
        let response = self
            .video_query("GetInputMute", json!({"inputUuid": input_uuid}))
            .await?;
        response
            .get("inputMuted")
            .and_then(Value::as_bool)
            .ok_or_else(|| StudioError::VideoProtocol("input mute is missing".into()))
    }

    async fn video_set_input_mute(&self, input_uuid: &str, muted: bool) -> Result<(), StudioError> {
        self.video_query(
            "SetInputMute",
            json!({"inputUuid": input_uuid, "inputMuted": muted}),
        )
        .await
        .map(|_| ())
    }

    async fn video_screenshot_data_url(&self, source_uuid: &str) -> Result<String, StudioError> {
        let response = self
            .video_query(
                "GetSourceScreenshot",
                json!({
                    "sourceUuid": source_uuid,
                    "imageFormat": "jpeg",
                    "imageWidth": 640,
                    "imageCompressionQuality": 70
                }),
            )
            .await?;
        response
            .get("imageData")
            .and_then(Value::as_str)
            .filter(|value| value.starts_with("data:image/jpeg;base64,"))
            .map(str::to_owned)
            .ok_or(StudioError::Video("VIDEO_PREVIEW_FAILED"))
    }
}

impl ObwsImageTransport {
    async fn video_query(
        &self,
        request_type: &str,
        request_data: Value,
    ) -> Result<Value, StudioError> {
        self.raw_query(request_type, request_data)
            .await
            .map_err(|error| match error {
                StudioError::ObsDisconnected => StudioError::ObsDisconnected,
                StudioError::Protocol(detail) => {
                    StudioError::VideoProtocol(format!("{request_type}: {detail}"))
                }
                _ => StudioError::VideoProtocol(format!("{request_type} failed")),
            })
    }
}

fn string_array(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn objects(value: Option<&Value>) -> Vec<&serde_json::Map<String, Value>> {
    value
        .and_then(Value::as_array)
        .map(|values| values.iter().filter_map(Value::as_object).collect())
        .unwrap_or_default()
}

fn video_scene_from_value(scene: &serde_json::Map<String, Value>) -> Option<VideoSceneInfo> {
    Some(VideoSceneInfo {
        uuid: scene.get("sceneUuid")?.as_str()?.to_owned(),
        name: scene.get("sceneName")?.as_str()?.to_owned(),
    })
}

fn video_scene_item_from_value(item: &serde_json::Map<String, Value>) -> Option<VideoSceneItem> {
    Some(VideoSceneItem {
        item_id: item.get("sceneItemId")?.as_i64()?,
        index: item
            .get("sceneItemIndex")
            .and_then(Value::as_i64)
            .unwrap_or_default(),
        source_uuid: item.get("sourceUuid")?.as_str()?.to_owned(),
        source_name: item
            .get("sourceName")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        source_type: item
            .get("sourceType")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        input_kind: item
            .get("inputKind")
            .and_then(Value::as_str)
            .map(str::to_owned),
        enabled: item
            .get("sceneItemEnabled")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        is_group: item
            .get("isGroup")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn observation_transform_from_value(transform: &Value) -> Result<ObsTransform, StudioError> {
    fn number(transform: &Value, key: &str) -> Result<f32, StudioError> {
        transform
            .get(key)
            .and_then(Value::as_f64)
            .map(|value| value as f32)
            .ok_or_else(|| StudioError::VideoProtocol(format!("transform {key} is missing")))
    }
    fn integer(transform: &Value, key: &str) -> i32 {
        transform
            .get(key)
            .and_then(Value::as_i64)
            .and_then(|value| i32::try_from(value).ok())
            .unwrap_or_default()
    }
    Ok(ObsTransform {
        position_x: number(transform, "positionX")?,
        position_y: number(transform, "positionY")?,
        scale_x: number(transform, "scaleX")?,
        scale_y: number(transform, "scaleY")?,
        rotation: number(transform, "rotation")?,
        alignment: integer(transform, "alignment"),
        bounds_type: transform
            .get("boundsType")
            .and_then(Value::as_str)
            .unwrap_or("OBS_BOUNDS_NONE")
            .to_owned(),
        bounds_alignment: integer(transform, "boundsAlignment"),
        bounds_width: transform
            .get("boundsWidth")
            .and_then(Value::as_f64)
            .map(|value| value as f32),
        bounds_height: transform
            .get("boundsHeight")
            .and_then(Value::as_f64)
            .map(|value| value as f32),
        crop_left: integer(transform, "cropLeft"),
        crop_right: integer(transform, "cropRight"),
        crop_top: integer(transform, "cropTop"),
        crop_bottom: integer(transform, "cropBottom"),
        source_width: number(transform, "sourceWidth")?,
        source_height: number(transform, "sourceHeight")?,
    })
}

fn observation_transform_to_value(transform: &ObsTransform) -> Value {
    let dimensions_allowed = transform.bounds_type != "OBS_BOUNDS_NONE";
    let mut value = json!({
        "positionX": transform.position_x,
        "positionY": transform.position_y,
        "scaleX": transform.scale_x,
        "scaleY": transform.scale_y,
        "rotation": transform.rotation,
        "alignment": transform.alignment,
        "boundsType": transform.bounds_type,
        "boundsAlignment": transform.bounds_alignment,
        "cropLeft": transform.crop_left.max(0),
        "cropRight": transform.crop_right.max(0),
        "cropTop": transform.crop_top.max(0),
        "cropBottom": transform.crop_bottom.max(0)
    });
    if dimensions_allowed {
        if let Some(width) = transform.bounds_width {
            value["boundsWidth"] = json!(width);
        }
        if let Some(height) = transform.bounds_height {
            value["boundsHeight"] = json!(height);
        }
    }
    value
}

impl ObwsImageTransport {
    async fn connect_endpoint(
        &self,
        host: &str,
        port: u16,
        connection_epoch: u64,
    ) -> Result<ObsCapabilities, StudioError> {
        self.reset_connection().await;
        let client = Client::connect_with_config(obws::client::ConnectConfig {
            host,
            port,
            password: None::<&str>,
            event_subscriptions: Some(EventSubscription::NONE),
            broadcast_capacity: 256,
            connect_timeout: CONNECT_TIMEOUT,
            dangerous: Some(DangerousConnectConfig {
                skip_studio_version_check: true,
                skip_websocket_version_check: true,
            }),
        })
        .await
        .map_err(|error| {
            if error_chain_contains(&error, "auth") {
                StudioError::ObsAuthFailed
            } else {
                StudioError::ObsDisconnected
            }
        })?;
        let version = client
            .general()
            .version()
            .await
            .map_err(|error| StudioError::Protocol(error.to_string()))?;
        let obs_version = version.obs_version.to_string();
        if !obs_version_supported(&obs_version) {
            return Err(StudioError::ObsVersionUnsupported);
        }
        if !obs_websocket_version_supported(&version.obs_web_socket_version.to_string()) {
            return Err(StudioError::ObsVersionUnsupported);
        }
        let event_task =
            start_raw_event_task(host, port, connection_epoch, self.events.clone()).await?;
        *self.event_task.lock().await = Some(event_task);
        *self.client.lock().await = Some(Arc::new(client));
        *self.endpoint.lock().await = Some((host.to_owned(), port));
        Ok(ObsCapabilities {
            obs_version,
            web_socket_version: version.obs_web_socket_version.to_string(),
            rpc_version: version.rpc_version,
        })
    }
}

async fn open_raw_obs(
    host: &str,
    port: u16,
    event_subscriptions: u64,
) -> Result<WebSocketStream<MaybeTlsStream<TcpStream>>, StudioError> {
    let (address, _) = connect_async(format!("ws://{host}:{port}"))
        .await
        .map_err(protocol_message_error)?;
    let mut socket: WebSocketStream<MaybeTlsStream<TcpStream>> = address;
    let hello = receive_obs_json(&mut socket).await?;
    if hello.pointer("/d/authentication").is_some() {
        return Err(StudioError::ObsAuthFailed);
    }
    let rpc_version = hello
        .pointer("/d/rpcVersion")
        .and_then(Value::as_u64)
        .ok_or_else(|| StudioError::Protocol("OBS RPC version is missing".into()))?;
    socket
        .send(WsMessage::Text(
            json!({
                "op": 1,
                "d": {
                    "rpcVersion": rpc_version,
                    "eventSubscriptions": event_subscriptions
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .map_err(protocol_message_error)?;
    let identified = receive_obs_json(&mut socket).await?;
    if identified.get("op").and_then(Value::as_u64) != Some(2) {
        return Err(StudioError::Protocol(
            "OBS did not acknowledge identification".into(),
        ));
    }
    Ok(socket)
}

async fn start_raw_event_task(
    host: &str,
    port: u16,
    connection_epoch: u64,
    event_sender: broadcast::Sender<ObsEvent>,
) -> Result<tokio::task::JoinHandle<()>, StudioError> {
    let mut socket = open_raw_obs(host, port, 2047).await?;
    Ok(tokio::spawn(async move {
        while let Some(Ok(WsMessage::Text(text))) = socket.next().await {
            let Ok(message) = serde_json::from_str::<Value>(text.as_str()) else {
                continue;
            };
            if message.get("op").and_then(Value::as_u64) != Some(5) {
                continue;
            }
            if let Some(event) = map_raw_event(&message, connection_epoch) {
                let _ = event_sender.send(event);
            }
        }
        tracing::debug!(connection_epoch, "OBS WebSocket event stream ended");
        let _ = event_sender.send(ObsEvent::new(connection_epoch, ObsEventKind::Disconnected));
    }))
}

fn map_raw_event(message: &Value, connection_epoch: u64) -> Option<ObsEvent> {
    let data = message.get("d")?.get("eventData").unwrap_or(&Value::Null);
    let event = match message.pointer("/d/eventType").and_then(Value::as_str)? {
        "StreamStateChanged" => {
            let state = data
                .get("outputState")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_ascii_lowercase();
            ObsEventKind::StreamState {
                active: data
                    .get("outputActive")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                reconnecting: state.contains("reconnect"),
                state,
            }
        }
        "CurrentProgramSceneChanged" => ObsEventKind::CurrentScene {
            scene: data
                .get("sceneName")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        },
        "InputCreated" => ObsEventKind::InputChanged {
            input_name: data
                .get("inputName")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            kind: data
                .get("inputKind")
                .and_then(Value::as_str)
                .map(str::to_owned),
            file: data
                .pointer("/inputSettings/file")
                .and_then(Value::as_str)
                .map(PathBuf::from),
        },
        "InputRemoved" => ObsEventKind::InputRemoved {
            input_name: data
                .get("inputName")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        },
        "InputSettingsChanged" => ObsEventKind::InputChanged {
            input_name: data
                .get("inputName")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            kind: None,
            file: data
                .pointer("/inputSettings/file")
                .and_then(Value::as_str)
                .map(PathBuf::from),
        },
        "ExitStarted" => ObsEventKind::ExitStarted,
        "ServerStopping" => ObsEventKind::Disconnected,
        _ => return None,
    };
    Some(ObsEvent::new(connection_epoch, event))
}

async fn receive_obs_json(
    socket: &mut WebSocketStream<MaybeTlsStream<TcpStream>>,
) -> Result<Value, StudioError> {
    loop {
        let message = tokio::time::timeout(CONNECT_TIMEOUT, socket.next())
            .await
            .map_err(|_| StudioError::ObsDisconnected)?
            .ok_or(StudioError::ObsDisconnected)?
            .map_err(protocol_message_error)?;
        match message {
            WsMessage::Text(text) => {
                return serde_json::from_str(text.as_str()).map_err(protocol_message_error);
            }
            WsMessage::Close(_) => return Err(StudioError::ObsDisconnected),
            _ => {}
        }
    }
}

fn protocol_message_error(error: impl std::fmt::Display) -> StudioError {
    StudioError::Protocol(error.to_string())
}

fn protocol_error(error: obws::error::Error) -> StudioError {
    if matches!(error, obws::error::Error::Disconnected) {
        StudioError::ObsDisconnected
    } else {
        StudioError::Protocol(error.to_string())
    }
}

fn error_chain_contains(error: &dyn std::error::Error, needle: &str) -> bool {
    let mut current = Some(error);
    while let Some(source) = current {
        if source.to_string().to_ascii_lowercase().contains(needle) {
            return true;
        }
        current = source.source();
    }
    false
}

fn bounds_type_name(value: BoundsType) -> &'static str {
    match value {
        BoundsType::None => "OBS_BOUNDS_NONE",
        BoundsType::Stretch => "OBS_BOUNDS_STRETCH",
        BoundsType::ScaleInner => "OBS_BOUNDS_SCALE_INNER",
        BoundsType::ScaleOuter => "OBS_BOUNDS_SCALE_OUTER",
        BoundsType::ScaleToWidth => "OBS_BOUNDS_SCALE_TO_WIDTH",
        BoundsType::ScaleToHeight => "OBS_BOUNDS_SCALE_TO_HEIGHT",
        BoundsType::MaxOnly => "OBS_BOUNDS_MAX_ONLY",
        _ => "OBS_BOUNDS_UNKNOWN",
    }
}

fn bounds_type_from_name(value: &str) -> BoundsType {
    match value {
        "OBS_BOUNDS_STRETCH" => BoundsType::Stretch,
        "OBS_BOUNDS_SCALE_INNER" => BoundsType::ScaleInner,
        "OBS_BOUNDS_SCALE_OUTER" => BoundsType::ScaleOuter,
        "OBS_BOUNDS_SCALE_TO_WIDTH" => BoundsType::ScaleToWidth,
        "OBS_BOUNDS_SCALE_TO_HEIGHT" => BoundsType::ScaleToHeight,
        "OBS_BOUNDS_MAX_ONLY" => BoundsType::MaxOnly,
        _ => BoundsType::None,
    }
}

fn alignment_from_value(value: i32) -> Alignment {
    u8::try_from(value)
        .ok()
        .and_then(|value| Alignment::try_from(value).ok())
        .unwrap_or(Alignment::CENTER)
}

fn scene_item_transform(transform: &ObsTransform) -> SceneItemTransform {
    let bounds_type = bounds_type_from_name(&transform.bounds_type);
    let bounds_alignment = alignment_from_value(transform.bounds_alignment);
    let dimensions_allowed = bounds_type != BoundsType::None;
    SceneItemTransform {
        position: Some(Position {
            x: Some(transform.position_x),
            y: Some(transform.position_y),
        }),
        rotation: Some(transform.rotation),
        scale: Some(Scale {
            x: Some(transform.scale_x),
            y: Some(transform.scale_y),
        }),
        alignment: Some(alignment_from_value(transform.alignment)),
        bounds: Some(Bounds {
            r#type: Some(bounds_type),
            alignment: Some(bounds_alignment),
            // OBS rejects bounds dimensions when boundsType is none.
            width: dimensions_allowed
                .then_some(transform.bounds_width)
                .flatten(),
            height: dimensions_allowed
                .then_some(transform.bounds_height)
                .flatten(),
        }),
        crop: Some(Crop {
            left: Some(transform.crop_left.max(0) as u32),
            right: Some(transform.crop_right.max(0) as u32),
            top: Some(transform.crop_top.max(0) as u32),
            bottom: Some(transform.crop_bottom.max(0) as u32),
        }),
    }
}

fn obs_version_supported(version: &str) -> bool {
    let major = version
        .split('.')
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    major >= 28
}

fn obs_websocket_version_supported(version: &str) -> bool {
    let major = version
        .split('.')
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    major >= 5
}

#[cfg(test)]
mod tests {
    use axum::extract::ws::{close_code, CloseFrame, Message, WebSocket, WebSocketUpgrade};
    use axum::extract::State;
    use axum::response::Response;
    use axum::routing::any;
    use axum::Router;
    use tokio::task::JoinHandle;

    use super::*;

    #[derive(Clone, Copy)]
    enum FakeBehavior {
        Compatible { obs_version: &'static str },
        AuthenticationFailure,
        Silent,
    }

    #[derive(Clone)]
    struct FakeState {
        behavior: FakeBehavior,
        close: Arc<tokio::sync::Notify>,
    }

    struct FakeObsServer {
        port: u16,
        close: Arc<tokio::sync::Notify>,
        task: JoinHandle<()>,
    }

    impl FakeObsServer {
        async fn start(behavior: FakeBehavior) -> Self {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("bind fake OBS");
            let port = listener.local_addr().expect("fake OBS address").port();
            let close = Arc::new(tokio::sync::Notify::new());
            let app = Router::new()
                .route("/", any(fake_obs_socket))
                .with_state(FakeState {
                    behavior,
                    close: close.clone(),
                });
            let task = tokio::spawn(async move {
                axum::serve(listener, app).await.expect("serve fake OBS");
            });
            Self { port, close, task }
        }
    }

    impl Drop for FakeObsServer {
        fn drop(&mut self) {
            self.task.abort();
        }
    }

    async fn fake_obs_socket(
        websocket: WebSocketUpgrade,
        State(state): State<FakeState>,
    ) -> Response {
        websocket.on_upgrade(move |socket| fake_obs_connection(socket, state))
    }

    async fn fake_obs_connection(mut socket: WebSocket, state: FakeState) {
        let FakeState { behavior, close } = state;
        if matches!(behavior, FakeBehavior::Silent) {
            tokio::time::sleep(Duration::from_secs(6)).await;
            return;
        }

        let authentication = matches!(behavior, FakeBehavior::AuthenticationFailure);
        let hello = if authentication {
            json!({
                "op": 0,
                "d": {
                    "obsWebSocketVersion": "5.7.6",
                    "rpcVersion": 1,
                    "authentication": {
                        "challenge": "test-challenge",
                        "salt": "test-salt"
                    }
                }
            })
        } else {
            json!({
                "op": 0,
                "d": {
                    "obsWebSocketVersion": "5.7.6",
                    "rpcVersion": 1
                }
            })
        };
        if send_json(&mut socket, hello).await.is_err() {
            return;
        }
        let Some(Ok(Message::Text(_))) = socket.recv().await else {
            return;
        };
        if authentication {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let _ = socket
                .send(Message::Close(Some(CloseFrame {
                    code: close_code::POLICY,
                    reason: "authentication failed".into(),
                })))
                .await;
            tokio::time::sleep(Duration::from_millis(50)).await;
            return;
        }
        if send_json(
            &mut socket,
            json!({"op": 2, "d": {"negotiatedRpcVersion": 1}}),
        )
        .await
        .is_err()
        {
            return;
        }

        let FakeBehavior::Compatible { obs_version } = behavior else {
            return;
        };
        loop {
            let message = tokio::select! {
                _ = close.notified() => return,
                message = socket.recv() => message,
            };
            let Some(Ok(message)) = message else {
                return;
            };
            let Message::Text(text) = message else {
                continue;
            };
            let Ok(request) = serde_json::from_str::<Value>(text.as_str()) else {
                continue;
            };
            if request.get("op").and_then(Value::as_u64) != Some(6) {
                continue;
            }
            let request_id = request
                .pointer("/d/requestId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if request.pointer("/d/requestType").and_then(Value::as_str) == Some("GetVersion") {
                let response = json!({
                    "op": 7,
                    "d": {
                        "requestType": "GetVersion",
                        "requestId": request_id,
                        "requestStatus": {
                            "result": true,
                            "code": 100
                        },
                        "responseData": {
                            "obsVersion": obs_version,
                            "obsWebSocketVersion": "5.7.6",
                            "rpcVersion": 1,
                            "availableRequests": [],
                            "supportedImageFormats": [],
                            "platform": "macos",
                            "platformDescription": "fake OBS"
                        }
                    }
                });
                if send_json(&mut socket, response).await.is_err() {
                    return;
                }
            } else if request.pointer("/d/requestType").and_then(Value::as_str)
                == Some("GetCurrentProgramScene")
            {
                let response = json!({
                    "op": 7,
                    "d": {
                        "requestType": "GetCurrentProgramScene",
                        "requestId": request_id,
                        "requestStatus": {
                            "result": true,
                            "code": 100
                        },
                        "responseData": {
                            "currentProgramSceneName": "OBS 28 Scene"
                        }
                    }
                });
                if send_json(&mut socket, response).await.is_err() {
                    return;
                }
            }
        }
    }

    async fn send_json(socket: &mut WebSocket, value: Value) -> Result<(), axum::Error> {
        socket.send(Message::Text(value.to_string().into())).await
    }

    #[test]
    fn obs_28_is_the_minimum_supported_version() {
        assert!(!obs_version_supported("27.2.4"));
        assert!(obs_version_supported("28.0.0"));
        assert!(obs_version_supported("33.0.3"));
    }

    #[test]
    fn obs_websocket_5_is_required() {
        assert!(!obs_websocket_version_supported("4.9.1"));
        assert!(obs_websocket_version_supported("5.0.0"));
        assert!(obs_websocket_version_supported("5.7.6"));
    }

    #[test]
    fn transform_request_omits_dimensions_for_none_bounds() {
        let transform = ObsTransform {
            position_x: 100.0,
            position_y: 200.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation: 0.0,
            alignment: 0,
            bounds_type: "OBS_BOUNDS_NONE".into(),
            bounds_alignment: 0,
            bounds_width: Some(640.0),
            bounds_height: Some(360.0),
            crop_left: 0,
            crop_right: 0,
            crop_top: 0,
            crop_bottom: 0,
            source_width: 1920.0,
            source_height: 1080.0,
        };
        let value = serde_json::to_value(scene_item_transform(&transform)).expect("serialize");
        assert_eq!(
            value.get("boundsType").and_then(Value::as_str),
            Some("OBS_BOUNDS_NONE")
        );
        assert!(value.get("boundsWidth").is_none());
        assert!(value.get("boundsHeight").is_none());
    }

    #[test]
    fn transform_request_restores_existing_bounds_and_alignment() {
        let transform = ObsTransform {
            position_x: 300.0,
            position_y: 400.0,
            scale_x: 1.25,
            scale_y: 0.75,
            rotation: 15.0,
            alignment: i32::from(u8::from(Alignment::LEFT | Alignment::TOP)),
            bounds_type: "OBS_BOUNDS_SCALE_INNER".into(),
            bounds_alignment: i32::from(u8::from(Alignment::RIGHT | Alignment::BOTTOM)),
            bounds_width: Some(1280.0),
            bounds_height: Some(720.0),
            crop_left: 1,
            crop_right: 2,
            crop_top: 3,
            crop_bottom: 4,
            source_width: 1920.0,
            source_height: 1080.0,
        };
        let value = serde_json::to_value(scene_item_transform(&transform)).expect("serialize");
        assert_eq!(
            value.get("boundsType").and_then(Value::as_str),
            Some("OBS_BOUNDS_SCALE_INNER")
        );
        assert_eq!(
            value.get("boundsWidth").and_then(Value::as_f64),
            Some(1280.0)
        );
        assert_eq!(
            value.get("boundsHeight").and_then(Value::as_f64),
            Some(720.0)
        );
        assert_eq!(value.get("alignment").and_then(Value::as_u64), Some(5));
        assert_eq!(
            value.get("boundsAlignment").and_then(Value::as_u64),
            Some(10)
        );
    }

    #[tokio::test]
    async fn real_protocol_accepts_obs_28_handshake() {
        let server = FakeObsServer::start(FakeBehavior::Compatible {
            obs_version: "28.0.0",
        })
        .await;
        let transport = ObwsImageTransport::new();

        let capabilities = transport
            .connect_endpoint("127.0.0.1", server.port, 1)
            .await
            .expect("OBS 28 handshake");

        assert_eq!(capabilities.obs_version, "28.0.0");
        assert_eq!(capabilities.web_socket_version, "5.7.6");
        assert_eq!(capabilities.rpc_version, 1);
    }

    #[tokio::test]
    async fn real_protocol_reads_obs_28_current_scene() {
        let server = FakeObsServer::start(FakeBehavior::Compatible {
            obs_version: "28.0.0",
        })
        .await;
        let transport = ObwsImageTransport::new();
        transport
            .connect_endpoint("127.0.0.1", server.port, 1)
            .await
            .expect("OBS 28 handshake");

        assert_eq!(
            transport.current_scene().await.expect("current scene"),
            "OBS 28 Scene"
        );
    }

    #[tokio::test]
    async fn real_protocol_rejects_obs_27_after_handshake() {
        let server = FakeObsServer::start(FakeBehavior::Compatible {
            obs_version: "27.2.4",
        })
        .await;
        let transport = ObwsImageTransport::new();

        let error = transport
            .connect_endpoint("127.0.0.1", server.port, 1)
            .await
            .expect_err("OBS 27 must be rejected");

        assert!(matches!(error, StudioError::ObsVersionUnsupported));
    }

    #[tokio::test]
    async fn real_protocol_authentication_failure_is_safe_and_classified() {
        let server = FakeObsServer::start(FakeBehavior::AuthenticationFailure).await;
        let transport = ObwsImageTransport::new();

        let error = transport
            .connect_endpoint("127.0.0.1", server.port, 1)
            .await
            .expect_err("authentication must fail");

        assert!(matches!(error, StudioError::ObsAuthFailed));
        assert!(!error.safe_message().contains("test-password"));
    }

    #[tokio::test]
    async fn real_protocol_no_hello_maps_to_disconnected() {
        let server = FakeObsServer::start(FakeBehavior::Silent).await;
        let transport = ObwsImageTransport::new();

        let result = tokio::time::timeout(
            Duration::from_secs(7),
            transport.connect_endpoint("127.0.0.1", server.port, 1),
        )
        .await
        .expect("handshake timeout should be bounded");

        assert!(matches!(result, Err(StudioError::ObsDisconnected)));
    }

    #[tokio::test]
    async fn real_protocol_abrupt_close_emits_disconnected_event() {
        let server = FakeObsServer::start(FakeBehavior::Compatible {
            obs_version: "28.0.0",
        })
        .await;
        let transport = ObwsImageTransport::new();
        let (sender, mut receiver) = mpsc::channel(8);
        transport.subscribe(sender).await.expect("subscribe");
        transport
            .connect_endpoint("127.0.0.1", server.port, 7)
            .await
            .expect("connect");
        server.close.notify_waiters();

        let event = tokio::time::timeout(Duration::from_secs(4), receiver.recv())
            .await
            .expect("disconnect event timeout")
            .expect("disconnect event");

        assert_eq!(event.connection_epoch, 7);
        assert!(matches!(event.event, ObsEventKind::Disconnected));
    }
}
