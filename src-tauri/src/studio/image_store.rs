use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use std::time::{SystemTime, UNIX_EPOCH};

use image::{DynamicImage, GenericImageView, ImageFormat, ImageReader};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::config::{ImageSlotConfig, ObsTransformSnapshot};

use super::error::StudioError;
use super::types::{
    AssetId, ImageAsset, ImageHistory, ImageHistoryEntry, ImageSlotSnapshot, ImportedAsset,
};

pub const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;
pub const MIN_IMAGE_EDGE: u32 = 16;
pub const MAX_IMAGE_EDGE: u32 = 8192;
pub const MAX_DECODE_BYTES: u64 = 512 * 1024 * 1024;
pub const THUMBNAIL_EDGE: u32 = 512;

#[derive(Debug, Clone)]
pub struct ImageStore {
    root: PathBuf,
    #[cfg(test)]
    fail_next_image_write: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(test)]
    apply_intent_write_count: Arc<AtomicUsize>,
    #[cfg(test)]
    fail_apply_intent_write_at: Arc<AtomicUsize>,
    #[cfg(test)]
    fail_next_history_write: Arc<std::sync::atomic::AtomicBool>,
}

impl ImageStore {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            #[cfg(test)]
            fail_next_image_write: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            #[cfg(test)]
            apply_intent_write_count: Arc::new(AtomicUsize::new(0)),
            #[cfg(test)]
            fail_apply_intent_write_at: Arc::new(AtomicUsize::new(0)),
            #[cfg(test)]
            fail_next_history_write: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    pub fn default_root() -> PathBuf {
        if let Some(path) = std::env::var_os("NICOFLOW_STUDIO_DATA_ROOT") {
            return PathBuf::from(path);
        }
        directories::ProjectDirs::from("", "", "NicoFlow")
            .map(|dirs| dirs.data_dir().join("studio"))
            .unwrap_or_else(|| PathBuf::from("studio"))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn ensure_layout(&self) -> Result<(), StudioError> {
        fs::create_dir_all(self.root.join("images"))
            .map_err(|_| StudioError::ImageStoreWriteFailed)?;
        fs::create_dir_all(self.root.join("thumbnails"))
            .map_err(|_| StudioError::ImageStoreWriteFailed)?;
        fs::create_dir_all(self.root.join("history"))
            .map_err(|_| StudioError::ImageStoreWriteFailed)?;
        Ok(())
    }

    pub fn import_path(
        &self,
        slot_id: &str,
        source: &Path,
        original_name: &str,
        retain: u8,
    ) -> Result<ImportedAsset, StudioError> {
        validate_slot_id(slot_id)?;
        let metadata = fs::metadata(source).map_err(|_| StudioError::ImageCorrupt)?;
        if !metadata.is_file() {
            return Err(StudioError::ImageCorrupt);
        }
        if metadata.len() > MAX_IMAGE_BYTES {
            return Err(StudioError::ImageTooLarge);
        }
        let bytes = fs::read(source).map_err(|_| StudioError::ImageCorrupt)?;
        self.import_bytes(slot_id, original_name, &bytes, retain)
    }

    pub fn import_bytes(
        &self,
        slot_id: &str,
        original_name: &str,
        bytes: &[u8],
        retain: u8,
    ) -> Result<ImportedAsset, StudioError> {
        validate_slot_id(slot_id)?;
        if bytes.len() as u64 > MAX_IMAGE_BYTES {
            return Err(StudioError::ImageTooLarge);
        }
        if bytes.is_empty() {
            return Err(StudioError::ImageCorrupt);
        }

        let format = image::guess_format(bytes).map_err(|_| StudioError::ImageFormatUnsupported)?;
        let (extension, media_type) = match format {
            ImageFormat::Png => ("png", "image/png"),
            ImageFormat::Jpeg => ("jpg", "image/jpeg"),
            _ => return Err(StudioError::ImageFormatUnsupported),
        };

        let decoded = decode_image(bytes)?;
        let (width, height) = decoded.dimensions();
        if !(MIN_IMAGE_EDGE..=MAX_IMAGE_EDGE).contains(&width)
            || !(MIN_IMAGE_EDGE..=MAX_IMAGE_EDGE).contains(&height)
        {
            return Err(StudioError::ImageTooLarge);
        }

        self.ensure_layout()?;
        let sha256 = sha256_hex(bytes);
        let mut history = self.load_history(slot_id)?;
        if let Some(existing) = history
            .entries
            .iter()
            .find(|entry| entry.sha256 == sha256)
            .cloned()
        {
            let asset = self.asset_from_history(&existing)?;
            return Ok(ImportedAsset {
                asset,
                reused: true,
                warning: None,
            });
        }

        let asset_id = format!("{slot_id}-{}-{}", unix_millis(), &sha256[..12]);
        let relative_path = Path::new("images")
            .join(slot_id)
            .join(format!("{asset_id}.{extension}"));
        let absolute_path = self.root.join(&relative_path);
        let slot_dir = absolute_path
            .parent()
            .ok_or(StudioError::ImageStoreWriteFailed)?;
        fs::create_dir_all(slot_dir).map_err(|_| StudioError::ImageStoreWriteFailed)?;
        #[cfg(not(test))]
        let write_result = atomic_write(slot_dir, &absolute_path, bytes);
        #[cfg(test)]
        let write_result = atomic_write_with_test_failure(
            slot_dir,
            &absolute_path,
            bytes,
            self.fail_next_image_write
                .swap(false, std::sync::atomic::Ordering::SeqCst),
        );
        write_result.map_err(|_| StudioError::ImageStoreWriteFailed)?;

        let copied_hash =
            sha256_hex(&fs::read(&absolute_path).map_err(|_| StudioError::ImageStoreWriteFailed)?);
        if copied_hash != sha256 {
            let _ = fs::remove_file(&absolute_path);
            return Err(StudioError::ImageStoreWriteFailed);
        }

        let safe_name = safe_original_name(original_name);
        let imported_at = now_rfc3339();
        let thumbnail_relative = Path::new("thumbnails")
            .join(slot_id)
            .join(format!("{asset_id}.jpg"));
        let thumbnail_absolute = self.root.join(&thumbnail_relative);
        let thumbnail_warning = match write_thumbnail(&decoded, &thumbnail_absolute) {
            Ok(()) => None,
            Err(error) => {
                tracing::warn!(
                    error_kind = ?error.kind(),
                    %asset_id,
                    "studio thumbnail generation failed"
                );
                Some("サムネイルを作成できませんでした。画像自体は利用できます。".to_string())
            }
        };
        let thumbnail_path = if thumbnail_warning.is_none() {
            Some(path_to_string(&thumbnail_relative))
        } else {
            None
        };
        let asset = ImageAsset {
            id: asset_id.clone(),
            slot_id: slot_id.to_string(),
            sha256: sha256.clone(),
            path: path_to_string(&absolute_path),
            media_type: media_type.into(),
            width,
            height,
            byte_size: bytes.len() as u64,
            original_name: safe_name.clone(),
            imported_at: imported_at.clone(),
            thumbnail_path: thumbnail_path.clone(),
        };
        history.entries.insert(
            0,
            ImageHistoryEntry {
                asset_id,
                sha256,
                relative_path: path_to_string(&relative_path),
                width,
                height,
                byte_size: bytes.len() as u64,
                original_name: safe_name,
                imported_at,
                applied_at: None,
                thumbnail_path,
            },
        );
        if let Err(error) = self.save_history(&history) {
            let _ = fs::remove_file(&absolute_path);
            let _ = fs::remove_file(&thumbnail_absolute);
            return Err(error);
        }
        self.prune_history(&mut history, retain, &HashSet::new())?;
        Ok(ImportedAsset {
            asset,
            reused: false,
            warning: thumbnail_warning,
        })
    }

    pub fn history(&self, slot_id: &str) -> Result<ImageHistory, StudioError> {
        validate_slot_id(slot_id)?;
        self.load_history(slot_id)
    }

    pub fn current_asset(&self, slot_id: &str) -> Result<Option<ImageAsset>, StudioError> {
        let history = self.history(slot_id)?;
        let Some(current_id) = history.current_asset_id else {
            return Ok(None);
        };
        let Some(entry) = history
            .entries
            .iter()
            .find(|entry| entry.asset_id == current_id)
        else {
            return Err(StudioError::ImageCorrupt);
        };
        self.asset_from_history(entry).map(Some)
    }

    pub fn load_asset(&self, slot_id: &str, asset_id: &str) -> Result<ImageAsset, StudioError> {
        validate_slot_id(slot_id)?;
        let history = self.history(slot_id)?;
        let entry = history
            .entries
            .iter()
            .find(|entry| entry.asset_id == asset_id)
            .ok_or_else(|| StudioError::InvalidInput("asset is not in this slot".into()))?;
        let asset = self.asset_from_history(entry)?;
        if !Path::new(&asset.path).is_file() {
            return Err(StudioError::ImageCorrupt);
        }
        Ok(asset)
    }

    pub fn commit_current(
        &self,
        slot_id: &str,
        asset_id: &str,
        retain: u8,
        protected: &HashSet<AssetId>,
    ) -> Result<ImageHistory, StudioError> {
        validate_slot_id(slot_id)?;
        let mut history = self.load_history(slot_id)?;
        if !history
            .entries
            .iter()
            .any(|entry| entry.asset_id == asset_id)
        {
            return Err(StudioError::InvalidInput(
                "asset does not belong to slot".into(),
            ));
        }
        history.current_asset_id = Some(asset_id.to_string());
        if let Some(entry) = history
            .entries
            .iter_mut()
            .find(|entry| entry.asset_id == asset_id)
        {
            entry.applied_at = Some(now_rfc3339());
        }
        self.save_history(&history)?;
        self.prune_history(&mut history, retain, protected)?;
        Ok(history)
    }

    pub fn reset_current(
        &self,
        slot_id: &str,
        current_asset_id: Option<&str>,
    ) -> Result<(), StudioError> {
        let mut history = self.load_history(slot_id)?;
        history.current_asset_id = current_asset_id.map(str::to_owned);
        self.save_history(&history)
    }

    pub fn slot_snapshot(
        &self,
        slot: &ImageSlotConfig,
        available: bool,
        message: Option<String>,
    ) -> ImageSlotSnapshot {
        let slot_id = slot.id.as_str();
        let history = self
            .history(slot_id)
            .unwrap_or_else(|_| ImageHistory::new(slot_id.into()));
        let current = history
            .current_asset_id
            .as_deref()
            .and_then(|asset_id| self.load_asset(slot_id, asset_id).ok());
        ImageSlotSnapshot {
            id: slot_id.to_string(),
            label: slot.label.clone(),
            source_name: slot.source_name.clone(),
            scene_name: slot.scene_name.clone(),
            fit: slot.fit,
            current_asset_id: history.current_asset_id,
            current,
            history: history.entries,
            available,
            message,
        }
    }

    pub fn prune_history(
        &self,
        history: &mut ImageHistory,
        retain: u8,
        protected: &HashSet<AssetId>,
    ) -> Result<(), StudioError> {
        let retain = usize::from(retain.clamp(1, 20));
        if history.entries.len() <= retain {
            return Ok(());
        }
        let mut kept = Vec::with_capacity(retain);
        let mut removed = Vec::new();
        for entry in history.entries.drain(..) {
            let is_protected = history.current_asset_id.as_deref() == Some(&entry.asset_id)
                || protected.contains(&entry.asset_id);
            if kept.len() < retain || is_protected {
                kept.push(entry);
            } else {
                removed.push(entry);
            }
        }
        history.entries = kept;
        self.save_history(history)?;
        for entry in removed {
            let asset_path = self.root.join(&entry.relative_path);
            if let Err(error) = fs::remove_file(asset_path) {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!(
                        asset_id = %entry.asset_id,
                        error_kind = ?error.kind(),
                        "studio history pruning stopped"
                    );
                    return Ok(());
                }
            }
            if let Some(relative) = entry.thumbnail_path {
                let _ = fs::remove_file(self.root.join(relative));
            }
        }
        Ok(())
    }

    pub fn load_history(&self, slot_id: &str) -> Result<ImageHistory, StudioError> {
        validate_slot_id(slot_id)?;
        let path = self.history_path(slot_id);
        if !path.exists() {
            return Ok(ImageHistory::new(slot_id.into()));
        }
        let bytes = fs::read(path).map_err(|_| StudioError::ImageStoreWriteFailed)?;
        let mut history: ImageHistory =
            serde_json::from_slice(&bytes).map_err(|_| StudioError::ImageCorrupt)?;
        history.slot_id = slot_id.into();
        Ok(history)
    }

    pub fn save_history(&self, history: &ImageHistory) -> Result<(), StudioError> {
        validate_slot_id(&history.slot_id)?;
        self.ensure_layout()?;
        #[cfg(test)]
        if self.fail_next_history_write.swap(false, Ordering::SeqCst) {
            return Err(StudioError::ImageStoreWriteFailed);
        }
        let path = self.history_path(&history.slot_id);
        let parent = path.parent().ok_or(StudioError::ImageStoreWriteFailed)?;
        let bytes =
            serde_json::to_vec_pretty(history).map_err(|_| StudioError::ImageStoreWriteFailed)?;
        atomic_write(parent, &path, &bytes).map_err(|_| StudioError::ImageStoreWriteFailed)
    }

    pub fn history_path(&self, slot_id: &str) -> PathBuf {
        self.root.join("history").join(format!("{slot_id}.json"))
    }

    fn asset_from_history(&self, entry: &ImageHistoryEntry) -> Result<ImageAsset, StudioError> {
        let root = fs::canonicalize(&self.root).map_err(|_| StudioError::ImageStoreWriteFailed)?;
        let absolute = fs::canonicalize(self.root.join(&entry.relative_path))
            .map_err(|_| StudioError::ImageCorrupt)?;
        if !absolute.starts_with(&root) || !absolute.is_file() {
            return Err(StudioError::ImageCorrupt);
        }
        let media_type = if entry.relative_path.ends_with(".png") {
            "image/png"
        } else {
            "image/jpeg"
        };
        Ok(ImageAsset {
            id: entry.asset_id.clone(),
            slot_id: self
                .history_slot_from_path(&entry.relative_path)
                .unwrap_or_default(),
            sha256: entry.sha256.clone(),
            path: path_to_string(&absolute),
            media_type: media_type.into(),
            width: entry.width,
            height: entry.height,
            byte_size: entry.byte_size,
            original_name: entry.original_name.clone(),
            imported_at: entry.imported_at.clone(),
            thumbnail_path: entry.thumbnail_path.clone(),
        })
    }

    fn history_slot_from_path(&self, relative: &str) -> Option<String> {
        Path::new(relative)
            .components()
            .nth(1)
            .and_then(|component| component.as_os_str().to_str())
            .map(str::to_owned)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyIntent {
    pub operation_id: String,
    pub slot_id: String,
    pub from_asset_id: Option<String>,
    pub from_file: Option<String>,
    #[serde(default)]
    pub from_transform: Option<ObsTransformSnapshot>,
    pub to_asset_id: String,
    pub to_file: String,
    #[serde(default)]
    pub to_transform: Option<ObsTransformSnapshot>,
    pub phase: ApplyIntentPhase,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApplyIntentPhase {
    Prepared,
    ObsApplied,
    Persisted,
}

impl ImageStore {
    pub fn load_apply_intent(&self) -> Result<Option<ApplyIntent>, StudioError> {
        let path = self.root.join("apply-intent.json");
        if !path.exists() {
            return Ok(None);
        }
        let bytes = fs::read(path).map_err(|_| StudioError::ImageStoreWriteFailed)?;
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| StudioError::ImageCorrupt)
    }

    pub fn save_apply_intent(&self, intent: &ApplyIntent) -> Result<(), StudioError> {
        self.ensure_layout()?;
        #[cfg(test)]
        {
            let write_number = self.apply_intent_write_count.fetch_add(1, Ordering::SeqCst) + 1;
            if self.fail_apply_intent_write_at.load(Ordering::SeqCst) == write_number {
                return Err(StudioError::ImageStoreWriteFailed);
            }
        }
        let path = self.root.join("apply-intent.json");
        let bytes =
            serde_json::to_vec_pretty(intent).map_err(|_| StudioError::ImageStoreWriteFailed)?;
        atomic_write(&self.root, &path, &bytes).map_err(|_| StudioError::ImageStoreWriteFailed)
    }

    pub fn clear_apply_intent(&self) -> Result<(), StudioError> {
        match fs::remove_file(self.root.join("apply-intent.json")) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(StudioError::ImageStoreWriteFailed),
        }
    }

    #[cfg(test)]
    fn fail_next_image_write(&self) {
        self.fail_next_image_write
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    #[cfg(test)]
    fn fail_next_history_write(&self) {
        self.fail_next_history_write.store(true, Ordering::SeqCst);
    }

    #[cfg(test)]
    pub(crate) fn fail_apply_intent_write_after(&self, successful_writes: usize) {
        let fail_at = self
            .apply_intent_write_count
            .load(Ordering::SeqCst)
            .saturating_add(successful_writes)
            .saturating_add(1);
        self.fail_apply_intent_write_at
            .store(fail_at, Ordering::SeqCst);
    }
}

fn validate_slot_id(slot_id: &str) -> Result<(), StudioError> {
    if slot_id.is_empty()
        || slot_id.len() > 64
        || !slot_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(StudioError::InvalidInput("invalid slot id".into()));
    }
    Ok(())
}

fn decode_image(bytes: &[u8]) -> Result<DynamicImage, StudioError> {
    let mut reader = ImageReader::new(Cursor::new(bytes));
    reader.set_format(image::guess_format(bytes).map_err(|_| StudioError::ImageFormatUnsupported)?);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_EDGE);
    limits.max_image_height = Some(MAX_IMAGE_EDGE);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);
    reader.decode().map_err(|_| StudioError::ImageCorrupt)
}

fn write_thumbnail(image: &DynamicImage, destination: &Path) -> Result<(), std::io::Error> {
    write_thumbnail_with_hook(image, destination, |_| Ok(()))
}

fn write_thumbnail_with_hook<F>(
    image: &DynamicImage,
    destination: &Path,
    after_temporary_write: F,
) -> Result<(), std::io::Error>
where
    F: FnOnce(&Path) -> std::io::Result<()>,
{
    let parent = destination.parent().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "missing thumbnail parent")
    })?;
    fs::create_dir_all(parent)?;
    let thumbnail = image.thumbnail(THUMBNAIL_EDGE, THUMBNAIL_EDGE);
    let temporary = destination.with_extension("jpg.tmp");
    let result = (|| {
        thumbnail
            .save_with_format(&temporary, ImageFormat::Jpeg)
            .map_err(std::io::Error::other)?;
        after_temporary_write(&temporary)?;
        {
            let file = OpenOptions::new().read(true).write(true).open(&temporary)?;
            file.sync_all()?;
        }
        fs::rename(&temporary, destination)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

fn atomic_write(parent: &Path, destination: &Path, bytes: &[u8]) -> std::io::Result<()> {
    atomic_write_with_hook(parent, destination, bytes, |_| Ok(()))
}

#[cfg(test)]
fn atomic_write_with_test_failure(
    parent: &Path,
    destination: &Path,
    bytes: &[u8],
    fail_after_temporary_write: bool,
) -> std::io::Result<()> {
    atomic_write_with_hook(parent, destination, bytes, |_| {
        if fail_after_temporary_write {
            Err(std::io::Error::other("injected image write failure"))
        } else {
            Ok(())
        }
    })
}

fn atomic_write_with_hook<F>(
    parent: &Path,
    destination: &Path,
    bytes: &[u8],
    after_temporary_write: F,
) -> std::io::Result<()>
where
    F: FnOnce(&Path) -> std::io::Result<()>,
{
    fs::create_dir_all(parent)?;
    let temporary = destination.with_extension(format!(
        "{}.tmp-{}",
        destination
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("file"),
        uuid::Uuid::new_v4()
    ));
    let result = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(bytes)?;
        after_temporary_write(&temporary)?;
        file.sync_all()?;
        fs::rename(&temporary, destination)?;
        if let Ok(directory) = File::open(parent) {
            let _ = directory.sync_all();
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn safe_original_name(value: &str) -> String {
    let name = value
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("image")
        .chars()
        .filter(|character| !character.is_control())
        .take(180)
        .collect::<String>();
    if name.trim().is_empty() {
        "image".into()
    } else {
        name
    }
}

fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default()
}

fn now_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into())
}

fn path_to_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    fn temp_store(name: &str) -> ImageStore {
        let path = std::env::temp_dir().join(format!(
            "nicoflow-studio-store-{name}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        ImageStore::new(path)
    }

    fn png(color: Rgba<u8>, width: u32, height: u32) -> Vec<u8> {
        let image = RgbaImage::from_pixel(width, height, color);
        let mut output = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image)
            .write_to(&mut output, ImageFormat::Png)
            .expect("encode png");
        output.into_inner()
    }

    fn jpeg(width: u32, height: u32) -> Vec<u8> {
        let image = RgbImage::from_pixel(width, height, Rgb([40, 90, 140]));
        let mut output = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(image)
            .write_to(&mut output, ImageFormat::Jpeg)
            .expect("encode jpeg");
        output.into_inner()
    }

    #[test]
    fn import_validates_content_and_reuses_identical_bytes() {
        let store = temp_store("reuse");
        let bytes = png(Rgba([10, 20, 30, 255]), 32, 16);
        let first = store
            .import_bytes("slot-1", "standby.png", &bytes, 5)
            .expect("first import");
        let second = store
            .import_bytes("slot-1", "renamed.png", &bytes, 5)
            .expect("second import");
        assert!(!first.reused);
        assert!(second.reused);
        assert_eq!(first.asset.id, second.asset.id);
        assert_eq!(first.asset.width, 32);
        assert_eq!(first.asset.height, 16);
        assert!(Path::new(&first.asset.path).exists());
        let thumbnail = first.asset.thumbnail_path.as_deref().expect("thumbnail");
        assert!(store.root().join(thumbnail).is_file());
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn import_accepts_exact_byte_limit_and_rejects_one_over() {
        let store = temp_store("byte-limit");
        let mut exact = png(Rgba([1, 2, 3, 255]), 16, 16);
        exact.resize(MAX_IMAGE_BYTES as usize, 0);
        store
            .import_bytes("slot-1", "exact.png", &exact, 5)
            .expect("exact limit");

        let mut over = exact;
        over.push(0);
        assert!(matches!(
            store.import_bytes("slot-1", "over.png", &over, 5),
            Err(StudioError::ImageTooLarge)
        ));
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn japanese_names_jpeg_transparency_and_four_k_are_accepted() {
        let store = temp_store("formats");
        let transparent = store
            .import_bytes(
                "slot-1",
                "透過-日本語.png",
                &png(Rgba([10, 20, 30, 0]), 32, 32),
                5,
            )
            .expect("transparent png");
        assert_eq!(transparent.asset.original_name, "透過-日本語.png");
        let decoded = image::open(&transparent.asset.path).expect("decode stored png");
        assert_eq!(decoded.to_rgba8().get_pixel(0, 0)[3], 0);

        let photo = store
            .import_bytes("slot-1", "写真.jpg", &jpeg(64, 32), 5)
            .expect("jpeg");
        assert_eq!(photo.asset.media_type, "image/jpeg");

        let four_k = store
            .import_bytes("slot-1", "four-k.jpg", &jpeg(3840, 2160), 5)
            .expect("4k");
        assert_eq!((four_k.asset.width, four_k.asset.height), (3840, 2160));
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn disk_write_failure_is_reported_without_panicking() {
        let path = std::env::temp_dir().join(format!(
            "nicoflow-studio-store-file-root-{}",
            uuid::Uuid::new_v4()
        ));
        fs::write(&path, b"not a directory").expect("root file");
        let store = ImageStore::new(path.clone());
        assert!(matches!(
            store.import_bytes("slot-1", "image.png", &png(Rgba([1, 2, 3, 255]), 32, 32), 5),
            Err(StudioError::ImageStoreWriteFailed)
        ));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn disk_full_style_failure_leaves_no_partial_image_or_history() {
        let store = temp_store("disk-full");
        store.fail_next_image_write();
        assert!(matches!(
            store.import_bytes("slot-1", "image.png", &png(Rgba([1, 2, 3, 255]), 32, 32), 5),
            Err(StudioError::ImageStoreWriteFailed)
        ));
        assert!(!store.history_path("slot-1").exists());
        assert_eq!(
            fs::read_dir(store.root().join("images").join("slot-1"))
                .expect("image directory")
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
                .count(),
            0
        );
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn history_save_failure_removes_new_asset_and_thumbnail() {
        let store = temp_store("history-failure");
        store.fail_next_history_write();
        assert!(matches!(
            store.import_bytes("slot-1", "image.png", &png(Rgba([1, 2, 3, 255]), 32, 32), 5),
            Err(StudioError::ImageStoreWriteFailed)
        ));
        assert!(!store.history_path("slot-1").exists());
        for directory in ["images/slot-1", "thumbnails/slot-1"] {
            let entries = fs::read_dir(store.root().join(directory))
                .expect("asset directory")
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
                .count();
            assert_eq!(entries, 0, "orphan entry in {directory}");
        }
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn thumbnail_failure_removes_temporary_file() {
        let root = std::env::temp_dir().join(format!(
            "nicoflow-thumbnail-failure-{}",
            uuid::Uuid::new_v4()
        ));
        let destination = root.join("slot-1").join("thumb.jpg");
        let image = DynamicImage::ImageRgba8(RgbaImage::from_pixel(32, 32, Rgba([1, 2, 3, 255])));
        let error = write_thumbnail_with_hook(&image, &destination, |_| {
            Err(std::io::Error::other("injected thumbnail failure"))
        })
        .expect_err("injected failure");
        assert_eq!(error.kind(), std::io::ErrorKind::Other);
        assert_eq!(
            fs::read_dir(destination.parent().expect("parent"))
                .expect("thumbnail directory")
                .filter_map(Result::ok)
                .count(),
            0
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn changed_bytes_on_same_source_name_create_a_new_generation() {
        let store = temp_store("generation");
        let first = store
            .import_bytes("slot-1", "same.png", &png(Rgba([1, 2, 3, 255]), 32, 32), 5)
            .expect("first");
        std::thread::sleep(std::time::Duration::from_millis(2));
        let second = store
            .import_bytes("slot-1", "same.png", &png(Rgba([3, 2, 1, 255]), 32, 32), 5)
            .expect("second");
        assert_ne!(first.asset.sha256, second.asset.sha256);
        assert_ne!(first.asset.id, second.asset.id);
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn content_detection_ignores_extension_and_rejects_other_formats() {
        let store = temp_store("format");
        let bytes = png(Rgba([1, 2, 3, 255]), 16, 16);
        let imported = store
            .import_bytes("slot-1", "actually-jpeg.jpg", &bytes, 5)
            .expect("png content");
        assert_eq!(imported.asset.media_type, "image/png");
        assert!(matches!(
            store.import_bytes("slot-1", "bad.bin", b"not an image", 5),
            Err(StudioError::ImageFormatUnsupported)
        ));
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn dimensions_and_corruption_are_rejected() {
        let store = temp_store("limits");
        let too_small = png(Rgba([1, 2, 3, 255]), 15, 16);
        assert!(matches!(
            store.import_bytes("slot-1", "small.png", &too_small, 5),
            Err(StudioError::ImageTooLarge)
        ));
        let valid = png(Rgba([1, 2, 3, 255]), 32, 32);
        let truncated = &valid[..valid.len() / 2];
        assert!(matches!(
            store.import_bytes("slot-1", "truncated.png", truncated, 5),
            Err(StudioError::ImageCorrupt)
        ));
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn source_removal_does_not_break_managed_asset() {
        let store = temp_store("source-removal");
        let source = store.root().join("source.png");
        fs::create_dir_all(store.root()).expect("root");
        fs::write(&source, png(Rgba([1, 2, 3, 255]), 20, 20)).expect("source");
        let imported = store
            .import_path("slot-1", &source, "source.png", 5)
            .expect("import");
        fs::remove_file(source).expect("remove source");
        assert!(Path::new(&imported.asset.path).exists());
        assert!(store.load_history("slot-1").expect("history").entries.len() == 1);
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn history_retention_keeps_current_asset() {
        let store = temp_store("prune");
        let mut ids = Vec::new();
        for index in 0..7u8 {
            let imported = store
                .import_bytes(
                    "slot-1",
                    "image.png",
                    &png(Rgba([index, 2, 3, 255]), 20, 20),
                    5,
                )
                .expect("import");
            ids.push(imported.asset.id);
            if index == 0 {
                store
                    .commit_current("slot-1", &ids[0], 5, &HashSet::new())
                    .expect("current");
            }
        }
        let history = store.history("slot-1").expect("history");
        assert!(history.entries.len() >= 5);
        assert!(history.entries.iter().any(|entry| entry.asset_id == ids[0]));
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn intent_roundtrip_is_atomic() {
        let store = temp_store("intent");
        let intent = ApplyIntent {
            operation_id: "op".into(),
            slot_id: "slot-1".into(),
            from_asset_id: None,
            from_file: None,
            from_transform: None,
            to_asset_id: "asset".into(),
            to_file: "/managed/asset.png".into(),
            to_transform: None,
            phase: ApplyIntentPhase::Prepared,
            created_at: now_rfc3339(),
        };
        store.save_apply_intent(&intent).expect("save");
        assert_eq!(
            store
                .load_apply_intent()
                .expect("load")
                .expect("intent")
                .phase,
            ApplyIntentPhase::Prepared
        );
        store.clear_apply_intent().expect("clear");
        assert!(store.load_apply_intent().expect("load").is_none());
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn serialized_asset_does_not_expose_managed_paths() {
        let store = temp_store("serialized-paths");
        let imported = store
            .import_bytes(
                "slot-1",
                "standby.png",
                &png(Rgba([1, 2, 3, 255]), 20, 20),
                5,
            )
            .expect("import");
        let value = serde_json::to_value(imported.asset).expect("serialize asset");
        assert!(value.get("path").is_none());
        assert!(value.get("thumbnailPath").is_none());
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn original_name_drops_posix_and_windows_paths() {
        let store = temp_store("original-name-paths");
        let first = store
            .import_bytes(
                "slot-1",
                "/Users/example/Pictures/standby.png",
                &png(Rgba([1, 2, 3, 255]), 20, 20),
                5,
            )
            .expect("posix path");
        assert_eq!(first.asset.original_name, "standby.png");

        let second = store
            .import_bytes(
                "slot-1",
                r"C:\Users\example\Pictures\next.jpg",
                &png(Rgba([4, 5, 6, 255]), 20, 20),
                5,
            )
            .expect("windows path");
        assert_eq!(second.asset.original_name, "next.jpg");
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn history_path_traversal_is_rejected() {
        let store = temp_store("path-traversal");
        store.ensure_layout().expect("layout");
        let outside = store
            .root()
            .parent()
            .expect("parent")
            .join(format!("nicoflow-outside-{}.png", uuid::Uuid::new_v4()));
        fs::write(&outside, png(Rgba([1, 2, 3, 255]), 20, 20)).expect("outside image");
        let outside_name = outside
            .file_name()
            .and_then(|name| name.to_str())
            .expect("outside name");
        let history = ImageHistory {
            slot_id: "slot-1".into(),
            current_asset_id: Some("asset-1".into()),
            entries: vec![ImageHistoryEntry {
                asset_id: "asset-1".into(),
                sha256: "unused".into(),
                relative_path: format!("../{outside_name}"),
                width: 20,
                height: 20,
                byte_size: 1,
                original_name: "outside.png".into(),
                imported_at: now_rfc3339(),
                applied_at: None,
                thumbnail_path: None,
            }],
        };
        store.save_history(&history).expect("history");
        assert!(matches!(
            store.load_asset("slot-1", "asset-1"),
            Err(StudioError::ImageCorrupt)
        ));
        let _ = fs::remove_file(outside);
        let _ = fs::remove_dir_all(store.root());
    }
}
