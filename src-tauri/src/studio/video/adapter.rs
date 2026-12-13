use crate::config::{VideoPurpose, VideoSourceKind, VideoSourceRole};
use serde_json::{json, Value};

pub const VIDEO_CONSENT_VERSION: &str = "2026-12-12";

pub const REQUIRED_VIDEO_REQUESTS: &[&str] = &[
    "GetVersion",
    "GetVideoSettings",
    "GetInputList",
    "GetInputKindList",
    "GetInputDefaultSettings",
    "GetInputSettings",
    "SetInputSettings",
    "CreateInput",
    "RemoveInput",
    "CreateScene",
    "RemoveScene",
    "GetSceneList",
    "GetSceneItemList",
    "GetGroupSceneItemList",
    "GetSceneItemSource",
    "CreateSceneItem",
    "RemoveSceneItem",
    "SetSceneItemIndex",
    "GetSceneItemTransform",
    "SetSceneItemTransform",
    "GetCurrentProgramScene",
    "SetCurrentProgramScene",
    "StartStream",
    "StopStream",
    "GetStreamStatus",
    "GetInputMute",
    "SetInputMute",
    "GetSourceScreenshot",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoInputAdapter {
    pub kind: &'static str,
    pub target_property: Option<&'static str>,
    pub property_catalog_safe: bool,
    pub disable_embedded_audio: bool,
    pub embedded_audio_setting: Option<&'static str>,
    pub window_game_capture: bool,
    pub hide_obs: bool,
}

impl VideoInputAdapter {
    pub fn apply_safe_settings(self, settings: &mut Value) {
        if !settings.is_object() {
            *settings = json!({});
        }
        let object = settings
            .as_object_mut()
            .expect("settings was normalized to an object");
        if let Some(setting) = self.embedded_audio_setting {
            object.insert(setting.into(), Value::Bool(false));
        }
        if self.window_game_capture {
            object.insert("capture_mode".into(), Value::String("window".into()));
            object.insert("capture_audio".into(), Value::Bool(false));
        }
        if self.hide_obs {
            object.insert("hide_obs".into(), Value::Bool(true));
        }
    }
}

pub fn required_video_requests() -> &'static [&'static str] {
    REQUIRED_VIDEO_REQUESTS
}

pub fn purpose_supported_on(purpose: VideoPurpose) -> bool {
    match purpose {
        VideoPurpose::Camera | VideoPurpose::Display | VideoPurpose::Window => true,
        VideoPurpose::Game => cfg!(target_os = "windows"),
    }
}

pub fn input_kind_for(purpose: VideoPurpose, role: VideoSourceRole) -> Option<VideoInputAdapter> {
    let (
        kind,
        target_property,
        property_catalog_safe,
        disable_embedded_audio,
        embedded_audio_setting,
        window_game_capture,
        hide_obs,
    ) = match role {
        VideoSourceRole::Primary => match (purpose, std::env::consts::OS) {
            (VideoPurpose::Camera, "macos") => (
                "macos-avcapture",
                Some("device"),
                true,
                true,
                Some("enable_audio"),
                false,
                false,
            ),
            (VideoPurpose::Display, "macos") => (
                "screen_capture",
                Some("display_uuid"),
                false,
                false,
                None,
                false,
                true,
            ),
            (VideoPurpose::Window, "macos") => (
                "screen_capture",
                Some("window"),
                false,
                false,
                None,
                false,
                true,
            ),
            (VideoPurpose::Game, "windows") => (
                "game_capture",
                Some("window"),
                false,
                false,
                None,
                true,
                false,
            ),
            (VideoPurpose::Camera, "windows") => (
                "dshow_input",
                Some("video_device_id"),
                true,
                true,
                None,
                false,
                false,
            ),
            (VideoPurpose::Display, "windows") => (
                "monitor_capture",
                Some("monitor_id"),
                true,
                false,
                None,
                false,
                false,
            ),
            (VideoPurpose::Window, "windows") => (
                "window_capture",
                Some("window"),
                true,
                false,
                None,
                false,
                false,
            ),
            _ => return None,
        },
        VideoSourceRole::CameraOverlay => match std::env::consts::OS {
            "macos" => (
                "macos-avcapture",
                Some("device"),
                true,
                true,
                Some("enable_audio"),
                false,
                false,
            ),
            "windows" => (
                "dshow_input",
                Some("video_device_id"),
                true,
                true,
                None,
                false,
                false,
            ),
            _ => return None,
        },
        VideoSourceRole::Microphone => match std::env::consts::OS {
            "macos" => (
                "coreaudio_input_capture",
                Some("device_id"),
                true,
                false,
                None,
                false,
                false,
            ),
            "windows" => (
                "wasapi_input_capture",
                Some("device_id"),
                true,
                false,
                None,
                false,
                false,
            ),
            _ => return None,
        },
    };
    Some(VideoInputAdapter {
        kind,
        target_property,
        property_catalog_safe,
        disable_embedded_audio,
        embedded_audio_setting,
        window_game_capture,
        hide_obs,
    })
}

pub fn source_kind_for_role(
    purpose: VideoPurpose,
    role: VideoSourceRole,
) -> Option<VideoSourceKind> {
    match role {
        VideoSourceRole::Primary => Some(match purpose {
            VideoPurpose::Camera => VideoSourceKind::Camera,
            VideoPurpose::Display => VideoSourceKind::Display,
            VideoPurpose::Window => VideoSourceKind::Window,
            VideoPurpose::Game => VideoSourceKind::Game,
        }),
        VideoSourceRole::CameraOverlay => Some(VideoSourceKind::Camera),
        VideoSourceRole::Microphone => Some(VideoSourceKind::Microphone),
    }
}

pub fn target_property_for(purpose: VideoPurpose, role: VideoSourceRole) -> Option<&'static str> {
    input_kind_for(purpose, role).and_then(|adapter| adapter.target_property)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_uses_safe_camera_and_microphone_catalogs_only() {
        if !cfg!(target_os = "macos") {
            return;
        }
        let camera = input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).unwrap();
        assert_eq!(camera.kind, "macos-avcapture");
        assert!(camera.property_catalog_safe);
        assert!(camera.disable_embedded_audio);

        let display = input_kind_for(VideoPurpose::Display, VideoSourceRole::Primary).unwrap();
        assert_eq!(display.kind, "screen_capture");
        assert!(!display.property_catalog_safe);
        assert!(display.hide_obs);

        let microphone = input_kind_for(VideoPurpose::Camera, VideoSourceRole::Microphone).unwrap();
        assert_eq!(microphone.kind, "coreaudio_input_capture");
        assert!(microphone.property_catalog_safe);
    }

    #[test]
    fn required_request_list_is_complete_and_unique() {
        let unique = REQUIRED_VIDEO_REQUESTS
            .iter()
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(unique.len(), REQUIRED_VIDEO_REQUESTS.len());
        assert!(unique.contains(&"GetSourceScreenshot"));
        assert!(unique.contains(&"CreateScene"));
        assert!(unique.contains(&"GetSceneItemSource"));
    }

    #[test]
    fn windows_adapters_use_supported_kinds_and_target_properties() {
        if !cfg!(target_os = "windows") {
            return;
        }

        let camera = input_kind_for(VideoPurpose::Camera, VideoSourceRole::Primary).unwrap();
        assert_eq!(camera.kind, "dshow_input");
        assert_eq!(camera.target_property, Some("video_device_id"));
        assert!(camera.property_catalog_safe);
        assert!(camera.disable_embedded_audio);
        assert_eq!(camera.embedded_audio_setting, None);

        let display = input_kind_for(VideoPurpose::Display, VideoSourceRole::Primary).unwrap();
        assert_eq!(display.kind, "monitor_capture");
        assert_eq!(display.target_property, Some("monitor_id"));
        assert!(display.property_catalog_safe);

        let window = input_kind_for(VideoPurpose::Window, VideoSourceRole::Primary).unwrap();
        assert_eq!(window.kind, "window_capture");
        assert_eq!(window.target_property, Some("window"));
        assert!(window.property_catalog_safe);

        let game = input_kind_for(VideoPurpose::Game, VideoSourceRole::Primary).unwrap();
        assert_eq!(game.kind, "game_capture");
        assert_eq!(game.target_property, Some("window"));
        assert!(game.window_game_capture);

        let microphone = input_kind_for(VideoPurpose::Camera, VideoSourceRole::Microphone).unwrap();
        assert_eq!(microphone.kind, "wasapi_input_capture");
        assert_eq!(microphone.target_property, Some("device_id"));
        assert!(microphone.property_catalog_safe);
    }

    #[test]
    fn game_capture_is_configured_for_a_specific_window_without_linked_audio() {
        if !cfg!(target_os = "windows") {
            return;
        }

        let game = input_kind_for(VideoPurpose::Game, VideoSourceRole::Primary).unwrap();
        let mut settings = json!({});
        game.apply_safe_settings(&mut settings);

        assert_eq!(
            settings.get("capture_mode").and_then(Value::as_str),
            Some("window")
        );
        assert_eq!(
            settings.get("capture_audio").and_then(Value::as_bool),
            Some(false)
        );
    }
}
