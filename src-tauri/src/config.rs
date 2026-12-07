use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use thiserror::Error;

pub const CURRENT_VERSION: u32 = 1;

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct MembershipConfig {
    pub show: bool,
}

impl Default for MembershipConfig {
    fn default() -> Self {
        Self { show: false }
    }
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
    pub token: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            port: 8787,
            token: generate_token(),
        }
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

pub fn load() -> (Config, Vec<String>) {
    load_from(&path())
}

pub fn load_from(path: &Path) -> (Config, Vec<String>) {
    if !path.exists() {
        let config = Config::default();
        let mut warnings = Vec::new();
        if let Err(error) = save_to(path, &config) {
            warnings.push(format!("既定設定を保存できませんでした: {error}"));
        }
        return (config, warnings);
    }

    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return (
                Config::default(),
                vec![format!("設定を読み込めませんでした: {error}")],
            )
        }
    };
    let raw = match serde_json::from_slice::<Value>(&bytes) {
        Ok(raw) => raw,
        Err(error) => {
            backup(path);
            return (
                Config::default(),
                vec![format!("設定 JSON が壊れていたため初期化しました: {error}")],
            );
        }
    };
    let migrated = migrate(raw);
    let mut warnings = unknown_keys(&migrated);
    match serde_json::from_value::<Config>(migrated) {
        Ok(config) => {
            if let Err(errors) = validate(&config) {
                backup(path);
                let messages = errors
                    .into_iter()
                    .map(|error| format!("{}: {}", error.path, error.message))
                    .collect();
                (Config::default(), messages)
            } else {
                (config, warnings)
            }
        }
        Err(error) => {
            backup(path);
            warnings.push(format!("設定の型が不正なため初期化しました: {error}"));
            (Config::default(), warnings)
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
    fs::write(&temporary, bytes).map_err(ConfigError::Io)?;
    fs::rename(temporary, path).map_err(ConfigError::Io)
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
    if config.server.token.is_empty() {
        errors.push(FieldError::new("server.token", "空にできません"));
    }
    if config.obs.source_name.trim().is_empty() {
        errors.push(FieldError::new("obs.sourceName", "空にできません"));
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
    value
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

fn generate_token() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let mut output = String::with_capacity(64);
    for index in 0..4 {
        let state = RandomState::new();
        let mut hasher = state.build_hasher();
        hasher.write_u128(now);
        hasher.write_u32(std::process::id());
        hasher.write_usize(index);
        output.push_str(&format!("{:016x}", hasher.finish()));
    }
    output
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
        assert_eq!(config.version, 1);
        assert_eq!(config.overlay.duration_ms, 6000);
        assert_eq!(config.overlay.base_size_ratio, 0.042);
        assert_eq!(config.overlay.spawn_per_second, 12.0);
        assert_eq!(config.overlay.overflow_policy, OverflowPolicy::DropOldest);
        assert_eq!(config.server.port, 8787);
        assert_eq!(config.server.token.len(), 64);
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
        assert_eq!(migrated["version"], 1);
    }

    #[test]
    fn unknown_top_level_key_is_ignored_with_warning() {
        let path = temp_path("unknown");
        fs::write(&path, br#"{"version":1,"foo":1}"#).expect("write");
        let (config, warnings) = load_from(&path);
        assert_eq!(config.version, 1);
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
        assert_eq!(changed.server.token, config.server.token);
    }

    #[test]
    fn merge_patch_rejects_out_of_range_values() {
        let errors = merge_patch(&Config::default(), &json!({"overlay":{"durationMs":1000}}))
            .expect_err("range error");
        assert_eq!(errors[0].path, "overlay.durationMs");
    }
}
