#[cfg(test)]
use std::collections::HashMap;
#[cfg(test)]
use std::sync::Arc;

use async_trait::async_trait;
#[cfg(test)]
use serde_json::json;
use serde_json::Value;
#[cfg(test)]
use tokio::sync::Mutex;

use super::adapter::required_video_requests;
use crate::studio::error::StudioError;
use crate::studio::types::{CanvasSize, ObsTransform};

#[derive(Debug, Clone, PartialEq)]
pub struct VideoCapabilities {
    pub obs_version: String,
    pub available_requests: Vec<String>,
    pub input_kinds: Vec<String>,
    pub supported_image_formats: Vec<String>,
}

impl VideoCapabilities {
    pub fn supports_video(&self) -> Result<(), &'static str> {
        let major = self
            .obs_version
            .split('.')
            .next()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0);
        if !matches!(major, 31 | 33) {
            return Err("VIDEO_OBS_VERSION_UNSUPPORTED");
        }
        if !required_video_requests().iter().all(|required| {
            self.available_requests
                .iter()
                .any(|value| value == required)
        }) {
            return Err("VIDEO_REQUESTS_MISSING");
        }
        let jpeg = self
            .supported_image_formats
            .iter()
            .any(|format| format.eq_ignore_ascii_case("jpeg"));
        if !jpeg {
            return Err("VIDEO_JPEG_UNSUPPORTED");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureTargetItem {
    pub label: String,
    pub value: Value,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedVideoInput {
    pub input_uuid: String,
    pub input_name: String,
    pub scene_uuid: String,
    pub scene_item_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoInputInfo {
    pub uuid: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoSceneInfo {
    pub uuid: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoSceneItem {
    pub item_id: i64,
    pub index: i64,
    pub source_uuid: String,
    pub source_name: String,
    pub source_type: String,
    pub input_kind: Option<String>,
    pub enabled: bool,
    pub is_group: bool,
}

#[async_trait]
pub trait ObsVideoTransport: Send + Sync {
    async fn video_capabilities(&self) -> Result<VideoCapabilities, StudioError>;
    async fn video_canvas_size(&self) -> Result<CanvasSize, StudioError>;
    async fn video_input_default_settings(&self, kind: &str) -> Result<Value, StudioError>;
    async fn video_list_inputs(&self) -> Result<Vec<VideoInputInfo>, StudioError>;
    async fn video_list_scenes(&self) -> Result<Vec<VideoSceneInfo>, StudioError>;
    async fn video_scene(&self, uuid: &str) -> Result<Option<VideoSceneInfo>, StudioError>;
    async fn video_current_scene(&self) -> Result<VideoSceneInfo, StudioError>;
    async fn video_set_current_scene(&self, uuid: &str) -> Result<(), StudioError>;
    async fn video_create_scene(&self, name: &str) -> Result<VideoSceneInfo, StudioError>;
    async fn video_remove_scene(&self, uuid: &str) -> Result<(), StudioError>;
    async fn video_create_input(
        &self,
        staging_scene_uuid: &str,
        name: &str,
        kind: &str,
        settings: Value,
    ) -> Result<CreatedVideoInput, StudioError>;
    async fn video_input(&self, uuid: &str) -> Result<Option<VideoInputInfo>, StudioError>;
    async fn video_input_settings(&self, uuid: &str) -> Result<Value, StudioError>;
    async fn video_set_input_settings(
        &self,
        uuid: &str,
        settings: Value,
    ) -> Result<(), StudioError>;
    async fn video_target_items(
        &self,
        input_uuid: &str,
        property: &str,
    ) -> Result<Vec<CaptureTargetItem>, StudioError>;
    async fn video_remove_input(&self, uuid: &str) -> Result<(), StudioError>;
    async fn video_create_scene_item(
        &self,
        scene_uuid: &str,
        source_uuid: &str,
        enabled: bool,
    ) -> Result<i64, StudioError>;
    async fn video_remove_scene_item(
        &self,
        scene_uuid: &str,
        item_id: i64,
    ) -> Result<(), StudioError>;
    async fn video_set_scene_item_index(
        &self,
        scene_uuid: &str,
        item_id: i64,
        index: i64,
    ) -> Result<(), StudioError>;
    async fn video_scene_items(&self, scene_uuid: &str)
        -> Result<Vec<VideoSceneItem>, StudioError>;
    async fn video_group_items(&self, group_name: &str)
        -> Result<Vec<VideoSceneItem>, StudioError>;
    async fn video_scene_item_transform(
        &self,
        scene_uuid: &str,
        item_id: i64,
    ) -> Result<ObsTransform, StudioError>;
    async fn video_set_scene_item_transform(
        &self,
        scene_uuid: &str,
        item_id: i64,
        transform: &ObsTransform,
    ) -> Result<(), StudioError>;
    async fn video_input_mute(&self, input_uuid: &str) -> Result<bool, StudioError>;
    async fn video_set_input_mute(&self, input_uuid: &str, muted: bool) -> Result<(), StudioError>;
    async fn video_screenshot_data_url(&self, source_uuid: &str) -> Result<String, StudioError>;
}

#[derive(Default)]
pub struct UnsupportedVideoTransport;

#[async_trait]
impl ObsVideoTransport for UnsupportedVideoTransport {
    async fn video_capabilities(&self) -> Result<VideoCapabilities, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_canvas_size(&self) -> Result<CanvasSize, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_input_default_settings(&self, _kind: &str) -> Result<Value, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_list_inputs(&self) -> Result<Vec<VideoInputInfo>, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_list_scenes(&self) -> Result<Vec<VideoSceneInfo>, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_scene(&self, _uuid: &str) -> Result<Option<VideoSceneInfo>, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_current_scene(&self) -> Result<VideoSceneInfo, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_set_current_scene(&self, _uuid: &str) -> Result<(), StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_create_scene(&self, _name: &str) -> Result<VideoSceneInfo, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_remove_scene(&self, _uuid: &str) -> Result<(), StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_create_input(
        &self,
        _staging_scene_uuid: &str,
        _name: &str,
        _kind: &str,
        _settings: Value,
    ) -> Result<CreatedVideoInput, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_input(&self, _uuid: &str) -> Result<Option<VideoInputInfo>, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_input_settings(&self, _uuid: &str) -> Result<Value, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_set_input_settings(
        &self,
        _uuid: &str,
        _settings: Value,
    ) -> Result<(), StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_target_items(
        &self,
        _input_uuid: &str,
        _property: &str,
    ) -> Result<Vec<CaptureTargetItem>, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_remove_input(&self, _uuid: &str) -> Result<(), StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_create_scene_item(
        &self,
        _scene_uuid: &str,
        _source_uuid: &str,
        _enabled: bool,
    ) -> Result<i64, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_remove_scene_item(
        &self,
        _scene_uuid: &str,
        _item_id: i64,
    ) -> Result<(), StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_set_scene_item_index(
        &self,
        _scene_uuid: &str,
        _item_id: i64,
        _index: i64,
    ) -> Result<(), StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_scene_items(
        &self,
        _scene_uuid: &str,
    ) -> Result<Vec<VideoSceneItem>, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_group_items(
        &self,
        _group_name: &str,
    ) -> Result<Vec<VideoSceneItem>, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_scene_item_transform(
        &self,
        _scene_uuid: &str,
        _item_id: i64,
    ) -> Result<ObsTransform, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_set_scene_item_transform(
        &self,
        _scene_uuid: &str,
        _item_id: i64,
        _transform: &ObsTransform,
    ) -> Result<(), StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_input_mute(&self, _input_uuid: &str) -> Result<bool, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_set_input_mute(
        &self,
        _input_uuid: &str,
        _muted: bool,
    ) -> Result<(), StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }

    async fn video_screenshot_data_url(&self, _source_uuid: &str) -> Result<String, StudioError> {
        Err(StudioError::Video("VIDEO_UNSUPPORTED"))
    }
}

#[cfg(test)]
#[derive(Default)]
pub struct MockVideoTransport {
    state: Mutex<MockVideoState>,
}

#[cfg(test)]
#[derive(Default)]
struct MockVideoState {
    obs_version: String,
    input_kinds: Vec<String>,
    supported_image_formats: Vec<String>,
    scenes: HashMap<String, VideoSceneInfo>,
    current_scene: String,
    inputs: HashMap<String, VideoInputInfo>,
    settings: HashMap<String, Value>,
    targets: HashMap<(String, String), Vec<CaptureTargetItem>>,
    scene_items: HashMap<String, Vec<VideoSceneItem>>,
    transforms: HashMap<(String, i64), ObsTransform>,
    muted: HashMap<String, bool>,
    next_id: i64,
    screenshot_data_url: String,
    screenshot_error: Option<&'static str>,
    input_error: Option<&'static str>,
    input_settings_error: Option<&'static str>,
    ignored_input_settings_writes: usize,
    remove_input_error: Option<&'static str>,
    remove_scene_error: Option<&'static str>,
    request_count: usize,
}

#[cfg(test)]
#[allow(dead_code)]
impl MockVideoTransport {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(MockVideoState {
                obs_version: "33.0.3".into(),
                input_kinds: vec![
                    "macos-avcapture".into(),
                    "screen_capture".into(),
                    "coreaudio_input_capture".into(),
                    "dshow_input".into(),
                    "monitor_capture".into(),
                    "window_capture".into(),
                    "game_capture".into(),
                    "wasapi_input_capture".into(),
                    "image_source".into(),
                    "browser_source".into(),
                ],
                supported_image_formats: vec!["jpeg".into()],
                scenes: HashMap::from([
                    (
                        "scene-user".into(),
                        VideoSceneInfo {
                            uuid: "scene-user".into(),
                            name: "User Scene".into(),
                        },
                    ),
                    (
                        "scene-alt".into(),
                        VideoSceneInfo {
                            uuid: "scene-alt".into(),
                            name: "Alternate Scene".into(),
                        },
                    ),
                ]),
                current_scene: "scene-user".into(),
                next_id: 1,
                screenshot_data_url: test_screenshot_data_url([64, 128, 192]),
                ..MockVideoState::default()
            }),
        })
    }

    pub async fn set_supported_image_formats(&self, formats: Vec<String>) {
        self.state.lock().await.supported_image_formats = formats;
    }

    pub async fn set_obs_version(&self, version: &str) {
        self.state.lock().await.obs_version = version.into();
    }

    pub async fn set_input_kinds(&self, kinds: Vec<String>) {
        self.state.lock().await.input_kinds = kinds;
    }

    pub async fn set_targets(
        &self,
        input_uuid: &str,
        property: &str,
        targets: Vec<CaptureTargetItem>,
    ) {
        self.state
            .lock()
            .await
            .targets
            .insert((input_uuid.into(), property.into()), targets);
    }

    pub async fn set_screenshot_data_url(&self, data_url: String) {
        self.state.lock().await.screenshot_data_url = data_url;
    }

    pub async fn set_screenshot_error(&self, code: Option<&'static str>) {
        self.state.lock().await.screenshot_error = code;
    }

    pub async fn add_existing_input(&self, uuid: &str, name: &str, kind: &str, settings: Value) {
        let mut state = self.state.lock().await;
        state.inputs.insert(
            uuid.into(),
            VideoInputInfo {
                uuid: uuid.into(),
                name: name.into(),
                kind: kind.into(),
            },
        );
        state.settings.insert(uuid.into(), settings);
    }

    pub async fn add_existing_scene(&self, uuid: &str, name: &str) {
        self.state.lock().await.scenes.insert(
            uuid.into(),
            VideoSceneInfo {
                uuid: uuid.into(),
                name: name.into(),
            },
        );
    }

    pub async fn add_existing_scene_item(&self, scene_uuid: &str, item: VideoSceneItem) {
        self.state
            .lock()
            .await
            .scene_items
            .entry(scene_uuid.into())
            .or_default()
            .push(item);
    }

    pub async fn remove_existing_input(&self, uuid: &str) {
        let mut state = self.state.lock().await;
        state.inputs.remove(uuid);
        state.settings.remove(uuid);
        for items in state.scene_items.values_mut() {
            items.retain(|item| item.source_uuid != uuid);
        }
    }

    pub async fn remove_existing_scene_item(&self, scene_uuid: &str, source_uuid: &str) -> bool {
        let mut state = self.state.lock().await;
        let Some(items) = state.scene_items.get_mut(scene_uuid) else {
            return false;
        };
        let before = items.len();
        items.retain(|item| item.source_uuid != source_uuid);
        items.len() != before
    }

    pub async fn set_existing_input_kind(&self, uuid: &str, kind: &str) {
        if let Some(input) = self.state.lock().await.inputs.get_mut(uuid) {
            input.kind = kind.into();
        }
    }

    pub async fn set_input_error(&self, code: Option<&'static str>) {
        self.state.lock().await.input_error = code;
    }

    pub async fn set_input_settings_error(&self, code: Option<&'static str>) {
        self.state.lock().await.input_settings_error = code;
    }

    pub async fn ignore_next_input_settings_writes(&self, count: usize) {
        self.state.lock().await.ignored_input_settings_writes = count;
    }

    pub async fn set_remove_input_error(&self, code: Option<&'static str>) {
        self.state.lock().await.remove_input_error = code;
    }

    pub async fn set_remove_scene_error(&self, code: Option<&'static str>) {
        self.state.lock().await.remove_scene_error = code;
    }

    pub async fn input_exists(&self, uuid: &str) -> bool {
        self.state.lock().await.inputs.contains_key(uuid)
    }

    pub async fn scene_exists(&self, uuid: &str) -> bool {
        self.state.lock().await.scenes.contains_key(uuid)
    }

    pub async fn current_scene(&self) -> String {
        self.state.lock().await.current_scene.clone()
    }

    pub async fn request_count(&self) -> usize {
        self.state.lock().await.request_count
    }

    pub async fn reset_request_count(&self) {
        self.state.lock().await.request_count = 0;
    }
}

#[cfg(test)]
pub(crate) fn test_screenshot_data_url(color: [u8; 3]) -> String {
    use base64::Engine;
    use image::{ImageFormat, Rgb, RgbImage};
    use std::io::Cursor;

    let image = RgbImage::from_pixel(64, 36, Rgb(color));
    let mut jpeg = Cursor::new(Vec::new());
    image
        .write_to(&mut jpeg, ImageFormat::Jpeg)
        .expect("encode test JPEG");
    format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(jpeg.into_inner())
    )
}

#[cfg(test)]
#[async_trait]
impl ObsVideoTransport for MockVideoTransport {
    async fn video_capabilities(&self) -> Result<VideoCapabilities, StudioError> {
        self.state.lock().await.request_count += 1;
        let state = self.state.lock().await;
        Ok(VideoCapabilities {
            obs_version: state.obs_version.clone(),
            available_requests: required_video_requests()
                .iter()
                .map(|value| (*value).to_string())
                .collect(),
            input_kinds: state.input_kinds.clone(),
            supported_image_formats: state.supported_image_formats.clone(),
        })
    }

    async fn video_canvas_size(&self) -> Result<CanvasSize, StudioError> {
        self.state.lock().await.request_count += 1;
        Ok(CanvasSize {
            width: 1920,
            height: 1080,
        })
    }

    async fn video_input_default_settings(&self, _kind: &str) -> Result<Value, StudioError> {
        self.state.lock().await.request_count += 1;
        Ok(json!({}))
    }

    async fn video_list_inputs(&self) -> Result<Vec<VideoInputInfo>, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        let mut inputs = state.inputs.values().cloned().collect::<Vec<_>>();
        inputs.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(inputs)
    }

    async fn video_list_scenes(&self) -> Result<Vec<VideoSceneInfo>, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        let mut scenes = state.scenes.values().cloned().collect::<Vec<_>>();
        scenes.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(scenes)
    }

    async fn video_scene(&self, uuid: &str) -> Result<Option<VideoSceneInfo>, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        Ok(state.scenes.get(uuid).cloned())
    }

    async fn video_current_scene(&self) -> Result<VideoSceneInfo, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        state
            .scenes
            .get(&state.current_scene)
            .cloned()
            .ok_or(StudioError::Video("SCENE_MISSING"))
    }

    async fn video_set_current_scene(&self, uuid: &str) -> Result<(), StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        if !state.scenes.contains_key(uuid) {
            return Err(StudioError::Video("SCENE_MISSING"));
        }
        state.current_scene = uuid.into();
        Ok(())
    }

    async fn video_create_scene(&self, name: &str) -> Result<VideoSceneInfo, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        let uuid = uuid::Uuid::new_v4().to_string();
        state.next_id += 1;
        let scene = VideoSceneInfo {
            uuid: uuid.clone(),
            name: name.into(),
        };
        state.scenes.insert(uuid, scene.clone());
        Ok(scene)
    }

    async fn video_remove_scene(&self, uuid: &str) -> Result<(), StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        if let Some(code) = state.remove_scene_error {
            return Err(StudioError::Video(code));
        }
        state.scenes.remove(uuid);
        state.scene_items.remove(uuid);
        Ok(())
    }

    async fn video_create_input(
        &self,
        staging_scene_uuid: &str,
        name: &str,
        kind: &str,
        settings: Value,
    ) -> Result<CreatedVideoInput, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        if !state.scenes.contains_key(staging_scene_uuid) {
            return Err(StudioError::Video("SCENE_MISSING"));
        }
        let uuid = uuid::Uuid::new_v4().to_string();
        let item_id = state.next_id;
        state.next_id += 1;
        state.inputs.insert(
            uuid.clone(),
            VideoInputInfo {
                uuid: uuid.clone(),
                name: name.into(),
                kind: kind.into(),
            },
        );
        state.settings.insert(uuid.clone(), settings);
        state
            .scene_items
            .entry(staging_scene_uuid.into())
            .or_default()
            .push(VideoSceneItem {
                item_id,
                index: 0,
                source_uuid: uuid.clone(),
                source_name: name.into(),
                source_type: kind.into(),
                input_kind: Some(kind.into()),
                enabled: true,
                is_group: false,
            });
        Ok(CreatedVideoInput {
            input_uuid: uuid,
            input_name: name.into(),
            scene_uuid: staging_scene_uuid.into(),
            scene_item_id: item_id,
        })
    }

    async fn video_input(&self, uuid: &str) -> Result<Option<VideoInputInfo>, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        if let Some(code) = state.input_error {
            return Err(StudioError::Video(code));
        }
        Ok(state.inputs.get(uuid).cloned())
    }

    async fn video_input_settings(&self, uuid: &str) -> Result<Value, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        state
            .settings
            .get(uuid)
            .cloned()
            .ok_or(StudioError::Video("SOURCE_MISSING"))
    }

    async fn video_set_input_settings(
        &self,
        uuid: &str,
        settings: Value,
    ) -> Result<(), StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        if let Some(code) = state.input_settings_error {
            return Err(StudioError::Video(code));
        }
        if state.ignored_input_settings_writes > 0 {
            state.ignored_input_settings_writes -= 1;
            return Ok(());
        }
        let current = state
            .settings
            .get_mut(uuid)
            .ok_or(StudioError::Video("SOURCE_MISSING"))?;
        overlay_json(current, &settings);
        Ok(())
    }

    async fn video_target_items(
        &self,
        input_uuid: &str,
        property: &str,
    ) -> Result<Vec<CaptureTargetItem>, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        Ok(state
            .targets
            .get(&(input_uuid.into(), property.into()))
            .cloned()
            .unwrap_or_default())
    }

    async fn video_remove_input(&self, uuid: &str) -> Result<(), StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        if let Some(code) = state.remove_input_error {
            return Err(StudioError::Video(code));
        }
        state.inputs.remove(uuid);
        state.settings.remove(uuid);
        for items in state.scene_items.values_mut() {
            items.retain(|item| item.source_uuid != uuid);
        }
        Ok(())
    }

    async fn video_create_scene_item(
        &self,
        scene_uuid: &str,
        source_uuid: &str,
        enabled: bool,
    ) -> Result<i64, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        if !state.scenes.contains_key(scene_uuid) {
            return Err(StudioError::Video("SCENE_MISSING"));
        }
        let input = state
            .inputs
            .get(source_uuid)
            .cloned()
            .or_else(|| {
                state.scenes.get(source_uuid).map(|scene| VideoInputInfo {
                    uuid: scene.uuid.clone(),
                    name: scene.name.clone(),
                    kind: "scene".into(),
                })
            })
            .ok_or(StudioError::Video("SOURCE_MISSING"))?;
        let item_id = state.next_id;
        state.next_id += 1;
        state
            .scene_items
            .entry(scene_uuid.into())
            .or_default()
            .push(VideoSceneItem {
                item_id,
                index: 0,
                source_uuid: source_uuid.into(),
                source_name: input.name,
                source_type: if input.kind == "scene" {
                    "OBS_SOURCE_TYPE_SCENE".into()
                } else {
                    input.kind.clone()
                },
                input_kind: (input.kind != "scene").then_some(input.kind),
                enabled,
                is_group: false,
            });
        Ok(item_id)
    }

    async fn video_remove_scene_item(
        &self,
        scene_uuid: &str,
        item_id: i64,
    ) -> Result<(), StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        if let Some(items) = state.scene_items.get_mut(scene_uuid) {
            items.retain(|item| item.item_id != item_id);
        }
        Ok(())
    }

    async fn video_set_scene_item_index(
        &self,
        scene_uuid: &str,
        item_id: i64,
        index: i64,
    ) -> Result<(), StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        if let Some(items) = state.scene_items.get_mut(scene_uuid) {
            if let Some(item) = items.iter_mut().find(|item| item.item_id == item_id) {
                item.index = index;
            }
        }
        Ok(())
    }

    async fn video_scene_items(
        &self,
        scene_uuid: &str,
    ) -> Result<Vec<VideoSceneItem>, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        Ok(state
            .scene_items
            .get(scene_uuid)
            .cloned()
            .unwrap_or_default())
    }

    async fn video_group_items(
        &self,
        group_name: &str,
    ) -> Result<Vec<VideoSceneItem>, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        Ok(state
            .scene_items
            .get(group_name)
            .cloned()
            .unwrap_or_default())
    }

    async fn video_scene_item_transform(
        &self,
        scene_uuid: &str,
        item_id: i64,
    ) -> Result<ObsTransform, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        Ok(state
            .transforms
            .get(&(scene_uuid.into(), item_id))
            .cloned()
            .unwrap_or_else(default_transform))
    }

    async fn video_set_scene_item_transform(
        &self,
        scene_uuid: &str,
        item_id: i64,
        transform: &ObsTransform,
    ) -> Result<(), StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        state
            .transforms
            .insert((scene_uuid.into(), item_id), transform.clone());
        Ok(())
    }

    async fn video_input_mute(&self, input_uuid: &str) -> Result<bool, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        Ok(*state.muted.get(input_uuid).unwrap_or(&false))
    }

    async fn video_set_input_mute(&self, input_uuid: &str, muted: bool) -> Result<(), StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        state.muted.insert(input_uuid.into(), muted);
        Ok(())
    }

    async fn video_screenshot_data_url(&self, _source_uuid: &str) -> Result<String, StudioError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;
        if let Some(code) = state.screenshot_error {
            return Err(StudioError::Video(code));
        }
        Ok(state.screenshot_data_url.clone())
    }
}

#[cfg(test)]
fn overlay_json(base: &mut Value, overlay: &Value) {
    match base {
        Value::Object(base) => {
            if let Some(overlay) = overlay.as_object() {
                for (key, value) in overlay {
                    base.insert(key.clone(), value.clone());
                }
            }
        }
        _ => *base = overlay.clone(),
    }
}

#[cfg(test)]
pub fn default_transform() -> ObsTransform {
    ObsTransform {
        position_x: 0.0,
        position_y: 0.0,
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_creates_uuid_sources_and_scene_items() {
        let transport = MockVideoTransport::new();
        let staging = transport.video_create_scene("Stage").await.unwrap();
        let created = transport
            .video_create_input(&staging.uuid, "Camera", "macos-avcapture", json!({}))
            .await
            .unwrap();
        assert_eq!(
            transport
                .video_input(&created.input_uuid)
                .await
                .unwrap()
                .unwrap()
                .kind,
            "macos-avcapture"
        );
        let wrapper = transport.video_create_scene("Wrapper").await.unwrap();
        transport
            .video_create_scene_item(&wrapper.uuid, &created.input_uuid, true)
            .await
            .unwrap();
        assert_eq!(
            transport
                .video_scene_items(&wrapper.uuid)
                .await
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn capability_gate_requires_supported_obs_and_jpeg() {
        let mut capabilities = VideoCapabilities {
            obs_version: "33.0.3".into(),
            available_requests: required_video_requests()
                .iter()
                .map(|value| (*value).into())
                .collect(),
            input_kinds: vec!["macos-avcapture".into()],
            supported_image_formats: vec!["jpeg".into()],
        };
        assert!(capabilities.supports_video().is_ok());
        capabilities.supported_image_formats.clear();
        assert_eq!(
            capabilities.supports_video().unwrap_err(),
            "VIDEO_JPEG_UNSUPPORTED"
        );
    }
}
