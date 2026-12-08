use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result};
use obws::{
    requests::{inputs::InputId, EventSubscription},
    Client,
};
use serde_json::{json, Value};

#[tokio::main]
async fn main() -> Result<()> {
    let input_name = std::env::args().nth(1).context("input name is required")?;
    let expected_file = PathBuf::from(
        std::env::args()
            .nth(2)
            .context("expected file is required")?,
    );

    let client = Client::connect_with_config(obws::client::ConnectConfig {
        host: "127.0.0.1",
        port: 4455,
        password: None::<&str>,
        event_subscriptions: None::<EventSubscription>,
        broadcast_capacity: 16,
        connect_timeout: Duration::from_secs(5),
        dangerous: None,
    })
    .await
    .context("connect to OBS WebSocket")?;

    let settings = client
        .inputs()
        .settings::<Value>(InputId::Name(&input_name))
        .await?
        .settings;
    let stream = client.streaming().status().await?;
    let actual_file = settings.get("file").and_then(Value::as_str);
    let matches_expected =
        actual_file.is_some_and(|path| same_file(Path::new(path), &expected_file));

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "fileMatchesExpected": matches_expected,
            "fileName": actual_file.and_then(|path| Path::new(path).file_name()).and_then(|name| name.to_str()),
            "streamActive": stream.active,
            "reconnecting": stream.reconnecting,
            "duration": format!("{:?}", stream.duration),
            "congestion": stream.congestion,
            "skippedFrames": stream.skipped_frames,
            "totalFrames": stream.total_frames
        }))?
    );
    Ok(())
}

fn same_file(left: &Path, right: &Path) -> bool {
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}
