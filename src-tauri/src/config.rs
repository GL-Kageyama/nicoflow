use std::collections::HashSet;
use std::fs;
use std::fs::File;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use thiserror::Error;

pub const CURRENT_VERSION: u32 = 3;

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
    pub video: VideoConfig,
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
            video: VideoConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct VideoConfig {
    pub enabled: bool,
    pub disable_requested: bool,
    pub consent_version: Option<String>,
    pub consented_at: Option<String>,
    pub purpose: Option<VideoPurpose>,
    pub base_scene: Option<ObsSceneRef>,
    pub wrapper_scene: Option<ObsSceneRef>,
    pub primary: Option<ObsManagedSourceRef>,
    pub camera_overlay: Option<ObsManagedSourceRef>,
    pub microphone: Option<ObsManagedSourceRef>,
    pub camera_overlay_preset: CameraOverlayPreset,
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            disable_requested: false,
            consent_version: None,
            consented_at: None,
            purpose: None,
            base_scene: None,
            wrapper_scene: None,
            primary: None,
            camera_overlay: None,
            microphone: None,
            camera_overlay_preset: CameraOverlayPreset::BottomRight,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObsSceneRef {
    pub uuid: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObsManagedSourceRef {
    pub uuid: String,
    pub name: String,
    pub kind: VideoSourceKind,
    pub role: VideoSourceRole,
    pub ownership: SourceOwnership,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VideoPurpose {
    Camera,
    Display,
    Window,
    Game,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VideoSourceKind {
    Camera,
    Display,
    Window,
    Game,
    Microphone,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VideoSourceRole {
    Primary,
    CameraOverlay,
    Microphone,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceOwnership {
    Managed,
    Bound,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CameraOverlayPreset {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ImageSlotConfig {
    pub id: String,
    pub label: String,
    pub source_name: String,
    pub source_uuid: Option<String>,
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
            source_uuid: None,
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
    if let Some(path) = std::env::var_os("NICOFLOW_CONFIG_PATH") {
        return PathBuf::from(path);
    }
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
    let mut image_source_uuids = HashSet::new();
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
        if let Some(source_uuid) = slot.source_uuid.as_deref() {
            validate_uuid(&mut errors, &format!("{prefix}.sourceUuid"), source_uuid);
            if !image_source_uuids.insert(source_uuid) {
                errors.push(FieldError::new(
                    format!("{prefix}.sourceUuid"),
                    "画像ソース UUID が重複しています",
                ));
            }
        }
    }

    validate_video_config(&mut errors, &config.studio.video);

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_video_config(errors: &mut Vec<FieldError>, video: &VideoConfig) {
    if video.disable_requested && !video.enabled {
        errors.push(FieldError::new(
            "studio.video.disableRequested",
            "enabled=false では構成復帰待ちにできません",
        ));
    }
    for (path, value) in [
        (
            "studio.video.consentVersion",
            video.consent_version.as_deref(),
        ),
        ("studio.video.consentedAt", video.consented_at.as_deref()),
    ] {
        if let Some(value) = value {
            if value.is_empty() || value.chars().count() > 64 || value.chars().any(char::is_control)
            {
                errors.push(FieldError::new(
                    path,
                    "制御文字を含まない 1〜64 文字にしてください",
                ));
            }
        }
    }

    let mut scene_uuids = HashSet::new();
    if let Some(scene) = &video.base_scene {
        validate_scene_ref(errors, "studio.video.baseScene", scene);
        if !scene_uuids.insert(scene.uuid.as_str()) {
            errors.push(FieldError::new(
                "studio.video.baseScene.uuid",
                "scene UUID が重複しています",
            ));
        }
    }
    if let Some(scene) = &video.wrapper_scene {
        validate_scene_ref(errors, "studio.video.wrapperScene", scene);
        if !scene_uuids.insert(scene.uuid.as_str()) {
            errors.push(FieldError::new(
                "studio.video.wrapperScene.uuid",
                "base scene と wrapper scene に同じ UUID は指定できません",
            ));
        }
    }

    let mut source_uuids = HashSet::new();
    for (path, source) in [
        ("studio.video.primary", video.primary.as_ref()),
        ("studio.video.cameraOverlay", video.camera_overlay.as_ref()),
        ("studio.video.microphone", video.microphone.as_ref()),
    ] {
        let Some(source) = source else {
            continue;
        };
        validate_managed_source(errors, path, source);
        if !source_uuids.insert(source.uuid.as_str()) {
            errors.push(FieldError::new(
                format!("{path}.uuid"),
                "Managed source UUID が重複しています",
            ));
        }
    }

    if let Some(primary) = &video.primary {
        if primary.role != VideoSourceRole::Primary {
            errors.push(FieldError::new(
                "studio.video.primary.role",
                "primary source の role は primary にしてください",
            ));
        }
        match video.purpose {
            Some(purpose) if source_kind_matches_purpose(primary.kind, purpose) => {}
            Some(_) => errors.push(FieldError::new(
                "studio.video.primary.kind",
                "purpose と primary source kind が一致しません",
            )),
            None => errors.push(FieldError::new(
                "studio.video.purpose",
                "primary source を選ぶには purpose が必要です",
            )),
        }
    }

    if let Some(overlay) = &video.camera_overlay {
        if overlay.role != VideoSourceRole::CameraOverlay {
            errors.push(FieldError::new(
                "studio.video.cameraOverlay.role",
                "camera overlay の role は camera_overlay にしてください",
            ));
        }
        if overlay.kind != VideoSourceKind::Camera {
            errors.push(FieldError::new(
                "studio.video.cameraOverlay.kind",
                "camera overlay は camera kind だけを指定できます",
            ));
        }
        if video.purpose.is_none() {
            errors.push(FieldError::new(
                "studio.video.purpose",
                "camera overlay を選ぶには purpose が必要です",
            ));
        } else if video.purpose == Some(VideoPurpose::Camera) {
            errors.push(FieldError::new(
                "studio.video.cameraOverlay",
                "camera purpose では camera overlay を追加できません",
            ));
        }
    }

    if let Some(microphone) = &video.microphone {
        if microphone.role != VideoSourceRole::Microphone {
            errors.push(FieldError::new(
                "studio.video.microphone.role",
                "microphone source の role は microphone にしてください",
            ));
        }
        if microphone.kind != VideoSourceKind::Microphone {
            errors.push(FieldError::new(
                "studio.video.microphone.kind",
                "microphone は microphone kind だけを指定できます",
            ));
        }
    }
}

fn validate_scene_ref(errors: &mut Vec<FieldError>, path: &str, scene: &ObsSceneRef) {
    validate_uuid(errors, &format!("{path}.uuid"), &scene.uuid);
    validate_display_name(errors, &format!("{path}.name"), &scene.name);
}

fn validate_managed_source(errors: &mut Vec<FieldError>, path: &str, source: &ObsManagedSourceRef) {
    validate_uuid(errors, &format!("{path}.uuid"), &source.uuid);
    validate_display_name(errors, &format!("{path}.name"), &source.name);
}

fn validate_uuid(errors: &mut Vec<FieldError>, path: &str, value: &str) {
    if value.is_empty() || value.chars().count() > 128 || uuid::Uuid::parse_str(value).is_err() {
        errors.push(FieldError::new(path, "UUID 形式で指定してください"));
    }
}

fn validate_display_name(errors: &mut Vec<FieldError>, path: &str, value: &str) {
    let length = value.chars().count();
    if value.trim().is_empty() || length > 200 || value.chars().any(char::is_control) {
        errors.push(FieldError::new(
            path,
            "制御文字を含まない 1〜200 文字にしてください",
        ));
    }
}

fn source_kind_matches_purpose(kind: VideoSourceKind, purpose: VideoPurpose) -> bool {
    matches!(
        (kind, purpose),
        (VideoSourceKind::Camera, VideoPurpose::Camera)
            | (VideoSourceKind::Display, VideoPurpose::Display)
            | (VideoSourceKind::Window, VideoPurpose::Window)
            | (VideoSourceKind::Game, VideoPurpose::Game)
    )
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
    let mut version = value.get("version").and_then(Value::as_u64).unwrap_or(0);
    while version < u64::from(CURRENT_VERSION) {
        match version {
            0 | 1 => migrate_v1_to_v2(&mut value),
            2 => migrate_v2_to_v3(&mut value),
            _ => break,
        }
        version += 1;
        if let Some(object) = value.as_object_mut() {
            object.insert("version".into(), json!(version));
        }
    }
    remove_legacy_token(&mut value);
    value
}

fn migrate_v1_to_v2(value: &mut Value) {
    let Some(object) = value.as_object_mut() else {
        return;
    };
    object
        .entry("studio")
        .or_insert_with(|| serde_json::to_value(StudioConfig::default()).expect("studio default"));
}

fn migrate_v2_to_v3(value: &mut Value) {
    let Some(object) = value.as_object_mut() else {
        return;
    };
    let studio = object
        .entry("studio")
        .or_insert_with(|| json!({}))
        .as_object_mut();
    let Some(studio) = studio else {
        return;
    };
    studio
        .entry("video")
        .or_insert_with(|| serde_json::to_value(VideoConfig::default()).expect("video default"));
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
        assert!(!config.studio.video.enabled);
        assert_eq!(
            config.studio.video.camera_overlay_preset,
            CameraOverlayPreset::BottomRight
        );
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
        assert_eq!(config.version, 3);
        assert_eq!(config.overlay.duration_ms, 9000);
        assert_eq!(config.obs.source_name, "Existing");
        assert!(!config.studio.enabled);
        assert!(!config.studio.video.enabled);
        let persisted: Value =
            serde_json::from_slice(&fs::read(&path).expect("read migrated")).expect("json");
        assert_eq!(persisted["version"], 3);
        assert_eq!(persisted["studio"]["enabled"], false);
        assert_eq!(persisted["studio"]["video"]["enabled"], false);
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
            br#"{"version":2,"overlay":{"durationMs":7000},"studio":{"enabled":true,"imageSlots":[{"id":"main","sourceName":"NicoFlow Image","sceneName":"Scene","sourceUuid":null}]},"server":{"port":8787,"token":"legacy-value"}}"#,
        )
        .expect("write");
        let (config, warnings) = load_from(&path);
        assert!(warnings.is_empty());
        assert_eq!(config.version, 3);
        assert_eq!(config.overlay.duration_ms, 7000);
        assert!(config.studio.enabled);
        assert_eq!(config.studio.image_slots[0].source_uuid, None);
        assert!(!config.studio.video.enabled);
        let persisted: Value =
            serde_json::from_slice(&fs::read(&path).expect("read sanitized")).expect("json");
        assert_eq!(persisted["version"], 3);
        assert_eq!(persisted["studio"]["video"]["enabled"], false);
        assert_eq!(
            persisted["studio"]["imageSlots"][0]["sourceUuid"],
            Value::Null
        );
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
        let original = br#"{"version":4,"overlay":{"durationMs":9000}}"#;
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

    #[test]
    fn video_selection_validation_rejects_unsafe_combinations() {
        let mut config = Config::default();
        config.studio.video.enabled = false;
        config.studio.video.disable_requested = true;
        config.studio.video.purpose = Some(VideoPurpose::Display);
        config.studio.video.base_scene = Some(ObsSceneRef {
            uuid: "00000000-0000-4000-8000-000000000001".into(),
            name: "Base".into(),
        });
        config.studio.video.wrapper_scene = Some(ObsSceneRef {
            uuid: "00000000-0000-4000-8000-000000000001".into(),
            name: "Wrapper".into(),
        });
        config.studio.video.primary = Some(ObsManagedSourceRef {
            uuid: "00000000-0000-4000-8000-000000000002".into(),
            name: "Primary".into(),
            kind: VideoSourceKind::Camera,
            role: VideoSourceRole::CameraOverlay,
            ownership: SourceOwnership::Managed,
        });
        config.studio.video.microphone = Some(ObsManagedSourceRef {
            uuid: "00000000-0000-4000-8000-000000000002".into(),
            name: "Mic".into(),
            kind: VideoSourceKind::Display,
            role: VideoSourceRole::Primary,
            ownership: SourceOwnership::Managed,
        });

        let errors = validate(&config).expect_err("invalid video config");
        for path in [
            "studio.video.disableRequested",
            "studio.video.wrapperScene.uuid",
            "studio.video.primary.role",
            "studio.video.primary.kind",
            "studio.video.microphone.uuid",
            "studio.video.microphone.role",
            "studio.video.microphone.kind",
        ] {
            assert!(
                errors.iter().any(|error| error.path == path),
                "missing validation error for {path}: {errors:?}"
            );
        }
    }

    #[test]
    fn video_uuid_and_image_source_duplicates_are_rejected() {
        let mut config = Config::default();
        let shared_uuid = "00000000-0000-4000-8000-000000000010".to_string();
        config.studio.image_slots = vec![
            ImageSlotConfig {
                id: "main".into(),
                source_name: "Main".into(),
                source_uuid: Some(shared_uuid.clone()),
                scene_name: "Scene".into(),
                ..ImageSlotConfig::default()
            },
            ImageSlotConfig {
                id: "secondary".into(),
                source_name: "Secondary".into(),
                source_uuid: Some(shared_uuid),
                scene_name: "Scene".into(),
                ..ImageSlotConfig::default()
            },
        ];
        config.studio.video.microphone = Some(ObsManagedSourceRef {
            uuid: "not-a-uuid".into(),
            name: "Mic".into(),
            kind: VideoSourceKind::Microphone,
            role: VideoSourceRole::Microphone,
            ownership: SourceOwnership::Managed,
        });

        let errors = validate(&config).expect_err("invalid UUIDs");
        assert!(errors
            .iter()
            .any(|error| error.path == "studio.imageSlots[1].sourceUuid"));
        assert!(errors
            .iter()
            .any(|error| error.path == "studio.video.microphone.uuid"));
    }

    #[test]
    fn disabled_video_allows_incomplete_selection() {
        let mut config = Config::default();
        config.studio.video.purpose = Some(VideoPurpose::Window);
        validate(&config).expect("disabled video may preserve partial selection");
    }
}
