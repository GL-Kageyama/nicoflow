use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::{ImageFit, ImageSlotConfig, StudioConfig};

pub type SlotId = String;
pub type AssetId = String;
pub type OperationId = String;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StudioSnapshot {
    pub revision: u64,
    pub enabled: bool,
    pub obs: ObsConnectionSnapshot,
    pub stream: StreamSnapshot,
    pub image: ImageSnapshot,
    pub config: StudioConfig,
}

impl StudioSnapshot {
    pub fn disabled(config: StudioConfig) -> Self {
        Self {
            revision: 0,
            enabled: false,
            obs: ObsConnectionSnapshot::default(),
            stream: StreamSnapshot::default(),
            image: ImageSnapshot::default(),
            config,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObsConnectionSnapshot {
    pub phase: ObsConnectionPhase,
    pub message: Option<String>,
    pub scene: Option<String>,
    pub owned_pid: Option<u32>,
}

impl Default for ObsConnectionSnapshot {
    fn default() -> Self {
        Self {
            phase: ObsConnectionPhase::Stopped,
            message: None,
            scene: None,
            owned_pid: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObsConnectionPhase {
    NotInstalled,
    #[default]
    Stopped,
    Launching,
    Connecting,
    NeedsAttention,
    Ready,
    Reconnecting,
    Incompatible,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StreamSnapshot {
    pub phase: StreamPhase,
    pub elapsed_ms: u64,
    pub kbps: Option<u64>,
    pub dropped_frames: Option<u64>,
    pub message: Option<String>,
}

impl Default for StreamSnapshot {
    fn default() -> Self {
        Self {
            phase: StreamPhase::Idle,
            elapsed_ms: 0,
            kbps: None,
            dropped_frames: None,
            message: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StreamPhase {
    #[default]
    Idle,
    Starting,
    Live,
    Stopping,
    Error,
    Unknown,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImageSnapshot {
    pub slots: Vec<ImageSlotSnapshot>,
    pub active_slot_id: Option<SlotId>,
    pub apply: ImageApplySnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImageSlotSnapshot {
    pub id: SlotId,
    pub label: String,
    pub source_name: String,
    pub scene_name: String,
    pub fit: ImageFit,
    pub current_asset_id: Option<AssetId>,
    pub current: Option<ImageAsset>,
    pub history: Vec<ImageHistoryEntry>,
    pub available: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ImageApplySnapshot {
    #[default]
    Idle,
    Importing {
        slot_id: SlotId,
        progress: Option<u8>,
    },
    Applying {
        slot_id: SlotId,
        asset_id: AssetId,
    },
    Applied {
        slot_id: SlotId,
        asset_id: AssetId,
        operation_id: Option<String>,
    },
    Failed {
        slot_id: SlotId,
        code: String,
        previous_preserved: bool,
        message: Option<String>,
    },
    Uncertain {
        slot_id: SlotId,
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImageAsset {
    pub id: AssetId,
    pub slot_id: SlotId,
    pub sha256: String,
    #[serde(skip_serializing)]
    pub path: String,
    pub media_type: String,
    pub width: u32,
    pub height: u32,
    pub byte_size: u64,
    pub original_name: String,
    pub imported_at: String,
    #[serde(skip_serializing)]
    pub thumbnail_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImageHistoryEntry {
    pub asset_id: AssetId,
    pub sha256: String,
    pub relative_path: String,
    pub width: u32,
    pub height: u32,
    pub byte_size: u64,
    pub original_name: String,
    pub imported_at: String,
    pub applied_at: Option<String>,
    pub thumbnail_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImageHistory {
    pub slot_id: SlotId,
    pub current_asset_id: Option<AssetId>,
    pub entries: Vec<ImageHistoryEntry>,
}

impl ImageHistory {
    pub fn new(slot_id: SlotId) -> Self {
        Self {
            slot_id,
            current_asset_id: None,
            entries: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportedAsset {
    pub asset: ImageAsset,
    pub reused: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub operation_id: OperationId,
    pub slot_id: SlotId,
    pub asset_id: AssetId,
    pub already_applied: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ObsCapabilities {
    pub obs_version: String,
    pub web_socket_version: String,
    pub rpc_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanvasSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ObsTransform {
    pub position_x: f32,
    pub position_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotation: f32,
    pub alignment: i32,
    pub bounds_type: String,
    pub bounds_alignment: i32,
    pub bounds_width: Option<f32>,
    pub bounds_height: Option<f32>,
    pub crop_left: i32,
    pub crop_right: i32,
    pub crop_top: i32,
    pub crop_bottom: i32,
    pub source_width: f32,
    pub source_height: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StreamStatus {
    pub active: bool,
    pub reconnecting: bool,
    pub duration_ms: u64,
    pub kbps: Option<u64>,
    pub dropped_frames: u64,
    pub total_frames: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SceneItemRef {
    pub item_id: i64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ObsEvent {
    pub connection_epoch: u64,
    pub event: ObsEventKind,
}

impl ObsEvent {
    pub fn new(connection_epoch: u64, event: ObsEventKind) -> Self {
        Self {
            connection_epoch,
            event,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ObsEventKind {
    StreamState {
        active: bool,
        reconnecting: bool,
        state: String,
    },
    CurrentScene {
        scene: String,
    },
    InputChanged {
        input_name: String,
        kind: Option<String>,
        file: Option<PathBuf>,
    },
    InputRemoved {
        input_name: String,
    },
    ExitStarted,
    Disconnected,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StudioEvent {
    pub revision: u64,
    pub snapshot: StudioSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EngineError {
    pub code: String,
    pub message: String,
    pub safe_message: String,
    pub retryable: bool,
    pub slot_id: Option<SlotId>,
    pub operation_id: Option<OperationId>,
}

impl From<ImageSlotConfig> for SlotConfigSnapshot {
    fn from(slot: ImageSlotConfig) -> Self {
        Self {
            id: slot.id,
            label: slot.label,
            source_name: slot.source_name,
            scene_name: slot.scene_name,
            fit: slot.fit,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SlotConfigSnapshot {
    pub id: SlotId,
    pub label: String,
    pub source_name: String,
    pub scene_name: String,
    pub fit: ImageFit,
}
