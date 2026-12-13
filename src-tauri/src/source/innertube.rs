use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use tokio::sync::mpsc::Sender;

use super::parse::{
    extract_json_after, innertube_context, innertube_params, is_live, live_continuation,
    next_continuation, parse_actions, ParsedAction,
};
use super::{Source, SourceError};
use crate::state::{now_ms, ConnStatus, ErrorKind, Event};

pub(crate) const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) \
AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";

pub struct Innertube {
    client: Client,
    base_url: String,
    video_id: String,
    lang: String,
    api_key: String,
    client_version: String,
    client_context: Value,
    continuation: Option<String>,
    initial_actions: Vec<ParsedAction>,
    waiting_for_start: bool,
    was_live: bool,
}

struct PollResult {
    actions: Vec<ParsedAction>,
    timeout_ms: u64,
}

impl Innertube {
    pub fn new(video_id: String, lang: String) -> Self {
        Self::new_with_base(video_id, lang, "https://www.youtube.com")
    }

    fn new_with_base(video_id: String, lang: String, base_url: &str) -> Self {
        Self {
            client: Client::builder()
                .timeout(Duration::from_secs(15))
                .build()
                .unwrap_or_else(|_| Client::new()),
            base_url: base_url.trim_end_matches('/').into(),
            video_id,
            lang,
            api_key: String::new(),
            client_version: String::new(),
            client_context: json!({}),
            continuation: None,
            initial_actions: Vec::new(),
            waiting_for_start: false,
            was_live: false,
        }
    }

    pub async fn resolve(&mut self) -> Result<(), SourceError> {
        let url = format!(
            "{}/live_chat?is_popout=1&v={}&hl={}",
            self.base_url, self.video_id, self.lang
        );
        let response = self
            .client
            .get(url)
            .header("cookie", "SOCS=CAI")
            .header("user-agent", USER_AGENT)
            .send()
            .await
            .map_err(network_error)?;
        let status = response.status();
        if !status.is_success() {
            return Err(http_error(status));
        }
        let html = response.text().await.map_err(network_error)?;
        if is_live_chat_access_error(&html) {
            return Err(SourceError::LoginRequired);
        }
        let (api_key, client_version) =
            innertube_params(&html).map_err(|error| SourceError::Parse(error.to_string()))?;
        let client_context =
            innertube_context(&html).map_err(|error| SourceError::Parse(error.to_string()))?;
        let initial_text = extract_json_after(&html, "ytInitialData")
            .ok_or_else(|| SourceError::Parse("ytInitialData not found".into()))?;
        let initial = serde_json::from_str::<Value>(initial_text)
            .map_err(|error| SourceError::Parse(error.to_string()))?;
        let continuation = match live_continuation(&initial) {
            Some(continuation) => continuation,
            None if self.was_live => return Err(SourceError::Ended),
            None => return Err(SourceError::ChatDisabled),
        };

        self.api_key = api_key;
        self.client_version = client_version;
        self.client_context = client_context;
        self.continuation = Some(continuation);
        self.initial_actions = parse_actions(&initial);
        self.waiting_for_start = is_live(&initial) == Some(false);
        Ok(())
    }

    async fn poll_once(&mut self) -> Result<PollResult, SourceError> {
        let continuation = self.continuation.clone().ok_or(SourceError::Parse(
            "continuation is missing before poll".into(),
        ))?;
        let mut context = self.client_context.clone();
        if let Some(client) = context.get_mut("client").and_then(Value::as_object_mut) {
            client.insert("clientName".into(), Value::String("WEB".into()));
            client.insert(
                "clientVersion".into(),
                Value::String(self.client_version.clone()),
            );
            client.insert("hl".into(), Value::String(self.lang.clone()));
            client.insert("gl".into(), Value::String("JP".into()));
        }
        let body = json!({
            "context": context,
            "continuation": continuation
        });
        let response = self
            .client
            .post(format!(
                "{}/youtubei/v1/live_chat/get_live_chat",
                self.base_url
            ))
            .query(&[("key", self.api_key.as_str()), ("prettyPrint", "false")])
            .header("cookie", "SOCS=CAI")
            .header("user-agent", USER_AGENT)
            .header("x-youtube-client-name", "1")
            .header("x-youtube-client-version", &self.client_version)
            .json(&body)
            .send()
            .await
            .map_err(network_error)?;
        let status = response.status();
        if !status.is_success() {
            return Err(http_error(status));
        }
        let payload = response.json::<Value>().await.map_err(network_error)?;
        let actions = parse_actions(&payload);
        let (next, timeout_ms) = next_continuation(&payload).unwrap_or_default();
        self.continuation = if next.is_empty() { None } else { Some(next) };
        Ok(PollResult {
            actions,
            timeout_ms: timeout_ms.max(2000),
        })
    }

    async fn backoff(&self, attempt: u32, cancel: &AtomicBool) -> bool {
        let delay = backoff_delay(attempt);
        for _ in 0..delay / 100 {
            if cancel.load(Ordering::Relaxed) {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        !cancel.load(Ordering::Relaxed)
    }
}

#[async_trait]
impl Source for Innertube {
    async fn run(&mut self, tx: Sender<Event>, cancel: Arc<AtomicBool>) -> Result<(), SourceError> {
        let _ = tx
            .send(Event::Status {
                state: ConnStatus::Resolving,
            })
            .await;
        self.resolve().await?;
        let _ = tx
            .send(Event::Status {
                state: if self.waiting_for_start {
                    ConnStatus::WaitingForStart
                } else {
                    ConnStatus::Connecting
                },
            })
            .await;

        let mut failures = 0_u32;
        let mut parse_failures = 0_u32;
        let mut live_announced = false;

        let initial_actions = std::mem::take(&mut self.initial_actions);
        let has_initial_user_message = initial_actions.iter().any(|action| {
            matches!(
                action,
                ParsedAction::Chat(comment)
                    if comment.kind != crate::state::MessageKind::Membership
            )
        });
        if self.waiting_for_start && has_initial_user_message {
            self.waiting_for_start = false;
        }
        if !self.waiting_for_start && !initial_actions.is_empty() {
            live_announced = true;
            self.was_live = true;
            let _ = tx
                .send(Event::Status {
                    state: ConnStatus::Live { since: now_ms() },
                })
                .await;
        }
        for action in initial_actions {
            if tx.send(action_event(action)).await.is_err() {
                return Err(SourceError::Cancelled);
            }
        }

        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(SourceError::Cancelled);
            }
            if self.continuation.is_none() {
                match self.resolve().await {
                    Ok(()) => {}
                    Err(SourceError::NotFound) => return Err(SourceError::NotFound),
                    Err(error) if error.is_fatal() => return Err(error),
                    Err(error) => {
                        failures += 1;
                        live_announced = false;
                        if matches!(error, SourceError::Parse(_)) {
                            parse_failures += 1;
                            if parse_failures >= 3 {
                                return Err(error);
                            }
                        }
                        send_reconnecting(&tx, failures, &error).await;
                        if !self.backoff(failures, &cancel).await {
                            return Err(SourceError::Cancelled);
                        }
                        continue;
                    }
                }
                let _ = tx
                    .send(Event::Status {
                        state: if self.waiting_for_start {
                            ConnStatus::WaitingForStart
                        } else {
                            ConnStatus::Connecting
                        },
                    })
                    .await;
            }

            match self.poll_once().await {
                Ok(result) => {
                    failures = 0;
                    parse_failures = 0;
                    let has_user_message = result.actions.iter().any(|action| {
                        matches!(
                            action,
                            ParsedAction::Chat(comment)
                                if comment.kind != crate::state::MessageKind::Membership
                        )
                    });
                    if self.waiting_for_start && has_user_message {
                        self.waiting_for_start = false;
                    }
                    if !self.waiting_for_start && !live_announced {
                        live_announced = true;
                        self.was_live = true;
                        let _ = tx
                            .send(Event::Status {
                                state: ConnStatus::Live { since: now_ms() },
                            })
                            .await;
                    }
                    for action in result.actions {
                        if tx.send(action_event(action)).await.is_err() {
                            return Err(SourceError::Cancelled);
                        }
                    }
                    tokio::select! {
                        _ = wait_for_cancel(&cancel) => return Err(SourceError::Cancelled),
                        _ = tokio::time::sleep(Duration::from_millis(result.timeout_ms)) => {}
                    }
                }
                Err(SourceError::Ended) => return Err(SourceError::Ended),
                Err(SourceError::Cancelled) => return Err(SourceError::Cancelled),
                Err(error) if error.is_fatal() => return Err(error),
                Err(error) => {
                    failures += 1;
                    live_announced = false;
                    if matches!(error, SourceError::Parse(_)) {
                        parse_failures += 1;
                        if parse_failures >= 3 {
                            return Err(error);
                        }
                    }
                    self.continuation = None;
                    send_reconnecting(&tx, failures, &error).await;
                    if !self.backoff(failures, &cancel).await {
                        return Err(SourceError::Cancelled);
                    }
                }
            }
        }
    }
}

pub fn extract_video_id(input: &str) -> Result<String, SourceError> {
    let value = input.trim();
    if is_video_id(value) {
        return Ok(value.to_owned());
    }

    let without_fragment = value.split('#').next().unwrap_or(value);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);
    if let Some((_, query)) = without_fragment.split_once('?') {
        for pair in query.split('&') {
            if let Some(id) = pair.strip_prefix("v=") {
                if is_video_id(id) {
                    return Ok(id.to_owned());
                }
            }
        }
    }

    let candidate = without_query.trim_end_matches('/');
    let id = if let Some(index) = candidate.find("/live/") {
        candidate.get(index + 6..)
    } else if let Some(index) = candidate.find("/shorts/") {
        candidate.get(index + 8..)
    } else if let Some(index) = candidate.find("youtu.be/") {
        candidate.get(index + 9..)
    } else {
        None
    }
    .and_then(|tail| tail.split(['/', '?', '&']).next())
    .unwrap_or_default();
    if is_video_id(id) {
        Ok(id.to_owned())
    } else {
        Err(SourceError::InvalidVideoId)
    }
}

fn is_video_id(value: &str) -> bool {
    value.len() == 11
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn is_live_chat_access_error(html: &str) -> bool {
    html.contains("チャットをご利用いただけません")
        || html.contains("この動画は再生できません")
        || html.contains("Something went wrong")
}

fn action_event(action: ParsedAction) -> Event {
    match action {
        ParsedAction::Chat(comment) => Event::Chat(comment),
        ParsedAction::Delete(id) => Event::Delete { id },
        ParsedAction::DeleteAuthor(author_id) => Event::DeleteAuthor { author_id },
    }
}

fn network_error(error: reqwest::Error) -> SourceError {
    SourceError::Network(error.to_string())
}

fn http_error(status: StatusCode) -> SourceError {
    match status {
        StatusCode::NOT_FOUND => SourceError::NotFound,
        StatusCode::GONE => SourceError::Ended,
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => SourceError::LoginRequired,
        _ => SourceError::Http(status.as_u16()),
    }
}

async fn send_reconnecting(tx: &Sender<Event>, attempt: u32, error: &SourceError) {
    let next_in_ms = backoff_delay(attempt);
    let _ = tx
        .send(Event::Status {
            state: ConnStatus::Reconnecting {
                attempt,
                next_in_ms,
                reason: error.to_string(),
            },
        })
        .await;
}

fn backoff_delay(attempt: u32) -> u64 {
    let base = 1000_u64
        .saturating_mul(2_u64.saturating_pow(attempt.saturating_sub(1).min(6)))
        .min(60_000);
    let jitter_percent = 80 + (u64::from(attempt).wrapping_mul(17) % 41);
    (base.saturating_mul(jitter_percent) / 100).min(60_000)
}

async fn wait_for_cancel(cancel: &AtomicBool) {
    while !cancel.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub fn error_status(error: &SourceError) -> ConnStatus {
    let kind = match error {
        SourceError::InvalidVideoId => ErrorKind::InvalidUrl,
        SourceError::NotFound => ErrorKind::NotFound,
        SourceError::ChatDisabled => ErrorKind::ChatDisabled,
        SourceError::LoginRequired => ErrorKind::LoginRequired,
        SourceError::Parse(_) => ErrorKind::Parse,
        SourceError::Replay(_) => ErrorKind::Parse,
        SourceError::Network(_) | SourceError::Http(_) => ErrorKind::Network,
        SourceError::Ended | SourceError::Cancelled => ErrorKind::Internal,
    };
    ConnStatus::Error {
        kind,
        message: error.user_message().into(),
        hint: error.hint().map(str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use axum::extract::State;
    use axum::response::{IntoResponse, Response};
    use axum::routing::{get, post};
    use axum::{Json, Router};
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn extracts_supported_youtube_url_shapes_and_direct_ids() {
        let id = "dQw4w9WgXcQ";
        for input in [
            id,
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=10",
            "https://www.youtube.com/live/dQw4w9WgXcQ?feature=share",
            "https://youtu.be/dQw4w9WgXcQ",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
        ] {
            assert_eq!(extract_video_id(input).expect("video id"), id);
        }
    }

    #[test]
    fn rejects_invalid_video_ids() {
        assert!(matches!(
            extract_video_id("https://example.com/not-youtube"),
            Err(SourceError::InvalidVideoId)
        ));
    }

    #[test]
    fn user_agent_is_accepted_by_youtube_live_chat() {
        assert!(USER_AGENT.contains("Chrome/159.0.0.0"));
    }

    #[test]
    fn live_chat_access_error_pages_are_not_reported_as_parse_failures() {
        for html in [
            "<h1>チャットをご利用いただけません</h1>",
            "<h1>この動画は再生できません</h1>",
            "<title>Something went wrong</title>",
        ] {
            assert!(is_live_chat_access_error(html));
        }
        assert!(!is_live_chat_access_error(
            r#"<script>ytcfg.set({"INNERTUBE_API_KEY":"test"});</script>"#
        ));
    }

    #[tokio::test]
    async fn live_chat_access_error_page_maps_to_login_required() {
        let (base, task, _) = fake_youtube(
            "<h1>この動画は再生できません</h1>".into(),
            "{}".into(),
            false,
        )
        .await;
        let mut source = Innertube::new_with_base("dQw4w9WgXcQ".into(), "ja".into(), &base);
        assert!(matches!(
            source.resolve().await,
            Err(SourceError::LoginRequired)
        ));
        task.abort();
    }

    #[tokio::test]
    async fn sends_existing_chat_actions_from_the_initial_page() {
        let initial_action = json!({
            "addChatItemAction": {
                "item": {
                    "liveChatTextMessageRenderer": {
                        "id": "initial-message",
                        "authorExternalChannelId": "initial-author",
                        "authorName": {"simpleText": "Initial viewer"},
                        "message": {"runs": [{"text": "already in chat"}]}
                    }
                }
            }
        });
        let page = include_str!("../../../testdata/watch_basic.html").replacen(
            "\"continuations\": [",
            &format!("\"actions\": [{initial_action}], \"continuations\": ["),
            1,
        );
        let body = include_str!("../../../testdata/live_chat_basic.json").to_owned();
        let (base, task, _) = fake_youtube(page, body, false).await;
        let (tx, mut rx) = tokio::sync::mpsc::channel(32);
        let cancel = Arc::new(AtomicBool::new(false));
        let source_cancel = cancel.clone();
        let mut source = Innertube::new_with_base("dQw4w9WgXcQ".into(), "ja".into(), &base);
        let source_task = tokio::spawn(async move { source.run(tx, source_cancel).await });

        let mut initial_id = None;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
        while tokio::time::Instant::now() < deadline {
            let Ok(Some(event)) = tokio::time::timeout(Duration::from_millis(500), rx.recv()).await
            else {
                continue;
            };
            if let Event::Chat(comment) = event {
                if comment.id == "yt:initial-message" {
                    initial_id = Some(comment.id);
                    break;
                }
            }
        }
        assert_eq!(initial_id.as_deref(), Some("yt:initial-message"));
        cancel.store(true, Ordering::Relaxed);
        assert!(matches!(
            source_task.await.expect("join"),
            Err(SourceError::Cancelled)
        ));
        task.abort();
    }

    #[test]
    fn maps_source_errors_to_user_facing_status() {
        let status = error_status(&SourceError::ChatDisabled);
        let value = serde_json::to_value(status).expect("status");
        assert_eq!(value["state"], "error");
        assert_eq!(value["kind"], "chatDisabled");
        assert!(value["hint"].as_str().is_some());

        let status = error_status(&SourceError::Replay("invalid line".into()));
        let value = serde_json::to_value(status).expect("replay status");
        assert_eq!(value["kind"], "parse");
        assert_eq!(value["message"], "リプレイファイルを読み込めませんでした。");
    }

    #[tokio::test]
    async fn backoff_returns_immediately_when_cancelled() {
        let instance = Innertube::new("dQw4w9WgXcQ".into(), "ja".into());
        let cancel = AtomicBool::new(true);
        assert!(!instance.backoff(4, &cancel).await);
    }

    #[test]
    fn backoff_is_exponential_and_bounded() {
        assert!((800..=1200).contains(&backoff_delay(1)));
        assert!((1600..=2400).contains(&backoff_delay(2)));
        assert!(backoff_delay(9) <= 60_000);
    }

    #[tokio::test]
    async fn reports_waiting_before_an_upcoming_live_starts() {
        let page = include_str!("../../../testdata/watch_basic.html")
            .replace("\"isLive\": true", "\"isLive\": false");
        let empty = include_str!("../../../testdata/live_chat_nocont.json");
        let (base, task, _) = fake_youtube(page, empty.into(), false).await;
        let (tx, mut rx) = tokio::sync::mpsc::channel(32);
        let cancel = Arc::new(AtomicBool::new(false));
        let source_cancel = cancel.clone();
        let mut source = Innertube::new_with_base("dQw4w9WgXcQ".into(), "ja".into(), &base);
        let source_task = tokio::spawn(async move { source.run(tx, source_cancel).await });

        let mut waiting = false;
        while let Ok(Some(Event::Status { state })) =
            tokio::time::timeout(Duration::from_millis(500), rx.recv()).await
        {
            if matches!(state, ConnStatus::WaitingForStart) {
                waiting = true;
                break;
            }
        }
        assert!(waiting);
        cancel.store(true, Ordering::Relaxed);
        assert!(matches!(
            source_task.await.expect("join"),
            Err(SourceError::Cancelled)
        ));
        task.abort();
    }

    #[tokio::test]
    async fn reconnects_after_a_transient_poll_failure() {
        let page = include_str!("../../../testdata/watch_basic.html").to_owned();
        let body = include_str!("../../../testdata/live_chat_basic.json").to_owned();
        let (base, task, _) = fake_youtube(page, body, true).await;
        let (tx, mut rx) = tokio::sync::mpsc::channel(64);
        let cancel = Arc::new(AtomicBool::new(false));
        let source_cancel = cancel.clone();
        let mut source = Innertube::new_with_base("dQw4w9WgXcQ".into(), "ja".into(), &base);
        let source_task = tokio::spawn(async move { source.run(tx, source_cancel).await });

        let mut live_count = 0;
        let mut saw_reconnecting = false;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(7);
        while tokio::time::Instant::now() < deadline {
            let Ok(Some(event)) = tokio::time::timeout(Duration::from_secs(4), rx.recv()).await
            else {
                break;
            };
            if let Event::Status { state } = event {
                match state {
                    ConnStatus::Live { .. } => live_count += 1,
                    ConnStatus::Reconnecting { attempt, .. } => {
                        assert_eq!(attempt, 1);
                        saw_reconnecting = true;
                    }
                    _ => {}
                }
                if live_count == 2 {
                    break;
                }
            }
        }
        assert!(saw_reconnecting);
        assert_eq!(live_count, 2);
        cancel.store(true, Ordering::Relaxed);
        assert!(matches!(
            source_task.await.expect("join"),
            Err(SourceError::Cancelled)
        ));
        task.abort();
    }

    #[tokio::test]
    async fn poll_sends_the_complete_innertube_context() {
        let page = include_str!("../../../testdata/watch_basic.html").to_owned();
        let body = include_str!("../../../testdata/live_chat_basic.json").to_owned();
        let (base, task, requests) = fake_youtube(page, body, false).await;
        let mut source = Innertube::new_with_base("dQw4w9WgXcQ".into(), "ja".into(), &base);

        source.resolve().await.expect("resolve");
        source.poll_once().await.expect("poll");

        let requests = requests.lock().await;
        let request = requests.first().expect("poll request");
        assert_eq!(request["context"]["client"]["visitorData"], "test-visitor");
        assert_eq!(request["context"]["client"]["clientName"], "WEB");
        assert_eq!(request["context"]["client"]["hl"], "ja");
        assert_eq!(request["context"]["client"]["gl"], "JP");
        task.abort();
    }

    #[tokio::test]
    async fn optional_live_one_poll_smoke() {
        let Ok(url) = std::env::var("NICOFLOW_TEST_LIVE_URL") else {
            return;
        };
        let video_id = extract_video_id(&url).expect("test URL");
        let mut source = Innertube::new(video_id, "ja".into());
        source.resolve().await.expect("resolve");
        source.poll_once().await.expect("one poll");
    }

    async fn fake_youtube(
        page_html: String,
        poll_body: String,
        fail_once: bool,
    ) -> (
        String,
        tokio::task::JoinHandle<()>,
        Arc<tokio::sync::Mutex<Vec<Value>>>,
    ) {
        #[derive(Clone)]
        struct Probe {
            page: String,
            body: String,
            fail_once: bool,
            polls: Arc<AtomicUsize>,
            requests: Arc<tokio::sync::Mutex<Vec<Value>>>,
        }

        async fn page_handler(State(state): State<Probe>) -> String {
            state.page
        }

        async fn poll_handler(State(state): State<Probe>, Json(body): Json<Value>) -> Response {
            state.requests.lock().await.push(body);
            let count = state.polls.fetch_add(1, Ordering::Relaxed) + 1;
            if state.fail_once && count == 2 {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            let value = serde_json::from_str::<Value>(&state.body).expect("fixture JSON");
            Json(value).into_response()
        }

        let requests = Arc::new(tokio::sync::Mutex::new(Vec::new()));
        let probe = Probe {
            page: page_html,
            body: poll_body,
            fail_once,
            polls: Arc::new(AtomicUsize::new(0)),
            requests: requests.clone(),
        };
        let app = Router::new()
            .route("/live_chat", get(page_handler))
            .route("/youtubei/v1/live_chat/get_live_chat", post(poll_handler))
            .with_state(probe);
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("listen");
        let port = listener.local_addr().expect("addr").port();
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.expect("server");
        });
        (format!("http://127.0.0.1:{port}"), task, requests)
    }
}
