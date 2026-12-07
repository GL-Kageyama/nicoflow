use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde::Serialize;
use serde_json::{json, Value};

use crate::source::extract_video_id_candidate;
use crate::source::innertube::USER_AGENT;
use crate::source::parse::{
    extract_json_after, innertube_params, live_continuation, parse_actions,
};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: &'static str,
    pub label: &'static str,
    pub ok: bool,
    pub message: String,
    pub action: Option<CheckAction>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckAction {
    pub id: &'static str,
    pub label: &'static str,
}

struct Endpoints {
    root: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            root: "https://www.youtube.com".into(),
        }
    }
}

pub async fn run(state: &Arc<AppState>) -> Vec<Check> {
    run_with(state, Endpoints::default()).await
}

async fn run_with(state: &Arc<AppState>, endpoints: Endpoints) -> Vec<Check> {
    let client = Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .unwrap_or_else(|_| Client::new());
    let internet = check_internet(&client, &endpoints.root).await;

    let input = std::env::var("NICOFLOW_TEST_LIVE_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            let last = state.last_url.lock().clone();
            if last.is_empty() {
                state.config().source.url.clone()
            } else {
                last
            }
        });
    let video_id = extract_video_id_candidate(&input).ok();
    if input.trim().is_empty() || video_id.is_none() {
        let message = if input.trim().is_empty() {
            "配信 URL が未設定です。".to_string()
        } else {
            "YouTube Live の URL を確認してください。".to_string()
        };
        return vec![
            internet,
            Check::fail(
                "youtubePage",
                "YouTube ページ取得",
                message.clone(),
                Some(action("focus-url", "URL を入力")),
            ),
            Check::fail(
                "continuation",
                "チャット継続トークン抽出",
                "ページ取得後に確認します。",
                None,
            ),
            Check::fail(
                "poll",
                "ポーリング 1 回",
                "継続トークン取得後に確認します。",
                None,
            ),
            font_placeholder(),
            check_obs(),
            check_local_port(&client, state.port).await,
        ];
    }

    let video_id = video_id.expect("checked above");
    let page_url = format!(
        "{}/live_chat?is_popout=1&v={}&hl=ja",
        endpoints.root, video_id
    );
    let page_result = fetch_text(&client, &page_url).await;
    let (page_check, html) = match page_result {
        Ok(html) => (
            Check::pass(
                "youtubePage",
                "YouTube ページ取得",
                "チャットページを取得できました。",
            ),
            Some(html),
        ),
        Err(error) => (
            Check::fail(
                "youtubePage",
                "YouTube ページ取得",
                error,
                Some(action("retry", "再試行")),
            ),
            None,
        ),
    };

    let parsed = html.as_deref().and_then(|html| {
        let (api_key, client_version) = innertube_params(html).ok()?;
        let initial =
            serde_json::from_str::<Value>(extract_json_after(html, "ytInitialData")?).ok()?;
        let continuation = live_continuation(&initial)?;
        Some((api_key, client_version, continuation))
    });
    let continuation_check = match &parsed {
        Some(_) => Check::pass(
            "continuation",
            "チャット継続トークン抽出",
            "継続トークンを抽出できました。",
        ),
        None => Check::fail(
            "continuation",
            "チャット継続トークン抽出",
            if html.is_some() {
                "チャット継続トークンを抽出できませんでした。"
            } else {
                "ページ取得後に確認します。"
            },
            Some(action("retry", "再試行")),
        ),
    };

    let poll_check = match &parsed {
        Some((api_key, client_version, continuation)) => {
            check_poll(
                &client,
                &endpoints.root,
                api_key,
                client_version,
                continuation,
            )
            .await
        }
        None => Check::fail(
            "poll",
            "ポーリング 1 回",
            "継続トークン取得後に確認します。",
            None,
        ),
    };

    vec![
        internet,
        page_check,
        continuation_check,
        poll_check,
        font_placeholder(),
        check_obs(),
        check_local_port(&client, state.port).await,
    ]
}

async fn check_internet(client: &Client, root: &str) -> Check {
    let url = format!("{root}/generate_204");
    match client.get(url).send().await {
        Ok(response) if response.status().is_success() || response.status().is_redirection() => {
            Check::pass("internet", "インターネット接続", "YouTube に到達できます。")
        }
        Ok(response) => Check::fail(
            "internet",
            "インターネット接続",
            format!("YouTube から HTTP {} が返りました。", response.status()),
            Some(action("retry", "再試行")),
        ),
        Err(error) => Check::fail(
            "internet",
            "インターネット接続",
            format!("接続できませんでした: {error}"),
            Some(action("retry", "再試行")),
        ),
    }
}

async fn fetch_text(client: &Client, url: &str) -> Result<String, String> {
    let response = client
        .get(url)
        .header("cookie", "SOCS=CAI")
        .header("user-agent", USER_AGENT)
        .send()
        .await
        .map_err(|error| format!("ページを取得できませんでした: {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "ページ取得で HTTP {} が返りました。",
            response.status()
        ));
    }
    response
        .text()
        .await
        .map_err(|error| format!("ページ本文を読み取れませんでした: {error}"))
}

async fn check_poll(
    client: &Client,
    root: &str,
    api_key: &str,
    client_version: &str,
    continuation: &str,
) -> Check {
    let body = json!({
        "context": {
            "client": {
                "clientName": "WEB",
                "clientVersion": client_version,
                "hl": "ja",
                "gl": "JP"
            }
        },
        "continuation": continuation
    });
    let response = client
        .post(format!("{root}/youtubei/v1/live_chat/get_live_chat"))
        .query(&[("key", api_key), ("prettyPrint", "false")])
        .header("cookie", "SOCS=CAI")
        .header("user-agent", USER_AGENT)
        .header("x-youtube-client-name", "1")
        .header("x-youtube-client-version", client_version)
        .json(&body)
        .send()
        .await;
    let response = match response {
        Ok(response) => response,
        Err(error) => {
            return Check::fail(
                "poll",
                "ポーリング 1 回",
                format!("ポーリングに失敗しました: {error}"),
                Some(action("retry", "再試行")),
            )
        }
    };
    if response.status() != StatusCode::OK {
        return Check::fail(
            "poll",
            "ポーリング 1 回",
            format!("ポーリングで HTTP {} が返りました。", response.status()),
            Some(action("retry", "再試行")),
        );
    }
    match response.json::<Value>().await {
        Ok(value) => {
            let actions = parse_actions(&value).len();
            Check::pass(
                "poll",
                "ポーリング 1 回",
                format!("応答を受信しました（イベント {actions} 件）。"),
            )
        }
        Err(error) => Check::fail(
            "poll",
            "ポーリング 1 回",
            format!("応答 JSON を解析できませんでした: {error}"),
            Some(action("retry", "再試行")),
        ),
    }
}

async fn check_local_port(client: &Client, port: u16) -> Check {
    let url = format!("http://127.0.0.1:{port}/healthz");
    match client.get(url).send().await {
        Ok(response) if response.status().is_success() => Check::pass(
            "port",
            "ローカルサーバ待受",
            format!("127.0.0.1:{port} で応答しています。"),
        ),
        Ok(response) => Check::fail(
            "port",
            "ローカルサーバ待受",
            format!("HTTP {} が返りました。", response.status()),
            Some(action("retry", "再試行")),
        ),
        Err(error) => Check::fail(
            "port",
            "ローカルサーバ待受",
            format!("127.0.0.1:{port} に接続できません: {error}"),
            Some(action("retry", "再試行")),
        ),
    }
}

fn font_placeholder() -> Check {
    Check::fail(
        "font",
        "フォント読み込み",
        "WebView 側で確認します。",
        Some(action("focus-font", "フォント設定")),
    )
}

fn check_obs() -> Check {
    let Some(path) = obs_config_path() else {
        return Check::fail(
            "obs",
            "OBS 接続 / シーン取得",
            "OBS の設定場所を特定できませんでした。",
            Some(action("obs-help", "OBS の準備")),
        );
    };
    if !path.exists() {
        return Check::fail(
            "obs",
            "OBS 接続 / シーン取得",
            "OBS の websocket 設定が見つかりません。OBS 28 以降で有効にしてください。",
            Some(action("obs-help", "OBS の準備")),
        );
    }
    Check::fail(
        "obs",
        "OBS 接続 / シーン取得",
        "設定は見つかりました。OBS のシーン確認は M3 の自動連携で有効になります。",
        Some(action("obs-help", "OBS の準備")),
    )
}

fn obs_config_path() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home).join(
                "Library/Application Support/obs-studio/plugin_config/obs-websocket/config.json",
            )
        })
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|appdata| {
            PathBuf::from(appdata).join("obs-studio/plugin_config/obs-websocket/config.json")
        })
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home).join(".config/obs-studio/plugin_config/obs-websocket/config.json")
        })
    }
}

fn action(id: &'static str, label: &'static str) -> CheckAction {
    CheckAction { id, label }
}

impl Check {
    fn pass(id: &'static str, label: &'static str, message: impl Into<String>) -> Self {
        Self {
            id,
            label,
            ok: true,
            message: message.into(),
            action: None,
        }
    }

    fn fail(
        id: &'static str,
        label: &'static str,
        message: impl Into<String>,
        action: Option<CheckAction>,
    ) -> Self {
        Self {
            id,
            label,
            ok: false,
            message: message.into(),
            action,
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::extract::State;
    use axum::routing::{get, post};
    use axum::{Json, Router};
    use tokio::net::TcpListener;

    use crate::config::Config;
    use crate::state::AppState;

    use super::*;

    async fn test_endpoint() -> (String, tokio::task::JoinHandle<()>) {
        async fn internet() -> StatusCode {
            StatusCode::NO_CONTENT
        }
        async fn page() -> &'static str {
            include_str!("../../testdata/watch_basic.html")
        }
        async fn poll(State(calls): State<Arc<std::sync::atomic::AtomicUsize>>) -> Json<Value> {
            calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Json(
                serde_json::from_str(include_str!("../../testdata/live_chat_basic.json"))
                    .expect("fixture"),
            )
        }
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let app = Router::new()
            .route("/generate_204", get(internet))
            .route("/live_chat", get(page))
            .route(
                "/youtubei/v1/live_chat/get_live_chat",
                post(poll).with_state(calls),
            )
            .route("/healthz", get(|| async { Json(json!({"ok": true})) }));
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("listen");
        let port = listener.local_addr().expect("addr").port();
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.expect("server");
        });
        (format!("http://127.0.0.1:{port}"), task)
    }

    #[tokio::test]
    async fn reports_all_seven_checks_with_success_and_failure() {
        let (root, task) = test_endpoint().await;
        let port = root.rsplit(':').next().expect("port").parse().expect("u16");
        let state = AppState::new(Config::default(), port);
        *state.last_url.lock() = "https://www.youtube.com/live/dQw4w9WgXcQ".into();

        let checks = run_with(&state, Endpoints { root: root.clone() }).await;
        assert_eq!(checks.len(), 7);
        assert_eq!(
            checks.iter().map(|check| check.id).collect::<Vec<_>>(),
            [
                "internet",
                "youtubePage",
                "continuation",
                "poll",
                "font",
                "obs",
                "port"
            ]
        );
        assert!(checks[0].ok);
        assert!(checks[1].ok);
        assert!(checks[2].ok);
        assert!(checks[3].ok);
        assert!(!checks[4].ok);
        assert!(checks[6].ok);
        task.abort();
    }

    #[tokio::test]
    async fn missing_url_fails_youtube_checks_with_actions() {
        let state = AppState::new(Config::default(), 8787);
        let checks = run_with(
            &state,
            Endpoints {
                root: "http://127.0.0.1:9".into(),
            },
        )
        .await;
        assert_eq!(checks.len(), 7);
        assert!(!checks[1].ok);
        assert!(checks[1]
            .action
            .as_ref()
            .is_some_and(|action| action.id == "focus-url"));
    }
}
