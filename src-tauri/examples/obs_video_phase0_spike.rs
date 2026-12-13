use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    time::Duration,
};

use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine};
use image::GenericImageView;
use obws::{
    common::{Alignment, BoundsType},
    error::Error as ObwsError,
    requests::{
        inputs::{Create, InputId, SetSettings},
        scene_items::{
            Bounds, CreateSceneItem, Crop, Position, Scale, SceneItemTransform, SetTransform,
            Source,
        },
        scenes::SceneId,
        sources::{SourceId, TakeScreenshot},
    },
    responses::scene_items::SourceType,
    Client,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

const OBS_WEBSOCKET_PORT: u16 = 4455;
const TEST_SCENE_PREFIX: &str = "NicoFlow Phase0 Video";
const STATEFILE_NAME: &str = "nicoflow-obs-video-phase0-state.json";
const SCREENSHOT_TIMEOUT: Duration = Duration::from_secs(8);
const PROPERTY_TIMEOUT: Duration = Duration::from_secs(8);

const REQUIRED_REQUESTS: &[&str] = &[
    "GetVersion",
    "GetInputList",
    "GetInputKindList",
    "GetInputDefaultSettings",
    "GetInputSettings",
    "SetInputSettings",
    "CreateInput",
    "RemoveInput",
    "GetInputPropertiesListPropertyItems",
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

#[derive(Debug, Clone, Copy)]
enum InputRole {
    Camera,
    Screen,
    Window,
    Game,
    Microphone,
}

impl InputRole {
    fn label(self) -> &'static str {
        match self {
            Self::Camera => "camera",
            Self::Screen => "screen",
            Self::Window => "window",
            Self::Game => "game",
            Self::Microphone => "microphone",
        }
    }

    fn target_properties(self) -> &'static [&'static str] {
        match self {
            Self::Camera => &["device", "device_id", "video_device_id"],
            Self::Screen => &["display_uuid", "display", "monitor_id", "window"],
            Self::Window | Self::Game => &["window"],
            Self::Microphone => &["device_id"],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpikeInput {
    role: String,
    kind: String,
    uuid: Uuid,
    current_name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpikeState {
    base_scene_uuid: Option<Uuid>,
    base_scene_name: Option<String>,
    wrapper_scene_uuid: Option<Uuid>,
    wrapper_scene_name: Option<String>,
    inputs: Vec<SpikeInput>,
}

impl SpikeState {
    fn has_artifacts(&self) -> bool {
        self.base_scene_uuid.is_some()
            || self.wrapper_scene_uuid.is_some()
            || !self.inputs.is_empty()
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    match arguments.as_slice() {
        [] => run_spike(RunOptions::default()).await,
        [mode] if mode == "run" => run_spike(RunOptions::default()).await,
        [mode, role] if mode == "run" => {
            let roles = if role == "core" {
                Vec::new()
            } else {
                vec![parse_role(role)?]
            };
            run_spike(RunOptions {
                roles,
                probe_properties: false,
            })
            .await
        }
        [mode, role, flag] if mode == "run" && flag == "--probe-properties" => {
            if role == "core" {
                bail!("--probe-properties requires camera, screen, or microphone");
            }
            run_spike(RunOptions {
                roles: vec![parse_role(role)?],
                probe_properties: true,
            })
            .await
        }
        [mode, flag] if mode == "run" && flag == "--probe-properties" => {
            bail!("--probe-properties requires camera, screen, or microphone")
        }
        [mode, role] if mode == "--probe" => probe_saved_role(parse_role(role)?).await,
        [mode, role] if mode == "--select-first" => select_saved_target(parse_role(role)?, 0).await,
        [mode, role, index] if mode == "--select-target" => {
            select_saved_target(
                parse_role(role)?,
                index
                    .parse::<usize>()
                    .with_context(|| format!("invalid candidate index {index:?}"))?,
            )
            .await
        }
        [mode, role] if mode == "--source-screenshot" => {
            screenshot_saved_input(parse_role(role)?).await
        }
        [mode] if mode == "--fixture-screenshot" => screenshot_saved_fixture().await,
        [mode] if mode == "--screenshot" => screenshot_saved_wrapper().await,
        [mode] if mode == "--after-restart" => verify_after_restart().await,
        [mode] if mode == "--cleanup" => cleanup_saved_spike().await,
        _ => bail!(
            "usage: run [core|camera|screen|window|game|microphone] [--probe-properties] | \
             --probe camera|screen|window|game|microphone | --select-first camera|screen|window|game|microphone | \
             --select-target camera|screen|window|game|microphone INDEX | \
             --source-screenshot camera|screen|window|game|microphone | --screenshot | \
             --fixture-screenshot | --after-restart | --cleanup"
        ),
    }
}

#[derive(Debug, Clone, Default)]
struct RunOptions {
    roles: Vec<InputRole>,
    probe_properties: bool,
}

fn parse_role(value: &str) -> Result<InputRole> {
    match value {
        "camera" => Ok(InputRole::Camera),
        "screen" => Ok(InputRole::Screen),
        "window" => Ok(InputRole::Window),
        "game" => Ok(InputRole::Game),
        "microphone" => Ok(InputRole::Microphone),
        _ => bail!("unknown role {value:?}; use camera, screen, window, game, or microphone"),
    }
}

async fn run_spike(options: RunOptions) -> Result<()> {
    let state_path = state_path();
    if state_path.exists() {
        bail!(
            "spike state already exists at {}; run --after-restart or --cleanup first",
            state_path.display()
        );
    }

    let client = connect().await?;
    let version = client.general().version().await?;
    let stream_before = client.streaming().status().await?;
    if stream_before.active {
        bail!("stream is active; refusing to create Phase 0 video artifacts");
    }

    let mut state = SpikeState::default();
    let run_result = run_creation_checks(&client, &version, &options, &mut state).await;

    match run_result {
        Ok(report) => {
            write_state(&state_path, &state)?;

            let stream_after = client.streaming().status().await?;
            if stream_after.active {
                let cleanup = cleanup_artifacts(&client, &state).await;
                if cleanup.is_ok() {
                    remove_state(&state_path)?;
                }
                bail!("stream became active during the spike; no further OBS changes were made");
            }

            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "mode": "run",
                    "result": report,
                    "stream": {
                        "beforeActive": stream_before.active,
                        "afterActive": stream_after.active
                    },
                    "stateFile": state_path,
                    "artifactsRetainedForRestartCheck": state.has_artifacts(),
                    "next": "Restart OBS, then run this example with --after-restart."
                }))?
            );
            Ok(())
        }
        Err(error) => {
            if state.has_artifacts() {
                write_state(&state_path, &state).ok();
                match cleanup_artifacts(&client, &state).await {
                    Ok(cleanup) => {
                        remove_state(&state_path).ok();
                        return Err(error.context(format!(
                            "spike failed; partial artifacts were cleaned: {cleanup:?}"
                        )));
                    }
                    Err(cleanup_error) => {
                        return Err(error.context(format!(
                            "spike failed and partial cleanup also failed; state retained at {}: {cleanup_error:#}",
                            state_path.display()
                        )));
                    }
                }
            }
            Err(error)
        }
    }
}

async fn run_creation_checks(
    client: &Client,
    version: &obws::responses::general::Version,
    options: &RunOptions,
    state: &mut SpikeState,
) -> Result<Value> {
    let available_versions = client.inputs().list_kinds(false).await?;
    let available_unversioned = client.inputs().list_kinds(true).await?;
    let current_scene = client.scenes().current_program_scene().await?;
    let video = client.config().video_settings().await?;
    let groups = client.scenes().list_groups().await?;

    let suffix = format!(
        "{} {}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp()
    );
    let base_scene_name = format!("{TEST_SCENE_PREFIX} Base {suffix}");
    let wrapper_scene_name = format!("{TEST_SCENE_PREFIX} Wrapper {suffix}");

    let base_scene_uuid = client
        .scenes()
        .create(&base_scene_name)
        .await
        .context("create Phase 0 base scene")?;
    state.base_scene_uuid = Some(base_scene_uuid);
    state.base_scene_name = Some(base_scene_name.clone());

    let wrapper_scene_uuid = client
        .scenes()
        .create(&wrapper_scene_name)
        .await
        .context("create Phase 0 wrapper scene")?;
    state.wrapper_scene_uuid = Some(wrapper_scene_uuid);
    state.wrapper_scene_name = Some(wrapper_scene_name.clone());

    let visual_fixture = if options.roles.is_empty() {
        create_visual_fixture(
            client,
            base_scene_uuid,
            video.base_width,
            video.base_height,
            &available_versions,
            &available_unversioned,
            state,
        )
        .await
    } else {
        json!({"created": false, "reason": "only_created_for_core_mode"})
    };

    let mut input_reports = Vec::new();
    for role in options.roles.iter().copied() {
        input_reports.push(
            probe_input_role(
                client,
                role,
                options.probe_properties,
                base_scene_uuid,
                &available_versions,
                &available_unversioned,
                state,
            )
            .await,
        );
    }

    let nested_item_id = client
        .scene_items()
        .create(CreateSceneItem {
            scene: SceneId::Uuid(wrapper_scene_uuid),
            source: SourceId::Uuid(base_scene_uuid),
            enabled: Some(true),
        })
        .await
        .context("add base scene to wrapper scene")?;
    let nested_source = client
        .scene_items()
        .source(Source {
            scene: SceneId::Uuid(wrapper_scene_uuid),
            item_id: nested_item_id,
        })
        .await
        .context("resolve wrapper base scene item source")?;
    let base_transform = apply_contain_transform(
        client,
        wrapper_scene_uuid,
        nested_item_id,
        video.base_width,
        video.base_height,
    )
    .await?;

    let screenshot = capture_wrapper_screenshot(client, wrapper_scene_uuid).await;
    let graph = inspect_scene_graph(client, wrapper_scene_uuid, base_scene_uuid).await;

    let renamed_base_name = format!("{base_scene_name} Renamed");
    client
        .scenes()
        .set_name(SceneId::Uuid(base_scene_uuid), &renamed_base_name)
        .await
        .context("rename Phase 0 base scene")?;
    state.base_scene_name = Some(renamed_base_name.clone());
    let base_name_after_rename = scene_name(client, base_scene_uuid).await?;

    let mut input_rename = Value::Null;
    if let Some(camera) = state
        .inputs
        .iter_mut()
        .find(|input| input.role == InputRole::Camera.label())
    {
        let renamed_input_name = format!("{} Renamed", camera.current_name);
        client
            .inputs()
            .set_name(InputId::Uuid(camera.uuid), &renamed_input_name)
            .await
            .context("rename Phase 0 camera input")?;
        camera.current_name = renamed_input_name.clone();
        let observed_name = input_name(client, camera.uuid).await?;
        input_rename = json!({
            "kind": camera.kind,
            "uuidResolved": observed_name.is_some(),
            "renamedNameReadbackMatches": observed_name.as_deref() == Some(renamed_input_name.as_str())
        });
    }

    let required_missing = REQUIRED_REQUESTS
        .iter()
        .filter(|required| {
            !version
                .available_requests
                .iter()
                .any(|available| available == **required)
        })
        .copied()
        .collect::<Vec<_>>();

    Ok(json!({
        "obs": {
            "version": version.obs_version.to_string(),
            "webSocketVersion": version.obs_web_socket_version.to_string(),
            "rpcVersion": version.rpc_version,
            "platform": version.platform,
            "platformDescription": version.platform_description
        },
        "capabilities": {
            "requiredRequestCount": REQUIRED_REQUESTS.len(),
            "missingRequiredRequests": required_missing,
            "supportedImageFormats": version.supported_image_formats,
            "jpegSupported": version.supported_image_formats.iter().any(|format| format.eq_ignore_ascii_case("jpeg"))
        },
        "sceneLifecycle": {
            "baseSceneUuid": base_scene_uuid,
            "wrapperSceneUuid": wrapper_scene_uuid,
            "baseSceneUuidResolvable": scene_name(client, base_scene_uuid).await?.is_some(),
            "baseSceneRenameReadbackMatches": base_name_after_rename.as_deref() == Some(renamed_base_name.as_str()),
            "wrapperContainsBaseByUuid": nested_source.uuid == base_scene_uuid,
            "baseSceneTransform": base_transform,
            "currentProgramSceneCandidate": {
                "available": true,
                "uuidPresent": !current_scene.id.uuid.is_nil(),
                "namePresent": !current_scene.id.name.is_empty()
            }
        },
        "inputKinds": {
            "versionedKindCount": available_versions.len(),
            "unversionedKindCount": available_unversioned.len(),
            "requestedRoles": options.roles.iter().map(|role| role.label()).collect::<Vec<_>>(),
            "propertyProbesEnabled": options.probe_properties,
            "visualFixture": visual_fixture,
            "roles": input_reports
        },
        "inputRename": input_rename,
        "wrapperScreenshot": screenshot,
        "sceneGraph": graph,
        "groupReadOnlyProbe": {
            "existingGroupCount": groups.len(),
            "groupItemsReadWithoutMutation": graph["groupItemsRead"].as_u64().unwrap_or(0)
        },
        "existingSceneAndInputMutation": false
    }))
}

async fn probe_input_role(
    client: &Client,
    role: InputRole,
    probe_properties: bool,
    base_scene_uuid: Uuid,
    available_versions: &[String],
    available_unversioned: &[String],
    state: &mut SpikeState,
) -> Value {
    let candidates = input_kind_candidates(role);
    let versioned = candidates
        .iter()
        .copied()
        .filter(|kind| available_versions.iter().any(|available| available == kind))
        .collect::<Vec<_>>();
    let unversioned = candidates
        .iter()
        .copied()
        .filter(|kind| {
            available_unversioned
                .iter()
                .any(|available| available == kind)
        })
        .collect::<Vec<_>>();
    let selected_kind = versioned.first().or_else(|| unversioned.first()).copied();

    let Some(kind) = selected_kind else {
        return json!({
            "role": role.label(),
            "availableVersionedKinds": versioned,
            "availableUnversionedKinds": unversioned,
            "created": false,
            "reason": "input_kind_unavailable"
        });
    };

    let input_name = format!(
        "{TEST_SCENE_PREFIX} {} {}",
        role.label(),
        std::process::id()
    );
    let create_settings = match role {
        InputRole::Game => Some(json!({
            "capture_mode": "window",
            "capture_audio": false
        })),
        _ => None,
    };
    let create_result = client
        .inputs()
        .create(Create {
            scene: SceneId::Uuid(base_scene_uuid),
            input: &input_name,
            kind,
            settings: create_settings,
            enabled: Some(true),
        })
        .await;

    let created = match create_result {
        Ok(created) => created,
        Err(error) => {
            return json!({
                "role": role.label(),
                "kind": kind,
                "created": false,
                "reason": "create_input_failed",
                "errorCode": obws_error_code(&error)
            });
        }
    };

    state.inputs.push(SpikeInput {
        role: role.label().into(),
        kind: kind.into(),
        uuid: created.input_uuid,
        current_name: input_name,
    });

    let source_uuid = client
        .scene_items()
        .source(Source {
            scene: SceneId::Uuid(base_scene_uuid),
            item_id: created.scene_item_id,
        })
        .await
        .ok()
        .map(|source| source.uuid);

    let settings_key_count = client
        .inputs()
        .settings::<Value>(InputId::Uuid(created.input_uuid))
        .await
        .ok()
        .and_then(|settings| settings.settings.as_object().map(|object| object.len()));

    let defaults = client
        .inputs()
        .default_settings::<Value>(kind)
        .await
        .ok()
        .and_then(|settings| settings.as_object().cloned());
    let default_settings_key_count = defaults.as_ref().map(|object| object.len());
    let embedded_audio = probe_embedded_audio(client, created.input_uuid, defaults.as_ref()).await;
    let hide_obs = probe_hide_obs(client, created.input_uuid, defaults.as_ref()).await;
    let mute = probe_mute(client, created.input_uuid).await;

    let mut property_probes = Vec::new();
    if probe_properties {
        for property in role.target_properties() {
            property_probes.push(probe_property(client, created.input_uuid, property).await);
        }
    }

    json!({
        "role": role.label(),
        "kind": kind,
        "created": true,
        "inputUuid": created.input_uuid,
        "sceneItemId": created.scene_item_id,
        "sceneItemSourceUuidMatches": source_uuid == Some(created.input_uuid),
        "inputSettingsKeyCount": settings_key_count,
        "defaultSettingsKeyCount": default_settings_key_count,
        "embeddedAudio": embedded_audio,
        "hideObs": hide_obs,
        "muteReadback": mute,
        "propertyProbeSkipped": !probe_properties,
        "targetProperties": property_probes
    })
}

async fn create_visual_fixture(
    client: &Client,
    base_scene_uuid: Uuid,
    canvas_width: u32,
    canvas_height: u32,
    available_versions: &[String],
    available_unversioned: &[String],
    state: &mut SpikeState,
) -> Value {
    let Some(kind) = ["color_source_v3", "color_source"]
        .into_iter()
        .find(|kind| {
            available_versions.iter().any(|available| available == kind)
                || available_unversioned
                    .iter()
                    .any(|available| available == kind)
        })
    else {
        return json!({"created": false, "reason": "color_source_unavailable"});
    };

    let input_name = format!("{TEST_SCENE_PREFIX} visual fixture {}", std::process::id());
    let created = client
        .inputs()
        .create(Create {
            scene: SceneId::Uuid(base_scene_uuid),
            input: &input_name,
            kind,
            settings: Some(json!({
                "color": 0xFFFF_FFFF_u32,
                "width": canvas_width,
                "height": canvas_height
            })),
            enabled: Some(true),
        })
        .await;
    let created = match created {
        Ok(created) => created,
        Err(error) => {
            return json!({
                "created": false,
                "kind": kind,
                "reason": "create_input_failed",
                "errorCode": obws_error_code(&error)
            });
        }
    };

    state.inputs.push(SpikeInput {
        role: "visual_fixture".into(),
        kind: kind.into(),
        uuid: created.input_uuid,
        current_name: input_name,
    });

    let source_uuid = client
        .scene_items()
        .source(Source {
            scene: SceneId::Uuid(base_scene_uuid),
            item_id: created.scene_item_id,
        })
        .await
        .ok()
        .map(|source| source.uuid);

    json!({
        "created": true,
        "kind": kind,
        "inputUuid": created.input_uuid,
        "sceneItemSourceUuidMatches": source_uuid == Some(created.input_uuid)
    })
}

async fn probe_embedded_audio(
    client: &Client,
    input_uuid: Uuid,
    defaults: Option<&serde_json::Map<String, Value>>,
) -> Value {
    if !defaults.is_some_and(|settings| settings.contains_key("enable_audio")) {
        return json!({"settingPresent": false});
    }

    let set_result = client
        .inputs()
        .set_settings(SetSettings {
            input: InputId::Uuid(input_uuid),
            settings: &json!({"enable_audio": false}),
            overlay: Some(true),
        })
        .await;
    if let Err(error) = set_result {
        return json!({
            "settingPresent": true,
            "setSucceeded": false,
            "errorCode": obws_error_code(&error)
        });
    }

    let observed = client
        .inputs()
        .settings::<Value>(InputId::Uuid(input_uuid))
        .await
        .ok()
        .and_then(|settings| {
            settings
                .settings
                .get("enable_audio")
                .and_then(Value::as_bool)
        });

    json!({
        "settingPresent": true,
        "setSucceeded": true,
        "readbackMatchesFalse": observed == Some(false)
    })
}

async fn probe_hide_obs(
    client: &Client,
    input_uuid: Uuid,
    defaults: Option<&serde_json::Map<String, Value>>,
) -> Value {
    if !defaults.is_some_and(|settings| settings.contains_key("hide_obs")) {
        return json!({"settingPresent": false});
    }

    let set_result = client
        .inputs()
        .set_settings(SetSettings {
            input: InputId::Uuid(input_uuid),
            settings: &json!({"hide_obs": true}),
            overlay: Some(true),
        })
        .await;
    if let Err(error) = set_result {
        return json!({
            "settingPresent": true,
            "setSucceeded": false,
            "errorCode": obws_error_code(&error)
        });
    }

    let observed = client
        .inputs()
        .settings::<Value>(InputId::Uuid(input_uuid))
        .await
        .ok()
        .and_then(|settings| settings.settings.get("hide_obs").and_then(Value::as_bool));

    json!({
        "settingPresent": true,
        "setSucceeded": true,
        "readbackMatchesTrue": observed == Some(true)
    })
}

async fn probe_mute(client: &Client, input_uuid: Uuid) -> Value {
    let original = match client.inputs().muted(InputId::Uuid(input_uuid)).await {
        Ok(muted) => muted,
        Err(error) => {
            return json!({
                "readSucceeded": false,
                "errorCode": obws_error_code(&error)
            });
        }
    };

    let toggled = !original;
    if let Err(error) = client
        .inputs()
        .set_muted(InputId::Uuid(input_uuid), toggled)
        .await
    {
        return json!({
            "readSucceeded": true,
            "setSucceeded": false,
            "errorCode": obws_error_code(&error)
        });
    }

    let observed = client.inputs().muted(InputId::Uuid(input_uuid)).await;
    let restore = client
        .inputs()
        .set_muted(InputId::Uuid(input_uuid), original)
        .await;

    json!({
        "readSucceeded": true,
        "setSucceeded": true,
        "toggleReadbackMatches": observed.as_ref().ok() == Some(&toggled),
        "restoreSucceeded": restore.is_ok()
    })
}

async fn probe_property(client: &Client, input_uuid: Uuid, property: &str) -> Value {
    match tokio::time::timeout(
        PROPERTY_TIMEOUT,
        client
            .inputs()
            .properties_list_property_items(InputId::Uuid(input_uuid), property),
    )
    .await
    {
        Ok(Ok(items)) => json!({
            "property": property,
            "ok": true,
            "candidateCount": items.len(),
            "enabledCandidateCount": items.iter().filter(|item| item.enabled).count()
        }),
        Ok(Err(error)) => json!({
            "property": property,
            "ok": false,
            "reason": "obs_api_error",
            "errorCode": obws_error_code(&error)
        }),
        Err(_) => json!({
            "property": property,
            "ok": false,
            "reason": "timeout_needs_attention"
        }),
    }
}

async fn capture_wrapper_screenshot(client: &Client, wrapper_scene_uuid: Uuid) -> Value {
    let screenshot = tokio::time::timeout(
        SCREENSHOT_TIMEOUT,
        client.sources().take_screenshot(TakeScreenshot {
            source: SourceId::Uuid(wrapper_scene_uuid),
            format: "jpeg",
            width: Some(640),
            height: Some(360),
            compression_quality: Some(80),
        }),
    )
    .await;

    let image_data = match screenshot {
        Ok(Ok(image_data)) => image_data,
        Ok(Err(error)) => {
            return json!({
                "succeeded": false,
                "reason": "obs_api_error",
                "errorCode": obws_error_code(&error)
            });
        }
        Err(_) => {
            return json!({
                "succeeded": false,
                "reason": "timeout_needs_attention"
            });
        }
    };

    let encoded = image_data
        .split_once(',')
        .map(|(_, payload)| payload)
        .unwrap_or(image_data.as_str());
    let bytes = match BASE64_STANDARD.decode(encoded) {
        Ok(bytes) => bytes,
        Err(_) => {
            return json!({
                "succeeded": false,
                "reason": "invalid_base64"
            });
        }
    };

    let format = image::guess_format(&bytes);
    let decoded = image::load_from_memory(&bytes);
    match (format, decoded) {
        (Ok(format), Ok(image)) => {
            let (width, height) = image.dimensions();
            let rgba = image.to_rgba8();
            let mut minimum = u8::MAX;
            let mut maximum = u8::MIN;
            let mut luminance_sum = 0_u64;
            let mut sample_count = 0_u64;
            for pixel in rgba.pixels().step_by(97) {
                let luminance =
                    ((u16::from(pixel[0]) + u16::from(pixel[1]) + u16::from(pixel[2])) / 3) as u8;
                minimum = minimum.min(luminance);
                maximum = maximum.max(luminance);
                luminance_sum += u64::from(luminance);
                sample_count += 1;
            }

            json!({
                "succeeded": true,
                "format": format!("{format:?}"),
                "width": width,
                "height": height,
                "within640Px": width <= 640 && height <= 640,
                "jpeg": format == image::ImageFormat::Jpeg,
                "sampledLuminanceRange": maximum.saturating_sub(minimum),
                "minimumSampledLuminance": minimum,
                "maximumSampledLuminance": maximum,
                "meanSampledLuminance": if sample_count == 0 { 0.0 } else {
                    luminance_sum as f64 / sample_count as f64
                },
                "nonBlackSample": maximum > 1,
                "nonUniformSample": maximum.saturating_sub(minimum) > 1
            })
        }
        (Err(_), _) => json!({
            "succeeded": false,
            "reason": "unrecognized_image_format"
        }),
        (_, Err(_)) => json!({
            "succeeded": false,
            "reason": "image_decode_failed"
        }),
    }
}

async fn apply_contain_transform(
    client: &Client,
    wrapper_scene_uuid: Uuid,
    item_id: i64,
    canvas_width: u32,
    canvas_height: u32,
) -> Result<Value> {
    let original = client
        .scene_items()
        .transform(SceneId::Uuid(wrapper_scene_uuid), item_id)
        .await
        .context("read base scene transform")?;
    let source_width = if original.source_width > 0.0 {
        original.source_width
    } else {
        canvas_width as f32
    };
    let source_height = if original.source_height > 0.0 {
        original.source_height
    } else {
        canvas_height as f32
    };
    let scale = (canvas_width as f32 / source_width).min(canvas_height as f32 / source_height);

    client
        .scene_items()
        .set_transform(SetTransform {
            scene: SceneId::Uuid(wrapper_scene_uuid),
            item_id,
            transform: SceneItemTransform {
                position: Some(Position {
                    x: Some(canvas_width as f32 / 2.0),
                    y: Some(canvas_height as f32 / 2.0),
                }),
                rotation: Some(0.0),
                scale: Some(Scale {
                    x: Some(scale),
                    y: Some(scale),
                }),
                alignment: Some(Alignment::CENTER),
                bounds: Some(Bounds {
                    r#type: Some(BoundsType::None),
                    alignment: Some(Alignment::CENTER),
                    width: None,
                    height: None,
                }),
                crop: Some(Crop {
                    left: Some(0),
                    right: Some(0),
                    top: Some(0),
                    bottom: Some(0),
                }),
            },
        })
        .await
        .context("apply base scene contain transform")?;

    let observed = client
        .scene_items()
        .transform(SceneId::Uuid(wrapper_scene_uuid), item_id)
        .await
        .context("read back base scene transform")?;

    Ok(json!({
        "sourceWidth": original.source_width,
        "sourceHeight": original.source_height,
        "expectedScaleX": scale,
        "expectedScaleY": scale,
        "observedScaleX": observed.scale_x,
        "observedScaleY": observed.scale_y,
        "positionX": observed.position_x,
        "positionY": observed.position_y,
        "boundsType": observed.bounds_type,
        "matches": approximately_equal(observed.scale_x, scale)
            && approximately_equal(observed.scale_y, scale)
            && approximately_equal(observed.position_x, canvas_width as f32 / 2.0)
            && approximately_equal(observed.position_y, canvas_height as f32 / 2.0)
            && observed.bounds_type == BoundsType::None
    }))
}

fn approximately_equal(left: f32, right: f32) -> bool {
    (left - right).abs() <= 0.0005
}

async fn inspect_scene_graph(
    client: &Client,
    wrapper_scene_uuid: Uuid,
    base_scene_uuid: Uuid,
) -> Value {
    let groups = client.scenes().list_groups().await.unwrap_or_default();
    let mut queue = VecDeque::from([GraphNode::Scene {
        uuid: wrapper_scene_uuid,
        depth: 0,
    }]);
    let mut visited_scenes = HashSet::new();
    let mut visited_groups = HashSet::new();
    let mut cycle_detected = false;
    let mut max_depth = 0_u32;
    let mut item_count = 0_u64;
    let mut group_items_read = 0_u64;
    let mut group_read_failures = 0_u64;
    let mut source_resolution_failures = 0_u64;

    while let Some(node) = queue.pop_front() {
        max_depth = max_depth.max(node.depth());
        let items = match &node {
            GraphNode::Scene { uuid, .. } => {
                if !visited_scenes.insert(*uuid) {
                    cycle_detected = true;
                    continue;
                }
                client.scene_items().list(SceneId::Uuid(*uuid)).await
            }
            GraphNode::Group { name, .. } => {
                if !visited_groups.insert(name.clone()) {
                    cycle_detected = true;
                    continue;
                }
                client.scene_items().list_group(SceneId::Name(name)).await
            }
        };

        let Ok(items) = items else {
            if matches!(node, GraphNode::Group { .. }) {
                group_read_failures += 1;
            }
            continue;
        };

        if matches!(node, GraphNode::Group { .. }) {
            group_items_read += items.len() as u64;
        }

        for item in items {
            item_count += 1;
            let depth = node.depth() + 1;

            if item.is_group == Some(true) {
                queue.push_back(GraphNode::Group {
                    name: item.source_name,
                    depth,
                });
                continue;
            }

            if item.source_type == SourceType::Scene {
                let scene_uuid = match &node {
                    GraphNode::Scene { uuid, .. } => client
                        .scene_items()
                        .source(Source {
                            scene: SceneId::Uuid(*uuid),
                            item_id: item.id,
                        })
                        .await
                        .ok()
                        .map(|source| source.uuid),
                    GraphNode::Group { name, .. } => client
                        .scene_items()
                        .source(Source {
                            scene: SceneId::Name(name),
                            item_id: item.id,
                        })
                        .await
                        .ok()
                        .map(|source| source.uuid),
                };

                match scene_uuid {
                    Some(uuid) => queue.push_back(GraphNode::Scene { uuid, depth }),
                    None => source_resolution_failures += 1,
                }
            }
        }
    }

    json!({
        "readOnly": true,
        "sceneCountVisited": visited_scenes.len(),
        "wrapperSeen": visited_scenes.contains(&wrapper_scene_uuid),
        "baseSceneSeen": visited_scenes.contains(&base_scene_uuid),
        "cycleDetected": cycle_detected,
        "maxDepthObserved": max_depth,
        "itemCountObserved": item_count,
        "existingGroupCount": groups.len(),
        "groupCountVisited": visited_groups.len(),
        "groupItemsRead": group_items_read,
        "groupReadFailures": group_read_failures,
        "sourceResolutionFailures": source_resolution_failures
    })
}

async fn verify_after_restart() -> Result<()> {
    let state_path = state_path();
    let state = read_state(&state_path)?;
    let base_scene_uuid = state
        .base_scene_uuid
        .context("state file is missing baseSceneUuid")?;
    let wrapper_scene_uuid = state
        .wrapper_scene_uuid
        .context("state file is missing wrapperSceneUuid")?;

    let client = connect().await?;
    let version = client.general().version().await?;
    let stream_before = client.streaming().status().await?;
    if stream_before.active {
        bail!("stream is active; refusing to inspect or remove Phase 0 video artifacts");
    }

    let base_name = scene_name(&client, base_scene_uuid).await?;
    let wrapper_name = scene_name(&client, wrapper_scene_uuid).await?;
    let wrapper_items = client
        .scene_items()
        .list(SceneId::Uuid(wrapper_scene_uuid))
        .await
        .context("list wrapper scene after restart")?;
    let mut nested_base_resolved = false;
    for item in wrapper_items {
        if item.source_type == SourceType::Scene
            && client
                .scene_items()
                .source(Source {
                    scene: SceneId::Uuid(wrapper_scene_uuid),
                    item_id: item.id,
                })
                .await
                .ok()
                .map(|source| source.uuid)
                == Some(base_scene_uuid)
        {
            nested_base_resolved = true;
            break;
        }
    }

    let mut inputs_stable = true;
    for input in &state.inputs {
        let observed_name = input_name(&client, input.uuid).await?;
        if observed_name.as_deref() != Some(input.current_name.as_str()) {
            inputs_stable = false;
        }
    }

    let uuid_stable = base_name.as_deref() == state.base_scene_name.as_deref()
        && wrapper_name.as_deref() == state.wrapper_scene_name.as_deref()
        && nested_base_resolved
        && inputs_stable;

    let cleanup = cleanup_artifacts(&client, &state).await?;
    remove_state(&state_path)?;
    let stream_after = client.streaming().status().await?;
    if stream_after.active {
        bail!("stream became active during after-restart verification");
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "mode": "afterRestart",
            "obsVersion": version.obs_version.to_string(),
            "obsWebSocketVersion": version.obs_web_socket_version.to_string(),
            "sceneUuidStable": base_name.as_deref() == state.base_scene_name.as_deref()
                && wrapper_name.as_deref() == state.wrapper_scene_name.as_deref(),
            "nestedBaseResolvedByUuid": nested_base_resolved,
            "inputUuidsStable": inputs_stable,
            "uuidStable": uuid_stable,
            "streamBeforeActive": stream_before.active,
            "streamAfterActive": stream_after.active,
            "cleanup": cleanup,
            "stateFileRemoved": !state_path.exists()
        }))?
    );
    Ok(())
}

async fn cleanup_saved_spike() -> Result<()> {
    let state_path = state_path();
    let state = read_state(&state_path)?;
    let client = connect().await?;
    let stream = client.streaming().status().await?;
    if stream.active {
        bail!("stream is active; refusing to remove Phase 0 video artifacts");
    }

    let cleanup = cleanup_artifacts(&client, &state).await?;
    remove_state(&state_path)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "mode": "cleanup",
            "cleanup": cleanup,
            "stateFileRemoved": !state_path.exists()
        }))?
    );
    Ok(())
}

async fn probe_saved_role(role: InputRole) -> Result<()> {
    let state = read_state(&state_path())?;
    let input = state
        .inputs
        .iter()
        .find(|input| input.role == role.label())
        .with_context(|| format!("state file has no {} input", role.label()))?;
    let client = connect().await?;
    let stream = client.streaming().status().await?;
    if stream.active {
        bail!("stream is active; refusing to query input properties");
    }

    let mut properties = Vec::new();
    for property in role.target_properties() {
        properties.push(probe_property(&client, input.uuid, property).await);
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "mode": "probe",
            "role": role.label(),
            "kind": input.kind,
            "targetProperties": properties,
            "streamActive": stream.active
        }))?
    );
    Ok(())
}

async fn select_saved_target(role: InputRole, candidate_index: usize) -> Result<()> {
    if matches!(role, InputRole::Screen) && cfg!(target_os = "macos") {
        bail!("screen target selection is disabled after the OBS 33.0.3 crash");
    }

    let state = read_state(&state_path())?;
    let input = state
        .inputs
        .iter()
        .find(|input| input.role == role.label())
        .with_context(|| format!("state file has no {} input", role.label()))?;
    let client = connect().await?;
    let stream = client.streaming().status().await?;
    if stream.active {
        bail!("stream is active; refusing to select a capture target");
    }

    let property = match role {
        InputRole::Camera => {
            if cfg!(target_os = "windows") {
                "video_device_id"
            } else {
                "device"
            }
        }
        InputRole::Microphone => "device_id",
        InputRole::Screen => "monitor_id",
        InputRole::Window | InputRole::Game => "window",
    };
    let items = client
        .inputs()
        .properties_list_property_items(InputId::Uuid(input.uuid), property)
        .await
        .with_context(|| format!("list {property} target candidates"))?;
    let enabled_items = items.iter().filter(|item| item.enabled).collect::<Vec<_>>();
    let selected = enabled_items
        .get(candidate_index)
        .with_context(|| format!("no enabled {property} candidate at index {candidate_index}"))?;
    let mut settings = serde_json::Map::new();
    settings.insert(property.into(), selected.value.clone());
    client
        .inputs()
        .set_settings(SetSettings {
            input: InputId::Uuid(input.uuid),
            settings: &Value::Object(settings),
            overlay: Some(true),
        })
        .await
        .with_context(|| format!("apply first enabled {property} candidate"))?;

    let readback = client
        .inputs()
        .settings::<Value>(InputId::Uuid(input.uuid))
        .await?
        .settings
        .get(property)
        .cloned();

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "mode": "selectFirst",
            "role": role.label(),
            "property": property,
            "candidateCount": items.len(),
            "enabledCandidateCount": enabled_items.len(),
            "selectedCandidateIndex": candidate_index,
            "selected": true,
            "readbackMatches": readback.as_ref() == Some(&selected.value),
            "valueValueEmitted": false,
            "streamActive": stream.active
        }))?
    );
    Ok(())
}

async fn screenshot_saved_wrapper() -> Result<()> {
    let state = read_state(&state_path())?;
    let wrapper_scene_uuid = state
        .wrapper_scene_uuid
        .context("state file is missing wrapperSceneUuid")?;
    let client = connect().await?;
    let stream = client.streaming().status().await?;
    if stream.active {
        bail!("stream is active; refusing to switch the program scene for a screenshot");
    }

    let original_scene = client.scenes().current_program_scene().await?;
    client
        .scenes()
        .set_current_program_scene(SceneId::Uuid(wrapper_scene_uuid))
        .await
        .context("temporarily set wrapper as program scene")?;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let screenshot = capture_wrapper_screenshot(&client, wrapper_scene_uuid).await;
    let restore = client
        .scenes()
        .set_current_program_scene(SceneId::Uuid(original_scene.id.uuid))
        .await;

    let restored_scene = client
        .scenes()
        .current_program_scene()
        .await
        .ok()
        .map(|scene| scene.id.uuid);
    if let Err(error) = restore {
        bail!(
            "failed to restore original program scene after screenshot: {}",
            obws_error_code(&error)
        );
    }
    if restored_scene != Some(original_scene.id.uuid) {
        bail!("original program scene readback did not match after screenshot");
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "mode": "screenshot",
            "wrapperWasProgramScene": true,
            "originalProgramSceneRestored": true,
            "screenshot": screenshot,
            "streamActive": stream.active
        }))?
    );
    Ok(())
}

async fn screenshot_saved_input(role: InputRole) -> Result<()> {
    let state = read_state(&state_path())?;
    let wrapper_scene_uuid = state
        .wrapper_scene_uuid
        .context("state file is missing wrapperSceneUuid")?;
    let input = state
        .inputs
        .iter()
        .find(|input| input.role == role.label())
        .with_context(|| format!("state file has no {} input", role.label()))?;
    let client = connect().await?;
    let stream = client.streaming().status().await?;
    if stream.active {
        bail!("stream is active; refusing to capture a source screenshot");
    }

    let source_screenshot =
        capture_source_with_wrapper_active(&client, wrapper_scene_uuid, input.uuid).await?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "mode": "sourceScreenshot",
            "role": role.label(),
            "kind": input.kind,
            "wrapperWasProgramScene": true,
            "originalProgramSceneRestored": source_screenshot.program_scene_restored,
            "screenshot": source_screenshot.screenshot,
            "streamActive": stream.active
        }))?
    );
    Ok(())
}

async fn screenshot_saved_fixture() -> Result<()> {
    let state = read_state(&state_path())?;
    let wrapper_scene_uuid = state
        .wrapper_scene_uuid
        .context("state file is missing wrapperSceneUuid")?;
    let input = state
        .inputs
        .iter()
        .find(|input| input.role == "visual_fixture")
        .context("state file has no visual_fixture input")?;
    let client = connect().await?;
    let stream = client.streaming().status().await?;
    if stream.active {
        bail!("stream is active; refusing to capture a source screenshot");
    }

    let source_screenshot =
        capture_source_with_wrapper_active(&client, wrapper_scene_uuid, input.uuid).await?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "mode": "sourceScreenshot",
            "role": "visual_fixture",
            "kind": input.kind,
            "wrapperWasProgramScene": true,
            "originalProgramSceneRestored": source_screenshot.program_scene_restored,
            "screenshot": source_screenshot.screenshot,
            "streamActive": stream.active
        }))?
    );
    Ok(())
}

struct SourceScreenshot {
    screenshot: Value,
    program_scene_restored: bool,
}

async fn capture_source_with_wrapper_active(
    client: &Client,
    wrapper_scene_uuid: Uuid,
    source_uuid: Uuid,
) -> Result<SourceScreenshot> {
    let original_scene = client.scenes().current_program_scene().await?;
    client
        .scenes()
        .set_current_program_scene(SceneId::Uuid(wrapper_scene_uuid))
        .await
        .context("temporarily set wrapper as program scene")?;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let screenshot = capture_wrapper_screenshot(client, source_uuid).await;
    let restore = client
        .scenes()
        .set_current_program_scene(SceneId::Uuid(original_scene.id.uuid))
        .await;
    let restored_scene = client
        .scenes()
        .current_program_scene()
        .await
        .ok()
        .map(|scene| scene.id.uuid);

    if let Err(error) = restore {
        bail!(
            "failed to restore original program scene after source screenshot: {}",
            obws_error_code(&error)
        );
    }
    if restored_scene != Some(original_scene.id.uuid) {
        bail!("original program scene readback did not match after source screenshot");
    }

    Ok(SourceScreenshot {
        screenshot,
        program_scene_restored: true,
    })
}

async fn cleanup_artifacts(client: &Client, state: &SpikeState) -> Result<Value> {
    let live_inputs = client.inputs().list(None).await?;
    let live_scenes = client.scenes().list().await?;
    let mut removed_inputs = Vec::new();
    let mut removed_scenes = Vec::new();
    let mut errors = Vec::new();

    for input in &state.inputs {
        if live_inputs
            .iter()
            .any(|candidate| candidate.id.uuid == input.uuid)
        {
            match client.inputs().remove(InputId::Uuid(input.uuid)).await {
                Ok(()) => removed_inputs.push(input.uuid),
                Err(error) => errors.push(format!(
                    "remove input {} failed: {}",
                    input.uuid,
                    obws_error_code(&error)
                )),
            }
        }
    }

    for scene_uuid in [state.wrapper_scene_uuid, state.base_scene_uuid]
        .into_iter()
        .flatten()
    {
        if live_scenes
            .scenes
            .iter()
            .any(|candidate| candidate.id.uuid == scene_uuid)
        {
            match client.scenes().remove(SceneId::Uuid(scene_uuid)).await {
                Ok(()) => removed_scenes.push(scene_uuid),
                Err(error) => errors.push(format!(
                    "remove scene {} failed: {}",
                    scene_uuid,
                    obws_error_code(&error)
                )),
            }
        }
    }

    let (input_remaining, scene_remaining) = verify_cleanup(client, state).await?;

    if !errors.is_empty() || input_remaining || scene_remaining {
        bail!(
            "cleanup incomplete; errors={errors:?}, inputRemaining={input_remaining}, sceneRemaining={scene_remaining}"
        );
    }

    Ok(json!({
        "removedInputCount": removed_inputs.len(),
        "removedSceneCount": removed_scenes.len(),
        "allCreatedInputsRemoved": !input_remaining,
        "allCreatedScenesRemoved": !scene_remaining
    }))
}

async fn verify_cleanup(client: &Client, state: &SpikeState) -> Result<(bool, bool)> {
    let mut last = (false, false);
    for attempt in 0..10 {
        let remaining_inputs = client.inputs().list(None).await?;
        let remaining_scenes = client.scenes().list().await?;
        let input_remaining = state.inputs.iter().any(|input| {
            remaining_inputs
                .iter()
                .any(|candidate| candidate.id.uuid == input.uuid)
        });
        let scene_remaining = [state.base_scene_uuid, state.wrapper_scene_uuid]
            .into_iter()
            .flatten()
            .any(|uuid| {
                remaining_scenes
                    .scenes
                    .iter()
                    .any(|candidate| candidate.id.uuid == uuid)
            });

        if !input_remaining && !scene_remaining {
            return Ok((false, false));
        }
        last = (input_remaining, scene_remaining);
        if attempt < 9 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    Ok(last)
}

async fn connect() -> Result<Client> {
    Client::connect_with_config(obws::client::ConnectConfig {
        host: "127.0.0.1",
        port: OBS_WEBSOCKET_PORT,
        password: None::<&str>,
        event_subscriptions: None,
        broadcast_capacity: 64,
        connect_timeout: Duration::from_secs(5),
        dangerous: None,
    })
    .await
    .context("connect to OBS WebSocket")
}

async fn scene_name(client: &Client, uuid: Uuid) -> Result<Option<String>> {
    Ok(client
        .scenes()
        .list()
        .await?
        .scenes
        .into_iter()
        .find(|scene| scene.id.uuid == uuid)
        .map(|scene| scene.id.name))
}

async fn input_name(client: &Client, uuid: Uuid) -> Result<Option<String>> {
    Ok(client
        .inputs()
        .list(None)
        .await?
        .into_iter()
        .find(|input| input.id.uuid == uuid)
        .map(|input| input.id.name))
}

fn obws_error_code(error: &ObwsError) -> String {
    match error {
        ObwsError::Api { code, .. } => format!("{code:?}"),
        ObwsError::Timeout => "timeout".into(),
        ObwsError::Connect(_) => "connect".into(),
        ObwsError::Handshake(_) => "handshake".into(),
        ObwsError::Disconnected => "disconnected".into(),
        ObwsError::SerializeMessage(_) => "serialize_message".into(),
        ObwsError::Send(_) => "send".into(),
        ObwsError::ReceiveMessage(_) => "receive_message".into(),
        ObwsError::DeserializeResponse(_) => "deserialize_response".into(),
        ObwsError::SerializeCustomData(_) => "serialize_custom_data".into(),
        ObwsError::InvalidCustomData => "invalid_custom_data".into(),
        ObwsError::UnknownFlags(_) => "unknown_flags".into(),
        ObwsError::ObsStudioVersion(_, _) => "obs_studio_version".into(),
        ObwsError::ObsWebsocketVersion(_, _) => "obs_websocket_version".into(),
        ObwsError::RpcVersion { .. } => "rpc_version".into(),
        _ => "unknown_error".into(),
    }
}

fn input_kind_candidates(role: InputRole) -> &'static [&'static str] {
    #[cfg(target_os = "macos")]
    {
        match role {
            InputRole::Camera => &["macos-avcapture", "av_capture_input"],
            InputRole::Screen => &["screen_capture", "display_capture"],
            InputRole::Window | InputRole::Game => &[],
            InputRole::Microphone => &["coreaudio_input_capture"],
        }
    }

    #[cfg(target_os = "windows")]
    {
        match role {
            InputRole::Camera => &["dshow_input"],
            InputRole::Screen => &["monitor_capture"],
            InputRole::Window => &["window_capture"],
            InputRole::Game => &["game_capture"],
            InputRole::Microphone => &["wasapi_input_capture"],
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = role;
        &[]
    }
}

fn state_path() -> PathBuf {
    std::env::temp_dir().join(STATEFILE_NAME)
}

fn write_state(path: &std::path::Path, state: &SpikeState) -> Result<()> {
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, serde_json::to_vec_pretty(state)?)
        .with_context(|| format!("write spike state {}", temporary.display()))?;
    std::fs::rename(&temporary, path)
        .with_context(|| format!("publish spike state {}", path.display()))
}

fn read_state(path: &std::path::Path) -> Result<SpikeState> {
    let bytes =
        std::fs::read(path).with_context(|| format!("read spike state {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("parse spike state {}", path.display()))
}

fn remove_state(path: &std::path::Path) -> Result<()> {
    if path.exists() {
        std::fs::remove_file(path)
            .with_context(|| format!("remove spike state {}", path.display()))?;
    }
    Ok(())
}

enum GraphNode {
    Scene { uuid: Uuid, depth: u32 },
    Group { name: String, depth: u32 },
}

impl GraphNode {
    fn depth(&self) -> u32 {
        match self {
            Self::Scene { depth, .. } | Self::Group { depth, .. } => *depth,
        }
    }
}
