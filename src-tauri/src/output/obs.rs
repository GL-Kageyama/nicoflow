use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use obws::requests::inputs::{Create, InputId, SetSettings};
use obws::requests::scene_items::{
    CreateSceneItem, Position, Scale, SceneItemTransform, SetEnabled, SetIndex, SetTransform,
};
use obws::requests::scenes::SceneId;
use obws::requests::sources::SourceId;
use obws::requests::EventSubscription;
use obws::Client;
use serde_json::{json, Value};
use tokio::sync::Mutex;

use crate::config::ObsConfig;

use super::{EnsureResult, Output, OutputError};

const BROWSER_SOURCE_KIND: &str = "browser_source";
const OBS_HOST: &str = "127.0.0.1";
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

#[derive(Clone, PartialEq, Eq)]
pub struct ObsCredentials {
    pub port: u16,
    pub password: Option<String>,
}

impl std::fmt::Debug for ObsCredentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ObsCredentials")
            .field("port", &self.port)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

#[derive(serde::Deserialize)]
struct WebsocketConfig {
    #[serde(default)]
    server_enabled: bool,
    #[serde(default = "default_obs_port")]
    server_port: u16,
    server_password: Option<String>,
    #[serde(default = "default_true")]
    auth_required: bool,
}

fn default_obs_port() -> u16 {
    4455
}

fn default_true() -> bool {
    true
}

pub fn config_path() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home).join(
                "Library/Application Support/obs-studio/plugin_config/obs-websocket/config.json",
            )
        })
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|appdata| {
            PathBuf::from(appdata).join("obs-studio/plugin_config/obs-websocket/config.json")
        })
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home).join(".config/obs-studio/plugin_config/obs-websocket/config.json")
        })
    }
}

pub fn detect_credentials() -> Result<ObsCredentials, OutputError> {
    let path = config_path()
        .ok_or_else(|| OutputError::Config("OBS websocket 設定の場所を特定できません".into()))?;
    detect_credentials_from(&path)
}

pub fn detect_credentials_from(path: &Path) -> Result<ObsCredentials, OutputError> {
    let bytes = std::fs::read(path).map_err(|error| {
        OutputError::Config(format!(
            "{} を読み込めません: {error}",
            path.to_string_lossy()
        ))
    })?;
    let raw: WebsocketConfig = serde_json::from_slice(&bytes).map_err(|error| {
        OutputError::Config(format!(
            "{} の JSON が不正です: {error}",
            path.to_string_lossy()
        ))
    })?;
    if !raw.server_enabled {
        return Err(OutputError::Config(
            "OBS の websocket サーバが無効です".into(),
        ));
    }
    if raw.server_port == 0 {
        return Err(OutputError::Config(
            "OBS websocket のポートが不正です".into(),
        ));
    }
    let password = if raw.auth_required {
        let password = raw
            .server_password
            .filter(|password| !password.is_empty())
            .ok_or_else(|| {
                OutputError::Config(
                    "OBS websocket の認証が有効ですが、パスワードがありません".into(),
                )
            })?;
        Some(password)
    } else {
        None
    };
    Ok(ObsCredentials {
        port: raw.server_port,
        password,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneItemLocation {
    pub item_id: i64,
    pub index: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneItemGeometry {
    pub x: f32,
    pub y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
}

#[async_trait]
pub trait ObsTransport: Send + Sync {
    async fn prepare(&self) -> Result<(), OutputError>;
    async fn current_scene(&self) -> Result<String, OutputError>;
    async fn canvas_size(&self) -> Result<(u32, u32), OutputError>;
    async fn browser_source_names(&self) -> Result<Vec<String>, OutputError>;
    async fn source_url(&self, source: &str) -> Result<String, OutputError>;
    async fn create_source(
        &self,
        scene: &str,
        source: &str,
        url: &str,
        width: u32,
        height: u32,
    ) -> Result<i64, OutputError>;
    async fn set_source_url(&self, source: &str, url: &str) -> Result<(), OutputError>;
    async fn find_scene_item(
        &self,
        scene: &str,
        source: &str,
    ) -> Result<Option<SceneItemLocation>, OutputError>;
    async fn create_scene_item(&self, scene: &str, source: &str) -> Result<i64, OutputError>;
    async fn scene_item_count(&self, scene: &str) -> Result<usize, OutputError>;
    async fn scene_item_geometry(
        &self,
        scene: &str,
        item_id: i64,
    ) -> Result<SceneItemGeometry, OutputError>;
    async fn scene_item_enabled(&self, scene: &str, item_id: i64) -> Result<bool, OutputError>;
    async fn set_scene_item_index(
        &self,
        scene: &str,
        item_id: i64,
        index: u32,
    ) -> Result<(), OutputError>;
    async fn set_scene_item_geometry(&self, scene: &str, item_id: i64) -> Result<(), OutputError>;
    async fn set_scene_item_enabled(
        &self,
        scene: &str,
        item_id: i64,
        enabled: bool,
    ) -> Result<(), OutputError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObsState {
    Disconnected { attempt: u32 },
    Authenticated,
    Ready { scene: String, item_id: i64 },
    Failed { reason: String },
}

pub struct ObsOutput {
    cfg: ObsConfig,
    url: Mutex<String>,
    state: Mutex<ObsState>,
    transport: Arc<dyn ObsTransport>,
}

impl ObsOutput {
    pub fn new(cfg: ObsConfig, url: String, transport: Arc<dyn ObsTransport>) -> Self {
        Self {
            cfg,
            url: Mutex::new(url),
            state: Mutex::new(ObsState::Disconnected { attempt: 0 }),
            transport,
        }
    }

    pub async fn state(&self) -> ObsState {
        self.state.lock().await.clone()
    }

    pub async fn source_name(&self) -> String {
        self.cfg.source_name.clone()
    }

    pub async fn set_url(&self, url: String) {
        *self.url.lock().await = url;
    }

    pub async fn ensure_inner(&self) -> Result<EnsureResult, OutputError> {
        let target_url = self.url.lock().await.clone();
        self.transport.prepare().await?;
        {
            let mut state = self.state.lock().await;
            *state = ObsState::Authenticated;
        }

        let scene = self.transport.current_scene().await?;
        let (width, height) = self.transport.canvas_size().await?;
        let source_name = self.cfg.source_name.clone();
        let existing = self.transport.browser_source_names().await?;

        let mut created = false;
        let mut url_updated = false;
        if existing.iter().any(|name| name == &source_name) {
            let current_url = self.transport.source_url(&source_name).await?;
            if current_url != target_url {
                self.transport
                    .set_source_url(&source_name, &target_url)
                    .await?;
                url_updated = true;
            }
        } else {
            self.transport
                .create_source(&scene, &source_name, &target_url, width, height)
                .await?;
            created = true;
        }

        let mut item = self.transport.find_scene_item(&scene, &source_name).await?;
        if item.is_none() {
            self.transport
                .create_scene_item(&scene, &source_name)
                .await?;
            item = self.transport.find_scene_item(&scene, &source_name).await?;
        }
        let item = item.ok_or_else(|| {
            OutputError::Protocol(format!(
                "{scene} に {source_name} のシーンアイテムを作成できませんでした"
            ))
        })?;

        let scene_item_count = self.transport.scene_item_count(&scene).await?;
        let top_index = top_scene_item_index(scene_item_count).ok_or_else(|| {
            OutputError::Protocol(format!("{scene} にシーンアイテムがありません"))
        })?;
        if item.index != top_index {
            self.transport
                .set_scene_item_index(&scene, item.item_id, top_index)
                .await?;
        }

        let geometry = self
            .transport
            .scene_item_geometry(&scene, item.item_id)
            .await?;
        if geometry.x.abs() > f32::EPSILON
            || geometry.y.abs() > f32::EPSILON
            || (geometry.scale_x - 1.0).abs() > f32::EPSILON
            || (geometry.scale_y - 1.0).abs() > f32::EPSILON
        {
            self.transport
                .set_scene_item_geometry(&scene, item.item_id)
                .await?;
        }

        if !self
            .transport
            .scene_item_enabled(&scene, item.item_id)
            .await?
        {
            self.transport
                .set_scene_item_enabled(&scene, item.item_id, true)
                .await?;
        }

        {
            let mut state = self.state.lock().await;
            *state = ObsState::Ready {
                scene: scene.clone(),
                item_id: item.item_id,
            };
        }

        let message = if created {
            format!("{source_name} を OBS に追加しました。")
        } else if url_updated {
            format!("{source_name} の接続先を更新しました。")
        } else {
            format!("{source_name} は OBS に設定済みです。")
        };
        Ok(EnsureResult {
            state: "ready".into(),
            source_name,
            scene,
            message,
        })
    }

    pub fn autodetect(cfg: ObsConfig, url: String) -> Self {
        Self::new(cfg, url, Arc::new(ObwsTransport::auto()))
    }
}

#[async_trait]
impl Output for ObsOutput {
    async fn ensure(&self) -> Result<EnsureResult, OutputError> {
        match self.ensure_inner().await {
            Ok(result) => Ok(result),
            Err(error) => {
                let mut state = self.state.lock().await;
                *state = ObsState::Failed {
                    reason: error.reason(),
                };
                Err(error)
            }
        }
    }

    async fn set_visible(&self, on: bool) -> Result<(), OutputError> {
        let state = self.state().await;
        let ObsState::Ready { scene, item_id } = state else {
            return Err(OutputError::Unavailable(
                "OBS ソースが Ready ではありません".into(),
            ));
        };
        if self.transport.scene_item_enabled(&scene, item_id).await? != on {
            self.transport
                .set_scene_item_enabled(&scene, item_id, on)
                .await?;
        }
        Ok(())
    }

    async fn refresh(&self) -> Result<(), OutputError> {
        self.ensure().await.map(|_| ())
    }
}

pub struct ObwsTransport {
    credentials: Option<ObsCredentials>,
    client: Mutex<Option<Client>>,
}

impl ObwsTransport {
    pub fn new(port: u16, password: Option<String>) -> Self {
        Self {
            credentials: Some(ObsCredentials { port, password }),
            client: Mutex::new(None),
        }
    }

    pub fn auto() -> Self {
        Self {
            credentials: None,
            client: Mutex::new(None),
        }
    }
}

#[async_trait]
impl ObsTransport for ObwsTransport {
    async fn prepare(&self) -> Result<(), OutputError> {
        let mut guard = self.client.lock().await;
        if let Some(client) = guard.as_ref() {
            if client.general().version().await.is_ok() {
                return Ok(());
            }
        }
        *guard = None;
        let credentials = match self.credentials.clone() {
            Some(credentials) => credentials,
            None => detect_credentials()?,
        };
        let client = Client::connect_with_config(obws::client::ConnectConfig {
            host: OBS_HOST,
            port: credentials.port,
            password: credentials.password,
            event_subscriptions: Some(EventSubscription::NONE),
            broadcast_capacity: 16,
            connect_timeout: CONNECT_TIMEOUT,
            dangerous: None,
        })
        .await
        .map_err(|error| OutputError::Connection(error.to_string()))?;
        *guard = Some(client);
        Ok(())
    }

    async fn current_scene(&self) -> Result<String, OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        let scene = client
            .scenes()
            .current_program_scene()
            .await
            .map_err(protocol_error)?;
        if scene.id.name.is_empty() {
            Err(OutputError::Protocol(
                "現在のシーン名を取得できません".into(),
            ))
        } else {
            Ok(scene.id.name)
        }
    }

    async fn canvas_size(&self) -> Result<(u32, u32), OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        let video = client
            .config()
            .video_settings()
            .await
            .map_err(protocol_error)?;
        Ok((video.base_width, video.base_height))
    }

    async fn browser_source_names(&self) -> Result<Vec<String>, OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        let inputs = client
            .inputs()
            .list(Some(BROWSER_SOURCE_KIND))
            .await
            .map_err(protocol_error)?;
        Ok(inputs
            .into_iter()
            .map(|input| input.id.name)
            .filter(|name| !name.is_empty())
            .collect())
    }

    async fn source_url(&self, source: &str) -> Result<String, OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        let response = client
            .inputs()
            .settings::<Value>(InputId::Name(source))
            .await
            .map_err(protocol_error)?;
        response
            .settings
            .get("url")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| OutputError::Protocol(format!("{source} に URL 設定がありません")))
    }

    async fn create_source(
        &self,
        scene: &str,
        source: &str,
        url: &str,
        width: u32,
        height: u32,
    ) -> Result<i64, OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        let settings = json!({
            "url": url,
            "width": width,
            "height": height,
            "shutdown": false,
            "restart_when_active": false,
            "reroute_audio": false
        });
        client
            .inputs()
            .create(Create {
                scene: SceneId::Name(scene),
                input: source,
                kind: BROWSER_SOURCE_KIND,
                settings: Some(settings),
                enabled: Some(true),
            })
            .await
            .map(|item| item.scene_item_id)
            .map_err(protocol_error)
    }

    async fn set_source_url(&self, source: &str, url: &str) -> Result<(), OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        let settings = json!({ "url": url });
        client
            .inputs()
            .set_settings(SetSettings {
                input: InputId::Name(source),
                settings: &settings,
                overlay: Some(true),
            })
            .await
            .map_err(protocol_error)
    }

    async fn find_scene_item(
        &self,
        scene: &str,
        source: &str,
    ) -> Result<Option<SceneItemLocation>, OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        let items = client
            .scene_items()
            .list(SceneId::Name(scene))
            .await
            .map_err(protocol_error)?;
        Ok(items
            .into_iter()
            .find(|item| item.source_name == source)
            .map(|item| SceneItemLocation {
                item_id: item.id,
                index: item.index,
            }))
    }

    async fn create_scene_item(&self, scene: &str, source: &str) -> Result<i64, OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        client
            .scene_items()
            .create(CreateSceneItem {
                scene: SceneId::Name(scene),
                source: SourceId::Name(source),
                enabled: Some(true),
            })
            .await
            .map_err(protocol_error)
    }

    async fn scene_item_count(&self, scene: &str) -> Result<usize, OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        client
            .scene_items()
            .list(SceneId::Name(scene))
            .await
            .map(|items| items.len())
            .map_err(protocol_error)
    }

    async fn scene_item_geometry(
        &self,
        scene: &str,
        item_id: i64,
    ) -> Result<SceneItemGeometry, OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        let transform = client
            .scene_items()
            .transform(SceneId::Name(scene), item_id)
            .await
            .map_err(protocol_error)?;
        Ok(SceneItemGeometry {
            x: transform.position_x,
            y: transform.position_y,
            scale_x: transform.scale_x,
            scale_y: transform.scale_y,
        })
    }

    async fn scene_item_enabled(&self, scene: &str, item_id: i64) -> Result<bool, OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        client
            .scene_items()
            .enabled(SceneId::Name(scene), item_id)
            .await
            .map_err(protocol_error)
    }

    async fn set_scene_item_index(
        &self,
        scene: &str,
        item_id: i64,
        index: u32,
    ) -> Result<(), OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        client
            .scene_items()
            .set_index(SetIndex {
                scene: SceneId::Name(scene),
                item_id,
                index,
            })
            .await
            .map_err(protocol_error)
    }

    async fn set_scene_item_geometry(&self, scene: &str, item_id: i64) -> Result<(), OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        client
            .scene_items()
            .set_transform(SetTransform {
                scene: SceneId::Name(scene),
                item_id,
                transform: SceneItemTransform {
                    position: Some(Position {
                        x: Some(0.0),
                        y: Some(0.0),
                    }),
                    scale: Some(Scale {
                        x: Some(1.0),
                        y: Some(1.0),
                    }),
                    ..SceneItemTransform::default()
                },
            })
            .await
            .map_err(protocol_error)
    }

    async fn set_scene_item_enabled(
        &self,
        scene: &str,
        item_id: i64,
        enabled: bool,
    ) -> Result<(), OutputError> {
        let guard = self.client.lock().await;
        let client = guard
            .as_ref()
            .ok_or_else(|| OutputError::Connection("未接続です".into()))?;
        client
            .scene_items()
            .set_enabled(SetEnabled {
                scene: SceneId::Name(scene),
                item_id,
                enabled,
            })
            .await
            .map_err(protocol_error)
    }
}

fn protocol_error(error: obws::error::Error) -> OutputError {
    OutputError::Protocol(error.to_string())
}

fn top_scene_item_index(item_count: usize) -> Option<u32> {
    item_count.checked_sub(1).map(|index| index as u32)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use parking_lot::Mutex as ParkingMutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Operation {
        CreateSource,
        SetSourceUrl,
        CreateSceneItem,
        SetIndex(u32),
        SetTransform,
        SetEnabled(bool),
    }

    #[derive(Debug, Clone)]
    struct MockSource {
        url: String,
    }

    #[derive(Debug, Clone)]
    struct MockSceneItem {
        id: i64,
        source: String,
        enabled: bool,
        geometry: SceneItemGeometry,
    }

    struct MockState {
        next_item_id: i64,
        sources: BTreeMap<String, MockSource>,
        scene_items: Vec<MockSceneItem>,
        operations: Vec<Operation>,
    }

    impl Default for MockState {
        fn default() -> Self {
            Self {
                next_item_id: 10,
                sources: BTreeMap::new(),
                scene_items: vec![MockSceneItem {
                    id: 1,
                    source: "Background".into(),
                    enabled: true,
                    geometry: SceneItemGeometry {
                        x: 0.0,
                        y: 0.0,
                        scale_x: 1.0,
                        scale_y: 1.0,
                    },
                }],
                operations: Vec::new(),
            }
        }
    }

    struct MockTransport {
        state: ParkingMutex<MockState>,
    }

    impl MockTransport {
        fn new(state: MockState) -> Self {
            Self {
                state: ParkingMutex::new(state),
            }
        }

        fn operations(&self) -> Vec<Operation> {
            self.state.lock().operations.clone()
        }

        fn take_operations(&self) -> Vec<Operation> {
            std::mem::take(&mut self.state.lock().operations)
        }
    }

    #[async_trait]
    impl ObsTransport for MockTransport {
        async fn prepare(&self) -> Result<(), OutputError> {
            Ok(())
        }

        async fn current_scene(&self) -> Result<String, OutputError> {
            Ok("Main".into())
        }

        async fn canvas_size(&self) -> Result<(u32, u32), OutputError> {
            Ok((1920, 1080))
        }

        async fn browser_source_names(&self) -> Result<Vec<String>, OutputError> {
            Ok(self.state.lock().sources.keys().cloned().collect())
        }

        async fn source_url(&self, source: &str) -> Result<String, OutputError> {
            self.state
                .lock()
                .sources
                .get(source)
                .map(|source| source.url.clone())
                .ok_or_else(|| OutputError::Protocol("source missing".into()))
        }

        async fn create_source(
            &self,
            _scene: &str,
            source: &str,
            url: &str,
            _width: u32,
            _height: u32,
        ) -> Result<i64, OutputError> {
            let mut state = self.state.lock();
            state.operations.push(Operation::CreateSource);
            state
                .sources
                .insert(source.into(), MockSource { url: url.into() });
            let id = state.next_item_id;
            state.next_item_id += 1;
            state.scene_items.insert(
                0,
                MockSceneItem {
                    id,
                    source: source.into(),
                    enabled: false,
                    geometry: SceneItemGeometry {
                        x: 12.0,
                        y: 8.0,
                        scale_x: 0.9,
                        scale_y: 0.9,
                    },
                },
            );
            Ok(id)
        }

        async fn set_source_url(&self, source: &str, url: &str) -> Result<(), OutputError> {
            let mut state = self.state.lock();
            state.operations.push(Operation::SetSourceUrl);
            if let Some(item) = state.sources.get_mut(source) {
                item.url = url.into();
            }
            Ok(())
        }

        async fn find_scene_item(
            &self,
            _scene: &str,
            source: &str,
        ) -> Result<Option<SceneItemLocation>, OutputError> {
            let state = self.state.lock();
            Ok(state
                .scene_items
                .iter()
                .position(|item| item.source == source)
                .map(|index| SceneItemLocation {
                    item_id: state.scene_items[index].id,
                    index: index as u32,
                }))
        }

        async fn create_scene_item(&self, _scene: &str, source: &str) -> Result<i64, OutputError> {
            let mut state = self.state.lock();
            state.operations.push(Operation::CreateSceneItem);
            let id = state.next_item_id;
            state.next_item_id += 1;
            state.scene_items.insert(
                0,
                MockSceneItem {
                    id,
                    source: source.into(),
                    enabled: false,
                    geometry: SceneItemGeometry {
                        x: 12.0,
                        y: 8.0,
                        scale_x: 0.9,
                        scale_y: 0.9,
                    },
                },
            );
            Ok(id)
        }

        async fn scene_item_count(&self, _scene: &str) -> Result<usize, OutputError> {
            Ok(self.state.lock().scene_items.len())
        }

        async fn scene_item_geometry(
            &self,
            _scene: &str,
            item_id: i64,
        ) -> Result<SceneItemGeometry, OutputError> {
            self.state
                .lock()
                .scene_items
                .iter()
                .find(|item| item.id == item_id)
                .map(|item| item.geometry.clone())
                .ok_or_else(|| OutputError::Protocol("scene item missing".into()))
        }

        async fn scene_item_enabled(
            &self,
            _scene: &str,
            item_id: i64,
        ) -> Result<bool, OutputError> {
            self.state
                .lock()
                .scene_items
                .iter()
                .find(|item| item.id == item_id)
                .map(|item| item.enabled)
                .ok_or_else(|| OutputError::Protocol("scene item missing".into()))
        }

        async fn set_scene_item_index(
            &self,
            _scene: &str,
            item_id: i64,
            index: u32,
        ) -> Result<(), OutputError> {
            let mut state = self.state.lock();
            state.operations.push(Operation::SetIndex(index));
            let Some(current) = state.scene_items.iter().position(|item| item.id == item_id) else {
                return Err(OutputError::Protocol("scene item missing".into()));
            };
            let item = state.scene_items.remove(current);
            let target = (index as usize).min(state.scene_items.len());
            state.scene_items.insert(target, item);
            Ok(())
        }

        async fn set_scene_item_geometry(
            &self,
            _scene: &str,
            item_id: i64,
        ) -> Result<(), OutputError> {
            let mut state = self.state.lock();
            state.operations.push(Operation::SetTransform);
            if let Some(item) = state.scene_items.iter_mut().find(|item| item.id == item_id) {
                item.geometry = SceneItemGeometry {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                };
            }
            Ok(())
        }

        async fn set_scene_item_enabled(
            &self,
            _scene: &str,
            item_id: i64,
            enabled: bool,
        ) -> Result<(), OutputError> {
            let mut state = self.state.lock();
            state.operations.push(Operation::SetEnabled(enabled));
            if let Some(item) = state.scene_items.iter_mut().find(|item| item.id == item_id) {
                item.enabled = enabled;
            }
            Ok(())
        }
    }

    fn output(transport: &Arc<MockTransport>) -> ObsOutput {
        ObsOutput::new(
            ObsConfig::default(),
            "http://127.0.0.1:8787/overlay?token=test".into(),
            transport.clone(),
        )
    }

    #[test]
    fn top_index_is_count_minus_one() {
        assert_eq!(top_scene_item_index(0), None);
        assert_eq!(top_scene_item_index(1), Some(0));
        assert_eq!(top_scene_item_index(2), Some(1));
        assert_eq!(top_scene_item_index(8), Some(7));
    }

    fn temp_config(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!("nicoflow-obs-{name}-{nonce}.json"))
    }

    #[test]
    fn detects_enabled_authenticated_websocket_config() {
        let path = temp_config("valid");
        std::fs::write(
            &path,
            br#"{"server_enabled":true,"server_port":4456,"server_password":"secret","auth_required":true}"#,
        )
        .expect("write");
        let credentials = detect_credentials_from(&path).expect("detect");
        assert_eq!(credentials.port, 4456);
        assert_eq!(credentials.password.as_deref(), Some("secret"));
        assert!(!format!("{credentials:?}").contains("secret"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn accepts_websocket_without_authentication() {
        let path = temp_config("no-auth");
        std::fs::write(
            &path,
            br#"{"server_enabled":true,"server_port":4455,"auth_required":false}"#,
        )
        .expect("write");
        let credentials = detect_credentials_from(&path).expect("detect");
        assert_eq!(credentials.port, 4455);
        assert_eq!(credentials.password, None);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn rejects_disabled_websocket_config() {
        let path = temp_config("disabled");
        std::fs::write(
            &path,
            br#"{"server_enabled":false,"server_port":4455,"auth_required":false}"#,
        )
        .expect("write");
        let error = detect_credentials_from(&path).expect_err("disabled");
        assert!(error.to_string().contains("無効"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn rejects_authentication_without_password() {
        let path = temp_config("missing-password");
        std::fs::write(
            &path,
            br#"{"server_enabled":true,"server_port":4455,"server_password":"","auth_required":true}"#,
        )
        .expect("write");
        let error = detect_credentials_from(&path).expect_err("missing password");
        assert!(error.to_string().contains("パスワード"));
        assert!(!error.to_string().contains("server_password"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn malformed_config_does_not_echo_the_file_body() {
        let path = temp_config("malformed");
        std::fs::write(
            &path,
            br#"{"server_password":"do-not-print","server_enabled":"#,
        )
        .expect("write");
        let error = detect_credentials_from(&path).expect_err("malformed");
        assert!(!error.to_string().contains("do-not-print"));
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn ensure_creates_and_places_a_missing_source() {
        let transport = Arc::new(MockTransport::new(MockState::default()));
        let output = output(&transport);
        let result = output.ensure().await.expect("ensure");

        assert_eq!(result.state, "ready");
        assert_eq!(
            transport.operations(),
            vec![
                Operation::CreateSource,
                Operation::SetIndex(1),
                Operation::SetTransform,
                Operation::SetEnabled(true),
            ]
        );
        assert!(matches!(
            output.state().await,
            ObsState::Ready { item_id: 10, .. }
        ));
    }

    #[tokio::test]
    async fn second_ensure_is_a_noop() {
        let transport = Arc::new(MockTransport::new(MockState::default()));
        let output = output(&transport);
        output.ensure().await.expect("first ensure");
        transport.take_operations();

        output.ensure().await.expect("second ensure");
        assert!(transport.operations().is_empty());
        assert_eq!(transport.state.lock().sources.len(), 1);
        assert_eq!(
            transport
                .state
                .lock()
                .scene_items
                .iter()
                .filter(|item| item.source == "NicoFlow")
                .count(),
            1
        );
    }

    #[tokio::test]
    async fn ensure_updates_only_the_url_and_missing_scene_item() {
        let mut state = MockState::default();
        state.sources.insert(
            "NicoFlow".into(),
            MockSource {
                url: "http://127.0.0.1:8000/old".into(),
            },
        );
        let transport = Arc::new(MockTransport::new(state));
        let output = output(&transport);

        output.ensure().await.expect("ensure");
        assert_eq!(
            transport.operations(),
            vec![
                Operation::SetSourceUrl,
                Operation::CreateSceneItem,
                Operation::SetIndex(1),
                Operation::SetTransform,
                Operation::SetEnabled(true),
            ]
        );
        assert!(!transport.operations().contains(&Operation::CreateSource));
    }

    #[tokio::test]
    async fn ensure_leaves_an_already_ready_source_untouched() {
        let mut state = MockState::default();
        state.sources.insert(
            "NicoFlow".into(),
            MockSource {
                url: "http://127.0.0.1:8787/overlay?token=test".into(),
            },
        );
        state.scene_items.push(MockSceneItem {
            id: 2,
            source: "NicoFlow".into(),
            enabled: true,
            geometry: SceneItemGeometry {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
            },
        });
        let transport = Arc::new(MockTransport::new(state));
        let output = output(&transport);

        output.ensure().await.expect("ensure");
        assert!(transport.operations().is_empty());
    }

    #[tokio::test]
    async fn endpoint_url_change_updates_the_existing_source() {
        let transport = Arc::new(MockTransport::new(MockState::default()));
        let output = output(&transport);
        output.ensure().await.expect("initial ensure");
        transport.take_operations();

        output
            .set_url("http://127.0.0.1:8788/overlay?token=new".into())
            .await;
        output.ensure().await.expect("refresh");

        assert_eq!(transport.operations(), vec![Operation::SetSourceUrl]);
        assert_eq!(
            transport
                .state
                .lock()
                .sources
                .get("NicoFlow")
                .map(|source| source.url.as_str()),
            Some("http://127.0.0.1:8788/overlay?token=new")
        );
    }
}
