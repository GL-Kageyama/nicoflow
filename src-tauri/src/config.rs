use std::collections::HashSet;
use std::fs;
use std::fs::File;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use thiserror::Error;

pub const CURRENT_VERSION: u32 = 2;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("設定ディレクトリを作成できません: {0}")]
    Directory(#[source] std::io::Error),
    #[error("設定ファイルを読み書きできません: {0}")]
    Io(#[source] std::io::Error),
    #[error("設定 JSON が不正です: {0}")]
    Json(#[source] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FieldError {
    pub path: String,
    pub message: String,
}

impl FieldError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub version: u32,
    pub source: SourceConfig,
    pub overlay: OverlayConfig,
    pub superchat: SuperchatConfig,
    pub membership: MembershipConfig,
    pub commands: CommandConfig,
    pub filter: FilterConfig,
    pub server: ServerConfig,
    pub obs: ObsConfig,
    pub studio: StudioConfig,
    pub app: AppConfig,
}

impl Default for Config {
    fn default() -> Self {
        let mut source = SourceConfig::default();
        source.url.clear();
        Self {
            version: CURRENT_VERSION,
            source,
            overlay: OverlayConfig::default(),
            superchat: SuperchatConfig::default(),
            membership: MembershipConfig::default(),
            commands: CommandConfig::default(),
            filter: FilterConfig::default(),
            server: ServerConfig::default(),
            obs: ObsConfig::default(),
            studio: StudioConfig::default(),
            app: AppConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct SourceConfig {
    pub kind: SourceKind,
    pub url: String,
    pub lang: String,
    pub replay_path: Option<String>,
}

impl Default for SourceConfig {
    fn default() -> Self {
        Self {
            kind: SourceKind::Innertube,
            url: String::new(),
            lang: "ja".into(),
            replay_path: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    Innertube,
    Mock,
    Replay,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct OverlayConfig {
    pub duration_ms: u64,
    pub base_size_ratio: f64,
    pub size_scale: SizeScale,
    pub line_gap: f64,
    pub opacity: f64,
    pub stroke_width: f64,
    pub show_author: ShowAuthor,
    pub lane_align: LaneAlign,
    pub max_on_screen: u32,
    pub spawn_per_second: f64,
    pub backlog_max: u32,
    pub overflow_policy: OverflowPolicy,
    pub auto_shrink_long: bool,
    pub top_margin_ratio: f64,
    pub bottom_margin_ratio: f64,
    pub palette: Palette,
    pub custom_color: String,
    #[serde(default = "default_font_family")]
    pub font_family: String,
    #[serde(default = "default_font_weight")]
    pub font_weight: u16,
    #[serde(default)]
    pub letter_spacing: f64,
}

fn default_font_family() -> String {
    "M PLUS 1p".into()
}

fn default_font_weight() -> u16 {
    700
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            duration_ms: 6000,
            base_size_ratio: 0.042,
            size_scale: SizeScale::default(),
            line_gap: 0.18,
            opacity: 1.0,
            stroke_width: 0.05,
            show_author: ShowAuthor::None,
            lane_align: LaneAlign::Top,
            max_on_screen: 120,
            spawn_per_second: 12.0,
            backlog_max: 50,
            overflow_policy: OverflowPolicy::DropOldest,
            auto_shrink_long: true,
            top_margin_ratio: 0.0,
            bottom_margin_ratio: 0.0,
            palette: Palette::White,
            custom_color: "#ffffff".into(),
            font_family: default_font_family(),
            font_weight: default_font_weight(),
            letter_spacing: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct SizeScale {
    pub small: f64,
    pub medium: f64,
    pub big: f64,
}

impl Default for SizeScale {
    fn default() -> Self {
        Self {
            small: 0.66,
            medium: 1.0,
            big: 1.6,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ShowAuthor {
    None,
    Inline,
    Prefix,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LaneAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum OverflowPolicy {
    DropOldest,
    Burst,
    Queue,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Palette {
    White,
    Nico,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct SuperchatConfig {
    pub mode: SuperchatMode,
    pub max_pin_ms: u64,
    pub max_pins: u32,
}

impl Default for SuperchatConfig {
    fn default() -> Self {
        Self {
            mode: SuperchatMode::Pin,
            max_pin_ms: 60_000,
            max_pins: 3,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SuperchatMode {
    Pin,
    Scroll,
    Off,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct MembershipConfig {
    pub show: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct CommandConfig {
    pub enabled: bool,
    pub prefix: String,
    pub allow: Vec<String>,
}

impl Default for CommandConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            prefix: "/".into(),
            allow: [
                "big", "small", "ue", "shita", "naka", "red", "blue", "green", "yellow", "purple",
                "cyan", "white", "black", "@",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct FilterConfig {
    pub ng_words: Vec<String>,
    pub ng_users: Vec<String>,
    pub max_length: usize,
    pub same_user_cooldown_ms: u64,
    pub drop_system_messages: bool,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            ng_words: Vec::new(),
            ng_users: Vec::new(),
            max_length: 200,
            same_user_cooldown_ms: 0,
            drop_system_messages: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct ServerConfig {
    pub port: u16,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self { port: 8787 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct ObsConfig {
    pub auto_setup: bool,
    pub source_name: String,
}

impl Default for ObsConfig {
    fn default() -> Self {
        Self {
            auto_setup: true,
            source_name: "NicoFlow".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct StudioConfig {
    pub enabled: bool,
    pub launch_obs: bool,
    pub hide_obs_when_ready: bool,
    pub scene_collection: Option<String>,
    pub scene_name: Option<String>,
    pub retain_image_versions: u8,
    pub image_slots: Vec<ImageSlotConfig>,
}

impl Default for StudioConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            launch_obs: true,
            hide_obs_when_ready: true,
            scene_collection: None,
            scene_name: None,
            retain_image_versions: 5,
            image_slots: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ImageSlotConfig {
    pub id: String,
    pub label: String,
    pub source_name: String,
    pub scene_name: String,
    pub mode: ImageSlotMode,
    pub fit: ImageFit,
    pub manage_transform: bool,
    pub current_asset_id: Option<String>,
    pub transform_snapshot: Option<ObsTransformSnapshot>,
}

impl Default for ImageSlotConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            source_name: String::new(),
            scene_name: String::new(),
            mode: ImageSlotMode::Managed,
            fit: ImageFit::Contain,
            manage_transform: true,
            current_asset_id: None,
            transform_snapshot: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImageSlotMode {
    #[default]
    Managed,
    Bound,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImageFit {
    #[default]
    Contain,
    Cover,
    Stretch,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ObsTransformSnapshot {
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
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct AppConfig {
    pub launch_at_login: bool,
    pub auto_connect: bool,
    pub log_comments: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            launch_at_login: false,
            auto_connect: true,
            log_comments: false,
        }
    }
}

pub fn path() -> PathBuf {
    ProjectDirs::from("", "", "NicoFlow")
        .map(|dirs| dirs.config_dir().join("config.json"))
        .unwrap_or_else(|| PathBuf::from("config.json"))
}

pub fn load() -> (Config, Vec<String>, bool) {
    load_from_checked(&path())
}

pub fn load_from(path: &Path) -> (Config, Vec<String>) {
    let (config, warnings, _) = load_from_checked(path);
    (config, warnings)
}

fn load_from_checked(path: &Path) -> (Config, Vec<String>, bool) {
    if !path.exists() {
        let config = Config::default();
        let mut warnings = Vec::new();
        if let Err(error) = save_to(path, &config) {
            warnings.push(format!("既定設定を保存できませんでした: {error}"));
        }
        return (config, warnings, false);
    }

    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return (
                Config::default(),
                vec![format!("設定を読み込めませんでした: {error}")],
                false,
            )
        }
    };
    let mut raw = match serde_json::from_slice::<Value>(&bytes) {
        Ok(raw) => raw,
        Err(error) => {
            backup(path);
            return (
                Config::default(),
                vec![format!("設定 JSON が壊れていたため初期化しました: {error}")],
                false,
            );
        }
    };
    let removed_legacy_token = remove_legacy_token(&mut raw);
    let raw_version = raw.get("version").and_then(Value::as_u64).unwrap_or(0);
    if raw_version > u64::from(CURRENT_VERSION) {
        let _ = backup_value(path, &raw);
        return (
            Config::default(),
            vec![format!(
                "未知の設定バージョン {raw_version} のため読み込みを拒否しました。設定ファイルは上書きしていません。"
            )],
            true,
        );
    }
    let needs_migration = raw_version < u64::from(CURRENT_VERSION);
    let migrated = migrate(raw.clone());
    let mut warnings = unknown_keys(&migrated);
    match serde_json::from_value::<Config>(migrated) {
        Ok(config) => {
            if let Err(errors) = validate(&config) {
                let _ = backup_value(path, &raw);
                let messages = errors
                    .into_iter()
                    .map(|error| format!("{}: {}", error.path, error.message))
                    .collect();
                (Config::default(), messages, false)
            } else {
                if needs_migration || removed_legacy_token {
                    let backup_path = path.with_extension(format!("v{raw_version}.bak"));
                    if let Err(error) = write_json(&backup_path, &raw) {
                        warnings.push(format!(
                            "移行前の設定バックアップを作成できませんでした: {error}"
                        ));
                    }
                    if let Err(error) = save_to(path, &config) {
                        warnings.push(format!("移行後の設定を保存できませんでした: {error}"));
                    }
                }
                (config, warnings, false)
            }
        }
        Err(error) => {
            let _ = backup_value(path, &raw);
            warnings.push(format!("設定の型が不正なため初期化しました: {error}"));
            (Config::default(), warnings, false)
        }
    }
}

pub fn save(config: &Config) -> Result<(), ConfigError> {
    save_to(&path(), config)
}

pub fn save_to(path: &Path, config: &Config) -> Result<(), ConfigError> {
    let parent = path.parent().ok_or_else(|| {
        ConfigError::Directory(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "設定パスに親ディレクトリがありません",
        ))
    })?;
    fs::create_dir_all(parent).map_err(ConfigError::Directory)?;
    let bytes = serde_json::to_vec_pretty(config).map_err(ConfigError::Json)?;
    let temporary = path.with_extension("json.tmp");
    {
        use std::io::Write;
        let mut file = File::create(&temporary).map_err(ConfigError::Io)?;
        file.write_all(&bytes).map_err(ConfigError::Io)?;
        file.sync_all().map_err(ConfigError::Io)?;
    }
    fs::rename(&temporary, path).map_err(ConfigError::Io)?;
    if let Ok(directory) = File::open(parent) {
        let _ = directory.sync_all();
    }
    Ok(())
}

pub fn validate(config: &Config) -> Result<(), Vec<FieldError>> {
    let mut errors = Vec::new();
    let overlay = &config.overlay;
    range_u64(
        &mut errors,
        "overlay.durationMs",
        overlay.duration_ms,
        3000,
        12000,
    );
    range_f64(
        &mut errors,
        "overlay.baseSizeRatio",
        overlay.base_size_ratio,
        0.02,
        0.08,
    );
    range_f64(
        &mut errors,
        "overlay.sizeScale.small",
        overlay.size_scale.small,
        0.4,
        2.0,
    );
    range_f64(
        &mut errors,
        "overlay.sizeScale.medium",
        overlay.size_scale.medium,
        0.4,
        2.0,
    );
    range_f64(
        &mut errors,
        "overlay.sizeScale.big",
        overlay.size_scale.big,
        0.4,
        2.0,
    );
    range_f64(&mut errors, "overlay.lineGap", overlay.line_gap, 0.0, 0.6);
    range_f64(&mut errors, "overlay.opacity", overlay.opacity, 0.2, 1.0);
    range_f64(
        &mut errors,
        "overlay.strokeWidth",
        overlay.stroke_width,
        0.0,
        0.12,
    );
    range_u32(
        &mut errors,
        "overlay.maxOnScreen",
        overlay.max_on_screen,
        10,
        300,
    );
    range_f64(
        &mut errors,
        "overlay.spawnPerSecond",
        overlay.spawn_per_second,
        2.0,
        40.0,
    );
    range_u32(
        &mut errors,
        "overlay.backlogMax",
        overlay.backlog_max,
        5,
        500,
    );
    range_f64(
        &mut errors,
        "overlay.topMarginRatio",
        overlay.top_margin_ratio,
        0.0,
        0.3,
    );
    range_f64(
        &mut errors,
        "overlay.bottomMarginRatio",
        overlay.bottom_margin_ratio,
        0.0,
        0.3,
    );
    if !is_hex_color(&overlay.custom_color) {
        errors.push(FieldError::new(
            "overlay.customColor",
            "#rrggbb 形式で指定してください",
        ));
    }
    range_u64(
        &mut errors,
        "superchat.maxPinMs",
        config.superchat.max_pin_ms,
        6000,
        300000,
    );
    range_u32(
        &mut errors,
        "superchat.maxPins",
        config.superchat.max_pins,
        1,
        5,
    );
    if config.commands.prefix.chars().count() != 1 {
        errors.push(FieldError::new(
            "commands.prefix",
            "1 文字で指定してください",
        ));
    }
    if config.filter.ng_words.len() > 500 {
        errors.push(FieldError::new(
            "filter.ngWords",
            "500 件以下にしてください",
        ));
    }
    if config.filter.ng_users.len() > 500 {
        errors.push(FieldError::new(
            "filter.ngUsers",
            "500 件以下にしてください",
        ));
    }
    if !(1..=500).contains(&config.filter.max_length) {
        errors.push(FieldError::new(
            "filter.maxLength",
            "1〜500 文字にしてください",
        ));
    }
    range_u64(
        &mut errors,
        "filter.sameUserCooldownMs",
        config.filter.same_user_cooldown_ms,
        0,
        60000,
    );
    if !(1024..=65535).contains(&config.server.port) {
        errors.push(FieldError::new(
            "server.port",
            "1024〜65535 で指定してください",
        ));
    }
    if config.obs.source_name.trim().is_empty() {
        errors.push(FieldError::new("obs.sourceName", "空にできません"));
    }
    if !(1..=20).contains(&config.studio.retain_image_versions) {
        errors.push(FieldError::new(
            "studio.retainImageVersions",
            "1〜20 の範囲で指定してください",
        ));
    }
    if config.studio.image_slots.len() > 16 {
        errors.push(FieldError::new(
            "studio.imageSlots",
            "16 件以下にしてください",
        ));
    }
    let mut slot_ids = HashSet::new();
    let mut source_names = HashSet::new();
    for (index, slot) in config.studio.image_slots.iter().enumerate() {
        let prefix = format!("studio.imageSlots[{index}]");
        if slot.id.is_empty()
            || slot.id.len() > 64
            || !slot
                .id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        {
            errors.push(FieldError::new(
                format!("{prefix}.id"),
                "英数字・ハイフン・アンダースコアの 1〜64 文字にしてください",
            ));
        } else if !slot_ids.insert(slot.id.clone()) {
            errors.push(FieldError::new(
                format!("{prefix}.id"),
                "スロット ID が重複しています",
            ));
        }
        if slot.source_name.trim().is_empty() {
            errors.push(FieldError::new(
                format!("{prefix}.sourceName"),
                "空にできません",
            ));
        } else if !source_names.insert(slot.source_name.clone()) {
            errors.push(FieldError::new(
                format!("{prefix}.sourceName"),
                "OBS ソース名が重複しています",
            ));
        }
        if slot.scene_name.trim().is_empty() {
            errors.push(FieldError::new(
                format!("{prefix}.sceneName"),
                "空にできません",
            ));
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

pub fn merge_patch(base: &Config, patch: &Value) -> Result<Config, Vec<FieldError>> {
    let mut target = serde_json::to_value(base).map_err(|error| {
        vec![FieldError::new(
            "config",
            format!("設定変換に失敗しました: {error}"),
        )]
    })?;
    apply_merge_patch(&mut target, patch);
    let next = serde_json::from_value::<Config>(target)
        .map_err(|error| vec![FieldError::new("config", error.to_string())])?;
    validate(&next)?;
    Ok(next)
}

pub fn migrate(raw: Value) -> Value {
    let mut value = raw;
    if let Some(object) = value.as_object_mut() {
        let version = object.get("version").and_then(Value::as_u64).unwrap_or(0);
        if version < CURRENT_VERSION as u64 {
            object.insert("version".into(), json!(CURRENT_VERSION));
        }
    }
    remove_legacy_token(&mut value);
    value
}

fn remove_legacy_token(value: &mut Value) -> bool {
    value
        .get_mut("server")
        .and_then(Value::as_object_mut)
        .and_then(|server| server.remove("token"))
        .is_some()
}

fn apply_merge_patch(target: &mut Value, patch: &Value) {
    match patch {
        Value::Object(patch_object) => {
            if !target.is_object() {
                *target = Value::Object(Map::new());
            }
            let target_object = target.as_object_mut().expect("object was inserted");
            for (key, value) in patch_object {
                if value.is_null() {
                    target_object.remove(key);
                } else {
                    apply_merge_patch(
                        target_object.entry(key.clone()).or_insert(Value::Null),
                        value,
                    );
                }
            }
        }
        _ => *target = patch.clone(),
    }
}

fn known_top_level() -> &'static [&'static str] {
    &[
        "version",
        "source",
        "overlay",
        "superchat",
        "membership",
        "commands",
        "filter",
        "server",
        "obs",
        "studio",
        "app",
    ]
}

fn unknown_keys(value: &Value) -> Vec<String> {
    let Some(object) = value.as_object() else {
        return Vec::new();
    };
    object
        .keys()
        .filter(|key| !known_top_level().contains(&key.as_str()))
        .map(|key| format!("未知の設定キーを無視しました: {key}"))
        .collect()
}

fn backup(path: &Path) {
    let backup = path.with_extension("json.bak");
    let _ = fs::copy(path, backup);
}

fn backup_value(path: &Path, value: &Value) -> std::io::Result<()> {
    let backup = path.with_extension("json.bak");
    write_json(&backup, value)
}

fn write_json(path: &Path, value: &Value) -> std::io::Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?;
    fs::write(path, bytes)
}

fn range_u64(errors: &mut Vec<FieldError>, path: &str, value: u64, minimum: u64, maximum: u64) {
    if !(minimum..=maximum).contains(&value) {
        errors.push(FieldError::new(
            path,
            format!("{minimum}〜{maximum} の範囲で指定してください"),
        ));
    }
}

fn range_u32(errors: &mut Vec<FieldError>, path: &str, value: u32, minimum: u32, maximum: u32) {
    if !(minimum..=maximum).contains(&value) {
        errors.push(FieldError::new(
            path,
            format!("{minimum}〜{maximum} の範囲で指定してください"),
        ));
    }
}

fn range_f64(errors: &mut Vec<FieldError>, path: &str, value: f64, minimum: f64, maximum: f64) {
    if !value.is_finite() || !(minimum..=maximum).contains(&value) {
        errors.push(FieldError::new(
            path,
            format!("{minimum}〜{maximum} の範囲で指定してください"),
        ));
    }
}

fn is_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!("nicoflow-{name}-{nonce}.json"))
    }

    #[test]
    fn defaults_match_design_values() {
        let config = Config::default();
        assert_eq!(config.version, CURRENT_VERSION);
        assert_eq!(config.overlay.duration_ms, 6000);
        assert_eq!(config.overlay.base_size_ratio, 0.042);
        assert_eq!(config.overlay.spawn_per_second, 12.0);
        assert_eq!(config.overlay.overflow_policy, OverflowPolicy::DropOldest);
        assert_eq!(config.server.port, 8787);
        assert!(!config.app.launch_at_login);
    }

    #[test]
    fn saves_and_loads_configuration() {
        let path = temp_path("roundtrip");
        let mut config = Config::default();
        config.overlay.duration_ms = 8000;
        save_to(&path, &config).expect("save");
        let (loaded, warnings) = load_from(&path);
        assert!(warnings.is_empty());
        assert_eq!(loaded.overlay.duration_ms, 8000);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn corrupt_json_is_backed_up_and_defaults_are_loaded() {
        let path = temp_path("corrupt");
        fs::write(&path, b"{broken").expect("write");
        let (config, warnings) = load_from(&path);
        assert_eq!(config.version, CURRENT_VERSION);
        assert!(warnings[0].contains("壊れていた"));
        assert!(path.with_extension("json.bak").exists());
        let _ = fs::remove_file(path.with_extension("json.bak"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn wrong_field_type_is_backed_up() {
        let path = temp_path("wrong-type");
        fs::write(&path, br#"{"overlay":{"durationMs":"fast"}}"#).expect("write");
        let (_, warnings) = load_from(&path);
        assert!(warnings[0].contains("型が不正"));
        assert!(path.with_extension("json.bak").exists());
        let _ = fs::remove_file(path.with_extension("json.bak"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn version_zero_is_migrated() {
        let migrated = migrate(json!({"version": 0, "overlay": {}}));
        assert_eq!(migrated["version"], CURRENT_VERSION);
    }

    #[test]
    fn unknown_top_level_key_is_ignored_with_warning() {
        let path = temp_path("unknown");
        fs::write(&path, br#"{"version":1,"foo":1}"#).expect("write");
        let (config, warnings) = load_from(&path);
        assert_eq!(config.version, CURRENT_VERSION);
        assert!(warnings[0].contains("foo"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn merge_patch_applies_nested_values() {
        let config = Config::default();
        let changed = merge_patch(
            &config,
            &json!({"overlay":{"durationMs":9000,"opacity":0.5},"unknown":1}),
        )
        .expect("patch");
        assert_eq!(changed.overlay.duration_ms, 9000);
        assert_eq!(changed.overlay.opacity, 0.5);
    }

    #[test]
    fn merge_patch_rejects_out_of_range_values() {
        let errors = merge_patch(&Config::default(), &json!({"overlay":{"durationMs":1000}}))
            .expect_err("range error");
        assert_eq!(errors[0].path, "overlay.durationMs");
    }

    #[test]
    fn v1_is_migrated_without_losing_existing_values() {
        let path = temp_path("migration");
        fs::write(
            &path,
            br#"{"version":1,"overlay":{"durationMs":9000},"obs":{"autoSetup":false,"sourceName":"Existing"},"server":{"port":8787,"token":"legacy-value"}}"#,
        )
        .expect("write");
        let (config, warnings) = load_from(&path);
        assert!(warnings.is_empty());
        assert_eq!(config.version, 2);
        assert_eq!(config.overlay.duration_ms, 9000);
        assert_eq!(config.obs.source_name, "Existing");
        assert!(!config.studio.enabled);
        let persisted: Value =
            serde_json::from_slice(&fs::read(&path).expect("read migrated")).expect("json");
        assert_eq!(persisted["version"], 2);
        assert_eq!(persisted["studio"]["enabled"], false);
        assert!(persisted["server"].get("token").is_none());
        assert!(path.with_extension("v1.bak").exists());
        let backup: Value =
            serde_json::from_slice(&fs::read(path.with_extension("v1.bak")).expect("read backup"))
                .expect("backup json");
        assert!(backup["server"].get("token").is_none());
        let _ = fs::remove_file(path.with_extension("v1.bak"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn v2_legacy_overlay_token_is_removed_and_not_backed_up() {
        let path = temp_path("legacy-token");
        fs::write(
            &path,
            br#"{"version":2,"overlay":{"durationMs":7000},"server":{"port":8787,"token":"legacy-value"}}"#,
        )
        .expect("write");
        let (config, warnings) = load_from(&path);
        assert!(warnings.is_empty());
        assert_eq!(config.overlay.duration_ms, 7000);
        let persisted: Value =
            serde_json::from_slice(&fs::read(&path).expect("read sanitized")).expect("json");
        assert!(persisted["server"].get("token").is_none());
        let backup_path = path.with_extension("v2.bak");
        let backup: Value =
            serde_json::from_slice(&fs::read(&backup_path).expect("read backup")).expect("json");
        assert!(backup["server"].get("token").is_none());
        let _ = fs::remove_file(backup_path);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn future_version_is_rejected_without_overwriting() {
        let path = temp_path("future");
        let original = br#"{"version":99,"overlay":{"durationMs":9000}}"#;
        fs::write(&path, original).expect("write");
        let (config, warnings, read_only) = load_from_checked(&path);
        assert_eq!(config.version, CURRENT_VERSION);
        assert!(warnings[0].contains("未知の設定バージョン"));
        assert!(read_only);
        assert_eq!(fs::read(&path).expect("read"), original);
        assert!(path.with_extension("json.bak").exists());
        let _ = fs::remove_file(path.with_extension("json.bak"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn studio_settings_are_validated() {
        let mut config = Config::default();
        config.studio.retain_image_versions = 0;
        config.studio.image_slots = vec![
            ImageSlotConfig {
                id: "../unsafe".into(),
                source_name: "one".into(),
                scene_name: "scene".into(),
                ..ImageSlotConfig::default()
            },
            ImageSlotConfig {
                id: "duplicate".into(),
                source_name: "two".into(),
                scene_name: "scene".into(),
                ..ImageSlotConfig::default()
            },
            ImageSlotConfig {
                id: "duplicate".into(),
                source_name: "three".into(),
                scene_name: "scene".into(),
                ..ImageSlotConfig::default()
            },
        ];
        let errors = validate(&config).expect_err("invalid studio config");
        assert!(errors
            .iter()
            .any(|error| error.path == "studio.retainImageVersions"));
        assert!(errors
            .iter()
            .any(|error| error.path == "studio.imageSlots[0].id"));
        assert!(errors
            .iter()
            .any(|error| error.path == "studio.imageSlots[2].id"));
    }

    #[test]
    fn studio_rejects_duplicate_obs_source_names() {
        let mut config = Config::default();
        config.studio.image_slots = vec![
            ImageSlotConfig {
                id: "slot-1".into(),
                source_name: "NicoFlow Image - Main".into(),
                scene_name: "scene".into(),
                ..ImageSlotConfig::default()
            },
            ImageSlotConfig {
                id: "slot-2".into(),
                source_name: "NicoFlow Image - Main".into(),
                scene_name: "another-scene".into(),
                ..ImageSlotConfig::default()
            },
        ];

        let errors = validate(&config).expect_err("duplicate source must be rejected");
        assert!(errors.iter().any(|error| {
            error.path == "studio.imageSlots[1].sourceName" && error.message.contains("重複")
        }));
    }

    #[test]
    fn studio_retention_accepts_one_through_twenty() {
        for retain in 1..=20 {
            let mut config = Config::default();
            config.studio.retain_image_versions = retain;
            validate(&config).expect("valid retention");
        }
        let mut config = Config::default();
        config.studio.retain_image_versions = 21;
        let errors = validate(&config).expect_err("retention above limit");
        assert!(errors
            .iter()
            .any(|error| error.path == "studio.retainImageVersions"));
    }
}
