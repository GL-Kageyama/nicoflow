use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::{ObsManagedSourceRef, ObsSceneRef, VideoSourceRole};
use crate::studio::error::StudioError;
use crate::studio::types::ObsTransform;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VideoSelectionIntent {
    pub entries: Vec<StagedVideoInputJournal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StagedVideoInputJournal {
    pub input_uuid: String,
    pub input_name: String,
    pub kind: String,
    pub role: VideoSourceRole,
    pub staging_scene_uuid: String,
    pub expires_at_ms: u64,
    pub adopted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VideoApplyJournal {
    pub operation_id: String,
    pub phase: String,
    pub base_scene: ObsSceneRef,
    pub wrapper_scene: ObsSceneRef,
    pub original_program_scene: ObsSceneRef,
    pub created_wrapper: bool,
    pub created_inputs: Vec<ObsManagedSourceRef>,
    pub staged_inputs: Vec<StagedVideoInputJournal>,
    pub scene_items: Vec<SceneItemJournal>,
    pub image_slots: Vec<ImageSlotJournal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SceneItemJournal {
    pub source_uuid: String,
    pub source_name: String,
    pub original_scene: ObsSceneRef,
    pub original_item_id: i64,
    pub original_index: i64,
    pub transform: ObsTransform,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImageSlotJournal {
    pub slot_id: String,
    pub source_uuid: String,
    pub original_scene_name: String,
    pub wrapper_scene_name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VideoCompositionJournal {
    pub operation_id: String,
    pub base_scene: Option<ObsSceneRef>,
    pub wrapper_scene: Option<ObsSceneRef>,
    pub original_program_scene: Option<ObsSceneRef>,
    pub scene_items: Vec<SceneItemJournal>,
    pub image_slots: Vec<ImageSlotJournal>,
    pub restored: bool,
}

#[derive(Debug, Clone)]
pub struct VideoJournalStore {
    root: PathBuf,
}

impl VideoJournalStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn default_root() -> PathBuf {
        crate::config::path()
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("studio")
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn load_selection(&self) -> Result<VideoSelectionIntent, StudioError> {
        self.load("video-selection-intent.json")
    }

    pub fn save_selection(&self, intent: &VideoSelectionIntent) -> Result<(), StudioError> {
        self.save("video-selection-intent.json", intent)
    }

    pub fn load_apply(&self) -> Result<Option<VideoApplyJournal>, StudioError> {
        self.load_optional("video-apply-intent.json")
    }

    pub fn save_apply(&self, journal: &VideoApplyJournal) -> Result<(), StudioError> {
        self.save("video-apply-intent.json", journal)
    }

    pub fn clear_apply(&self) -> Result<(), StudioError> {
        self.remove_if_present("video-apply-intent.json")
    }

    pub fn load_composition(&self) -> Result<Option<VideoCompositionJournal>, StudioError> {
        self.load_optional("video-composition.json")
    }

    pub fn save_composition(&self, journal: &VideoCompositionJournal) -> Result<(), StudioError> {
        self.save("video-composition.json", journal)
    }

    pub fn clear_composition(&self) -> Result<(), StudioError> {
        self.remove_if_present("video-composition.json")
    }

    fn load<T: for<'de> Deserialize<'de> + Default>(&self, name: &str) -> Result<T, StudioError> {
        Ok(self.load_optional(name)?.unwrap_or_default())
    }

    fn load_optional<T: for<'de> Deserialize<'de>>(
        &self,
        name: &str,
    ) -> Result<Option<T>, StudioError> {
        let path = self.root.join(name);
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(StudioError::Io(error)),
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| StudioError::VideoProtocol(format!("invalid {name}: {error}")))
    }

    fn save<T: Serialize>(&self, name: &str, value: &T) -> Result<(), StudioError> {
        fs::create_dir_all(&self.root)?;
        let target = self.root.join(name);
        let temporary = self.root.join(format!(".{name}.tmp"));
        let bytes = serde_json::to_vec_pretty(value)
            .map_err(|error| StudioError::VideoProtocol(format!("serialize {name}: {error}")))?;
        {
            use std::io::Write;
            let mut file = fs::File::create(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        fs::rename(&temporary, &target)?;
        sync_directory(&self.root);
        Ok(())
    }

    fn remove_if_present(&self, name: &str) -> Result<(), StudioError> {
        match fs::remove_file(self.root.join(name)) {
            Ok(()) => {
                sync_directory(&self.root);
                Ok(())
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(StudioError::Io(error)),
        }
    }
}

#[cfg(unix)]
fn sync_directory(path: &Path) {
    if let Ok(directory) = fs::File::open(path) {
        let _ = directory.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_directory(_path: &Path) {}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_store() -> VideoJournalStore {
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        VideoJournalStore::new(std::env::temp_dir().join(format!(
            "nicoflow-video-journal-{}-{sequence}",
            std::process::id()
        )))
    }

    #[test]
    fn selection_journal_round_trips_without_target_values() {
        let store = temp_store();
        let intent = VideoSelectionIntent {
            entries: vec![StagedVideoInputJournal {
                input_uuid: "00000000-0000-4000-8000-000000000001".into(),
                input_name: "NicoFlow Camera".into(),
                kind: "macos-avcapture".into(),
                role: VideoSourceRole::Primary,
                staging_scene_uuid: "00000000-0000-4000-8000-000000000002".into(),
                expires_at_ms: 42,
                adopted: false,
            }],
        };
        store.save_selection(&intent).unwrap();
        assert_eq!(store.load_selection().unwrap(), intent);
        let raw = fs::read_to_string(store.root().join("video-selection-intent.json")).unwrap();
        assert!(!raw.contains("window-title-sentinel"));
        assert!(!raw.contains("device-name-sentinel"));
    }

    #[test]
    fn absent_apply_journal_is_none() {
        let store = temp_store();
        assert!(store.load_apply().unwrap().is_none());
    }
}
