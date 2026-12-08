mod auth;

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::broadcast::error::RecvError;

use crate::state::{
    now_ms, AppState, Author, ChatComment, ClientStat, ConnStatus, Event, MessageKind, Run,
    ServerStats,
};

use self::auth::{authorize, origin_allowed, preview_origin_allowed};

const OVERLAY_MAIN: &str = include_str!("../../../overlay/main.js");
const OVERLAY_LANE: &str = include_str!("../../../overlay/lane.js");
const OVERLAY_FIXED: &str = include_str!("../../../overlay/fixed.js");
const OVERLAY_MEASURE: &str = include_str!("../../../overlay/measure.js");
const OVERLAY_RENDER: &str = include_str!("../../../overlay/render.js");
const OVERLAY_COMMAND: &str = include_str!("../../../overlay/command.js");
const OVERLAY_CONGESTION: &str = include_str!("../../../overlay/congestion.js");
const OVERLAY_MOCK: &str = include_str!("../../../overlay/mock.js");
const OVERLAY_DELETION: &str = include_str!("../../../overlay/deletion.js");
const OVERLAY_SPEED: &str = include_str!("../../../overlay/speed.js");
const OVERLAY_SUPERCHAT: &str = include_str!("../../../overlay/superchat.js");
const OVERLAY_STYLE: &str = include_str!("../../../overlay/style.css");
const OVERLAY_INDEX: &str = include_str!("../../../overlay/index.html");

#[derive(Debug, Deserialize)]
struct AuthQuery {
    token: Option<String>,
    preview: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TestRequest {
    text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusResponse {
    status: ConnStatus,
    stats: ServerStats,
    paused: bool,
    dropped_local: u64,
    display_delay_ms: u64,
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
    error: String,
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/overlay", get(overlay_index))
        .route("/overlay/", get(overlay_index))
        .route("/preview", get(preview_index))
        .route("/overlay/{file}", get(overlay_asset))
        .route("/ws", get(ws_handler))
        .route("/{file}", get(overlay_root_asset))
        .route("/api/config", get(api_config_get).patch(api_config_patch))
        .route("/api/status", get(api_status))
        .route("/api/test", post(api_test))
        .route("/api/clear", post(api_clear))
        .route("/healthz", get(health))
        .with_state(state)
}

pub async fn bind_port(preferred: u16) -> anyhow::Result<(TcpListener, u16)> {
    let candidates = std::iter::once(preferred).chain((1..=50).map(|offset| preferred + offset));
    let mut last_error = None;
    for port in candidates {
        match TcpListener::bind(("127.0.0.1", port)).await {
            Ok(listener) => return Ok((listener, port)),
            Err(error) => last_error = Some(error),
        }
    }
    let error = last_error.unwrap_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::AddrNotAvailable,
            "no candidate port was available",
        )
    });
    Err(anyhow::Error::new(error).context("127.0.0.1 の空きポートを確保できませんでした"))
}

pub async fn serve(state: Arc<AppState>, listener: TcpListener) -> anyhow::Result<()> {
    axum::serve(listener, router(state))
        .await
        .context("ローカル HTTP サーバが停止しました")
}

async fn overlay_index(
    State(state): State<Arc<AppState>>,
    Query(query): Query<AuthQuery>,
) -> Response {
    if !authorize(&state, query.token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    asset_response(OVERLAY_INDEX, "text/html; charset=utf-8")
}

async fn preview_index() -> Response {
    asset_response(OVERLAY_INDEX, "text/html; charset=utf-8")
}

async fn overlay_asset(axum::extract::Path(file): axum::extract::Path<String>) -> Response {
    overlay_asset_response(&file)
}

async fn overlay_root_asset(axum::extract::Path(file): axum::extract::Path<String>) -> Response {
    overlay_asset_response(&file)
}

fn overlay_asset_response(file: &str) -> Response {
    let (contents, content_type) = match file {
        "main.js" => (OVERLAY_MAIN, "text/javascript; charset=utf-8"),
        "lane.js" => (OVERLAY_LANE, "text/javascript; charset=utf-8"),
        "fixed.js" => (OVERLAY_FIXED, "text/javascript; charset=utf-8"),
        "measure.js" => (OVERLAY_MEASURE, "text/javascript; charset=utf-8"),
        "render.js" => (OVERLAY_RENDER, "text/javascript; charset=utf-8"),
        "command.js" => (OVERLAY_COMMAND, "text/javascript; charset=utf-8"),
        "congestion.js" => (OVERLAY_CONGESTION, "text/javascript; charset=utf-8"),
        "mock.js" => (OVERLAY_MOCK, "text/javascript; charset=utf-8"),
        "deletion.js" => (OVERLAY_DELETION, "text/javascript; charset=utf-8"),
        "speed.js" => (OVERLAY_SPEED, "text/javascript; charset=utf-8"),
        "superchat.js" => (OVERLAY_SUPERCHAT, "text/javascript; charset=utf-8"),
        "style.css" => (OVERLAY_STYLE, "text/css; charset=utf-8"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    asset_response(contents, content_type)
}

fn asset_response(contents: &'static str, content_type: &'static str) -> Response {
    let mut response = contents.into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn health() -> impl IntoResponse {
    Json(json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION")
    }))
}

async fn api_config_get(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if !origin_allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    Json((*state.config()).clone()).into_response()
}

async fn api_config_patch(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(patch): Json<Value>,
) -> Response {
    if !origin_allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    match crate::commands::apply_config_patch(&state, &patch).await {
        Ok(next) => Json(next).into_response(),
        Err(errors) if errors.iter().any(|error| error.path == "config") => {
            let error = errors
                .into_iter()
                .next()
                .map(|error| error.message)
                .unwrap_or_else(|| "設定を保存できませんでした".into());
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse { error }),
            )
                .into_response()
        }
        Err(errors) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "errors": errors })),
        )
            .into_response(),
    }
}

async fn api_status(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if !origin_allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let metrics = state.obs_client_metrics();
    Json(StatusResponse {
        status: state.current_status(),
        stats: state.stats(),
        paused: state.paused.load(Ordering::Relaxed),
        dropped_local: metrics.dropped_local,
        display_delay_ms: metrics.display_delay_ms,
    })
    .into_response()
}

async fn api_test(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<TestRequest>,
) -> Response {
    if !origin_allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let text: String = request.text.trim().chars().take(200).collect();
    if text.is_empty() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let comment = ChatComment {
        id: format!("test:{}", now_ms()),
        received_at: now_ms(),
        author: Author {
            id: "test:local".into(),
            name: "テスト".into(),
            name_color: None,
            is_owner: false,
            is_moderator: false,
            is_member: false,
            member_months: None,
        },
        runs: vec![Run::Text { text: text.clone() }],
        text,
        superchat: None,
        membership: None,
        kind: MessageKind::Text,
    };
    state.counters.received.fetch_add(1, Ordering::Relaxed);
    state.counters.sent.fetch_add(1, Ordering::Relaxed);
    let _ = state.hub.send(Event::Chat(comment));
    StatusCode::NO_CONTENT.into_response()
}

async fn api_clear(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if !origin_allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let _ = state.hub.send(Event::Clear);
    StatusCode::NO_CONTENT.into_response()
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Query(query): Query<AuthQuery>,
) -> Response {
    let is_preview = query.preview.as_deref() == Some("1");
    let preview_authorized = is_preview && preview_origin_allowed(&state, &headers);
    if !authorize(&state, query.token.as_deref()) && !preview_authorized {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    ws.on_upgrade(move |socket| websocket(socket, state, is_preview))
}

async fn websocket(socket: WebSocket, state: Arc<AppState>, is_preview: bool) {
    let (mut sender, mut receiver) = socket.split();
    let mut events = state.hub.subscribe();
    let client_key = now_ms() as u64 ^ 0x9e37_79b9;

    if send_hello(&mut sender, &state).await.is_err() {
        return;
    }

    let mut stats_tick = tokio::time::interval(Duration::from_secs(1));
    stats_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(value) = serde_json::from_str::<Value>(&text) {
                            if value.get("type").and_then(Value::as_str) == Some("clientStats") {
                                if let Ok(stat) = serde_json::from_value::<ClientStat>(value) {
                                    state.client_stats.lock().insert(client_key, stat);
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
            event = events.recv() => {
                match event {
                    Ok(event) => {
                        let message = match serde_json::to_string(&event) {
                            Ok(message) => message,
                            Err(error) => {
                                tracing::error!(%error, "event serialization failed");
                                continue;
                            }
                        };
                        if sender.send(Message::Text(message.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(RecvError::Lagged(count)) => {
                        tracing::warn!(count, "websocket client lagged; resending hello");
                        if send_hello(&mut sender, &state).await.is_err() {
                            break;
                        }
                    }
                    Err(RecvError::Closed) => break,
                }
            }
            _ = stats_tick.tick() => {
                let stats = Event::Stats(state.stats());
                let Ok(message) = serde_json::to_string(&stats) else {
                    continue;
                };
                if sender.send(Message::Text(message.into())).await.is_err() {
                    break;
                }
            }
        }
    }

    state.client_stats.lock().remove(&client_key);
    if is_preview {
        tracing::debug!("preview websocket disconnected");
    }
}

async fn send_hello(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    state: &Arc<AppState>,
) -> Result<(), ()> {
    let hello = Event::Hello(state.hello());
    let message = serde_json::to_string(&hello).map_err(|_| ())?;
    sender
        .send(Message::Text(message.into()))
        .await
        .map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use reqwest::StatusCode as ClientStatus;
    use tokio::net::TcpListener;

    use crate::config::Config;
    use crate::state::ErrorKind;

    use super::*;

    async fn test_server() -> (String, Arc<AppState>, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("listen");
        let port = listener.local_addr().expect("addr").port();
        let config_path = std::env::temp_dir().join(format!(
            "nicoflow-server-test-{}-{port}.json",
            std::process::id()
        ));
        let state = AppState::with_config_path(Config::default(), port, config_path.clone());
        let server_state = state.clone();
        let task = tokio::spawn(async move {
            let _ = serve(server_state, listener).await;
            let _ = std::fs::remove_file(config_path);
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        (format!("http://127.0.0.1:{port}"), state, task)
    }

    #[tokio::test]
    async fn health_is_public_and_overlay_requires_a_token() {
        let (base, state, task) = test_server().await;
        let health = reqwest::get(format!("{base}/healthz"))
            .await
            .expect("health");
        assert_eq!(health.status(), ClientStatus::OK);
        let unauthorized = reqwest::get(format!("{base}/overlay"))
            .await
            .expect("overlay");
        assert_eq!(unauthorized.status(), ClientStatus::UNAUTHORIZED);
        let authorized = reqwest::get(format!("{base}/overlay?token={}", state.token()))
            .await
            .expect("overlay");
        assert_eq!(authorized.status(), ClientStatus::OK);
        assert!(authorized
            .headers()
            .get("cache-control")
            .expect("cache header")
            .to_str()
            .expect("header")
            .contains("no-store"));
        let preview = reqwest::get(format!("{base}/preview"))
            .await
            .expect("preview");
        assert_eq!(preview.status(), ClientStatus::OK);
        let preview_body = preview.text().await.expect("preview body");
        assert!(!preview_body.contains(&state.token()));
        for asset in [
            "main.js",
            "command.js",
            "congestion.js",
            "deletion.js",
            "fixed.js",
            "lane.js",
            "measure.js",
            "mock.js",
            "render.js",
            "speed.js",
            "superchat.js",
            "style.css",
        ] {
            let root = reqwest::get(format!("{base}/{asset}"))
                .await
                .expect("root overlay asset");
            assert_eq!(root.status(), ClientStatus::OK);
            let nested = reqwest::get(format!("{base}/overlay/{asset}"))
                .await
                .expect("nested overlay asset");
            assert_eq!(nested.status(), ClientStatus::OK);
        }
        task.abort();
    }

    #[tokio::test]
    async fn config_patch_updates_state_and_broadcasts() {
        let (base, state, task) = test_server().await;
        let mut events = state.hub.subscribe();
        let client = reqwest::Client::new();
        let response = client
            .patch(format!("{base}/api/config"))
            .json(&json!({"overlay":{"durationMs":9000}}))
            .send()
            .await
            .expect("patch");
        assert_eq!(response.status(), ClientStatus::OK);
        assert_eq!(state.overlay().duration_ms, 9000);
        let event = events.recv().await.expect("config event");
        assert!(matches!(event, Event::Config { .. }));
        task.abort();
    }

    #[tokio::test]
    async fn api_rejects_foreign_origins() {
        let (base, _state, task) = test_server().await;
        let response = reqwest::Client::new()
            .get(format!("{base}/api/config"))
            .header("origin", "https://evil.test")
            .send()
            .await
            .expect("request");
        assert_eq!(response.status(), ClientStatus::FORBIDDEN);
        task.abort();
    }

    #[tokio::test]
    async fn status_exposes_obs_queue_delay_and_local_drops() {
        let (base, state, task) = test_server().await;
        state.client_stats.lock().insert(
            7,
            ClientStat {
                client: "overlay".into(),
                on_screen: 8,
                queued: 2,
                dropped_local: 3,
                display_delay_ms: 1450,
            },
        );

        let response = reqwest::Client::new()
            .get(format!("{base}/api/status"))
            .send()
            .await
            .expect("status");
        assert_eq!(response.status(), ClientStatus::OK);
        let value = response.json::<Value>().await.expect("json");
        assert_eq!(value["stats"]["queueHint"], 2);
        assert_eq!(value["stats"]["obsClientsOnScreen"], 8);
        assert_eq!(value["droppedLocal"], 3);
        assert_eq!(value["displayDelayMs"], 1450);
        task.abort();
    }

    #[tokio::test]
    async fn bind_port_falls_back_when_preferred_is_occupied() {
        let occupied = TcpListener::bind(("127.0.0.1", 0)).await.expect("occupied");
        let preferred = occupied.local_addr().expect("addr").port();
        let (_listener, selected) = bind_port(preferred).await.expect("fallback");
        assert_ne!(selected, preferred);
    }

    #[test]
    fn error_kind_is_serializable_for_api_contract() {
        let value = serde_json::to_value(ConnStatus::Error {
            kind: ErrorKind::Config,
            message: "bad".into(),
            hint: None,
        })
        .expect("status");
        assert_eq!(value["state"], "error");
        assert_eq!(value["kind"], "config");
    }
}
