use crate::config::{VideoPurpose, VideoSourceKind, VideoSourceRole};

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
    pub hide_obs: bool,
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
    let (kind, target_property, property_catalog_safe, disable_embedded_audio, hide_obs) =
        match role {
            VideoSourceRole::Primary => match (purpose, std::env::consts::OS) {
                (VideoPurpose::Camera, "macos") => {
                    ("macos-avcapture", Some("device"), true, true, false)
                }
                (VideoPurpose::Display, "macos") => {
                    ("screen_capture", Some("display_uuid"), false, false, true)
                }
                (VideoPurpose::Window, "macos") => {
                    ("screen_capture", Some("window"), false, false, true)
                }
                (VideoPurpose::Game, "windows") => {
                    ("game_capture", Some("window"), false, false, false)
                }
                (VideoPurpose::Camera, "windows") => {
                    ("dshow_input", Some("video_device_id"), true, true, false)
                }
                (VideoPurpose::Display, "windows") => {
                    ("monitor_capture", Some("monitor_id"), true, false, false)
                }
                (VideoPurpose::Window, "windows") => {
                    ("window_capture", Some("window"), true, false, false)
                }
                _ => return None,
            },
            VideoSourceRole::CameraOverlay => match std::env::consts::OS {
                "macos" => ("macos-avcapture", Some("device"), true, true, false),
                "windows" => ("dshow_input", Some("video_device_id"), true, true, false),
                _ => return None,
            },
            VideoSourceRole::Microphone => match std::env::consts::OS {
                "macos" => (
                    "coreaudio_input_capture",
                    Some("device_id"),
                    true,
                    false,
                    false,
                ),
                "windows" => (
                    "wasapi_input_capture",
                    Some("device_id"),
                    true,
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
}
