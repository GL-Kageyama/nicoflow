use std::{
    path::{Path, PathBuf},
    pin::Pin,
    time::{Duration, Instant},
};

use anyhow::{bail, Context, Result};
use futures_util::{Stream, StreamExt};
use obws::{
    common::{Alignment, BoundsType},
    events::Event,
    requests::{
        inputs::{Create, InputId, SetSettings},
        scene_items::{Bounds, Crop, Position, Scale, SceneItemTransform, SetTransform},
        scenes::SceneId,
        EventSubscription,
    },
    Client,
};
use serde_json::{json, Value};

const TEST_SOURCE_PREFIX: &str = "NicoFlow Phase0 Image";
const EVENT_TIMEOUT: Duration = Duration::from_secs(2);
const OBS_WEBSOCKET_PORT: u16 = 4455;

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--listen-exit") {
        return listen_for_exit_event().await;
    }

    let first_image = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("docs/images/main-window.png"));
    let second_image = std::env::args_os()
        .nth(2)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("docs/images/comment-overlay.png"));

    ensure_readable_image(&first_image)?;
    ensure_readable_image(&second_image)?;

    let client = Client::connect_with_config(obws::client::ConnectConfig {
        host: "127.0.0.1",
        port: OBS_WEBSOCKET_PORT,
        password: None::<&str>,
        event_subscriptions: Some(EventSubscription::ALL),
        broadcast_capacity: 64,
        connect_timeout: Duration::from_secs(5),
        dangerous: None,
    })
    .await
    .context("connect to OBS WebSocket")?;

    let version = client.general().version().await?;
    let scene = client.scenes().current_program_scene().await?.id.name;
    let video = client.config().video_settings().await?;
    let stream_before = client.streaming().status().await?;
    if stream_before.active {
        bail!("stream is active; refusing to mutate OBS during the Phase 0 spike");
    }

    let browser_sources = client.inputs().list(Some("browser_source")).await?;
    let image_sources = client.inputs().list(Some("image_source")).await?;

    let event_stream = client.events().context("subscribe to OBS events")?;
    tokio::pin!(event_stream);

    let source_name = format!("{TEST_SOURCE_PREFIX} {}", std::process::id());
    let mut created = false;
    let result = run_source_checks(
        &client,
        &scene,
        (video.base_width, video.base_height),
        &source_name,
        &first_image,
        &second_image,
        &mut event_stream,
        &mut created,
    )
    .await;

    let cleanup = if created {
        client
            .inputs()
            .remove(InputId::Name(&source_name))
            .await
            .context("remove Phase 0 test image source")
    } else {
        Ok(())
    };

    let source_checks = result?;
    cleanup?;

    let stream_after = client.streaming().status().await?;
    if stream_after.active {
        bail!("stream became active during the Phase 0 spike");
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "obsVersion": version.obs_version.to_string(),
            "obsWebSocketVersion": version.obs_web_socket_version.to_string(),
            "rpcVersion": version.rpc_version,
            "platform": version.platform,
            "platformDescription": version.platform_description,
            "currentScene": scene,
            "canvas": {
                "width": video.base_width,
                "height": video.base_height,
                "fpsNumerator": video.fps_numerator,
                "fpsDenominator": video.fps_denominator
            },
            "stream": {
                "beforeActive": stream_before.active,
                "afterActive": stream_after.active
            },
            "browserSourceCount": browser_sources.len(),
            "imageSourceCountBefore": image_sources.len(),
            "sourceChecks": source_checks,
            "cleanupSucceeded": true
        }))?
    );

    Ok(())
}

async fn listen_for_exit_event() -> Result<()> {
    let client = Client::connect_with_config(obws::client::ConnectConfig {
        host: "127.0.0.1",
        port: OBS_WEBSOCKET_PORT,
        password: None::<&str>,
        event_subscriptions: Some(EventSubscription::ALL),
        broadcast_capacity: 64,
        connect_timeout: Duration::from_secs(5),
        dangerous: None,
    })
    .await
    .context("connect to OBS WebSocket for exit observation")?;

    let events = client.events().context("subscribe to exit events")?;
    tokio::pin!(events);
    println!("READY");
    use std::io::Write;
    std::io::stdout().flush()?;

    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    while tokio::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(remaining, events.next()).await {
            Ok(Some(Event::ExitStarted)) => {
                println!(r#"{{"exitStarted":true,"serverStoppingSeen":false}}"#);
                return Ok(());
            }
            Ok(Some(Event::ServerStopping)) => {
                println!(r#"{{"exitStarted":false,"serverStoppingSeen":true}}"#);
                return Ok(());
            }
            Ok(Some(_)) => continue,
            Ok(None) | Err(_) => break,
        }
    }

    bail!("OBS exit event was not observed within 30 seconds")
}

#[allow(clippy::too_many_arguments)]
async fn run_source_checks<S>(
    client: &Client,
    scene: &str,
    canvas: (u32, u32),
    source_name: &str,
    first_image: &Path,
    second_image: &Path,
    events: &mut Pin<&mut S>,
    created: &mut bool,
) -> Result<Value>
where
    S: Stream<Item = Event>,
{
    let created_item = client
        .inputs()
        .create(Create {
            scene: SceneId::Name(scene),
            input: source_name,
            kind: "image_source",
            settings: Some(json!({ "file": first_image.to_string_lossy() })),
            enabled: Some(true),
        })
        .await
        .context("create image source")?
        .scene_item_id;
    *created = true;

    drain_events(events).await;

    let initial = client
        .inputs()
        .settings::<Value>(InputId::Name(source_name))
        .await?;
    let initial_path = settings_file(&initial.settings);

    let apply_started = Instant::now();
    let second_path = second_image.to_string_lossy().to_string();
    client
        .inputs()
        .set_settings(SetSettings {
            input: InputId::Name(source_name),
            settings: &json!({ "file": second_path }),
            overlay: Some(true),
        })
        .await
        .context("set image source file")?;

    let observed_event = wait_for_image_file_event(events, source_name, second_image).await;
    let apply_elapsed = apply_started.elapsed();

    let updated = client
        .inputs()
        .settings::<Value>(InputId::Name(source_name))
        .await?;
    let updated_path = settings_file(&updated.settings);

    let original = client
        .scene_items()
        .transform(SceneId::Name(scene), created_item)
        .await?;

    let contain = apply_fit(
        client,
        scene,
        created_item,
        canvas,
        original.source_width,
        original.source_height,
        "contain",
    )
    .await?;
    let cover = apply_fit(
        client,
        scene,
        created_item,
        canvas,
        original.source_width,
        original.source_height,
        "cover",
    )
    .await?;
    let stretch = apply_fit(
        client,
        scene,
        created_item,
        canvas,
        original.source_width,
        original.source_height,
        "stretch",
    )
    .await?;

    Ok(json!({
        "sceneItemId": created_item,
        "inputKind": updated.kind,
        "initialFileReadbackMatches": initial_path.as_deref() == Some(first_image),
        "updatedFileReadbackMatches": updated_path.as_deref() == Some(second_image),
        "inputSettingsEventReceived": observed_event,
        "applyObservedMs": apply_elapsed.as_millis(),
        "source": {
            "width": original.source_width,
            "height": original.source_height
        },
        "fit": {
            "contain": contain,
            "cover": cover,
            "stretch": stretch
        }
    }))
}

async fn apply_fit(
    client: &Client,
    scene: &str,
    item_id: i64,
    canvas: (u32, u32),
    source_width: f32,
    source_height: f32,
    mode: &str,
) -> Result<Value> {
    let (scale_x, scale_y) = match mode {
        "contain" => {
            let scale = (canvas.0 as f32 / source_width).min(canvas.1 as f32 / source_height);
            (scale, scale)
        }
        "cover" => {
            let scale = (canvas.0 as f32 / source_width).max(canvas.1 as f32 / source_height);
            (scale, scale)
        }
        "stretch" => (
            canvas.0 as f32 / source_width,
            canvas.1 as f32 / source_height,
        ),
        _ => bail!("unknown fit mode"),
    };

    client
        .scene_items()
        .set_transform(SetTransform {
            scene: SceneId::Name(scene),
            item_id,
            transform: SceneItemTransform {
                position: Some(Position {
                    x: Some(canvas.0 as f32 / 2.0),
                    y: Some(canvas.1 as f32 / 2.0),
                }),
                rotation: Some(0.0),
                scale: Some(Scale {
                    x: Some(scale_x),
                    y: Some(scale_y),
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
        .with_context(|| format!("set {mode} transform"))?;

    let observed = client
        .scene_items()
        .transform(SceneId::Name(scene), item_id)
        .await?;

    Ok(json!({
        "expectedScaleX": scale_x,
        "expectedScaleY": scale_y,
        "observedScaleX": observed.scale_x,
        "observedScaleY": observed.scale_y,
        "positionX": observed.position_x,
        "positionY": observed.position_y,
        "matches": approximately_equal(observed.scale_x, scale_x)
            && approximately_equal(observed.scale_y, scale_y)
    }))
}

async fn wait_for_image_file_event<S>(
    events: &mut Pin<&mut S>,
    source_name: &str,
    expected_path: &Path,
) -> bool
where
    S: Stream<Item = Event>,
{
    let deadline = tokio::time::Instant::now() + EVENT_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return false;
        }

        let event = tokio::time::timeout(remaining, events.next()).await;
        match event {
            Ok(Some(Event::InputSettingsChanged { id, settings }))
                if id.name == source_name
                    && settings_file(&settings).as_deref() == Some(expected_path) =>
            {
                return true;
            }
            Ok(Some(_)) => continue,
            Ok(None) | Err(_) => return false,
        }
    }
}

async fn drain_events<S>(events: &mut Pin<&mut S>)
where
    S: Stream<Item = Event>,
{
    while tokio::time::timeout(Duration::from_millis(20), events.next())
        .await
        .is_ok()
    {}
}

fn settings_file(settings: &Value) -> Option<PathBuf> {
    settings
        .get("file")
        .and_then(Value::as_str)
        .map(PathBuf::from)
}

fn approximately_equal(left: f32, right: f32) -> bool {
    (left - right).abs() <= 0.0005
}

fn ensure_readable_image(path: &Path) -> Result<()> {
    let metadata = std::fs::metadata(path)
        .with_context(|| format!("read image metadata: {}", path.display()))?;
    if !metadata.is_file() || metadata.len() == 0 {
        bail!("image fixture is not a non-empty file");
    }
    Ok(())
}
