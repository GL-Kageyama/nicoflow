use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::{path::Path, path::PathBuf};

use async_trait::async_trait;
use thiserror::Error;
use tokio::sync::mpsc::{self, Sender};

use crate::config;
use crate::pipeline;
use crate::state::{AppState, ConnStatus, Event, Session};

pub mod innertube;
pub mod mock;
pub mod parse;
pub mod replay;

#[async_trait]
pub trait Source: Send + 'static {
    async fn run(&mut self, tx: Sender<Event>, cancel: Arc<AtomicBool>) -> Result<(), SourceError>;
}

pub fn spawn(state: &Arc<AppState>, source: Box<dyn Source>, video_id: String, url: String) {
    cancel_session(state);
    state.hub.send(Event::Clear).ok();

    let (tx, mut rx) = mpsc::channel(1024);
    let cancel = Arc::new(AtomicBool::new(false));
    let source_cancel = cancel.clone();
    let pipeline_state = state.clone();
    let final_state = state.clone();
    let final_cancel = cancel.clone();

    let join = tokio::spawn(async move {
        let source_future = async move {
            let mut source = source;
            source.run(tx, source_cancel).await
        };
        tokio::pin!(source_future);

        let result = loop {
            tokio::select! {
                result = &mut source_future => break result,
                event = rx.recv() => {
                    match event {
                        Some(event) => handle_event(event, &pipeline_state),
                        None => break source_future.await,
                    }
                }
            }
        };
        while let Ok(event) = rx.try_recv() {
            handle_event(event, &pipeline_state);
        }

        if final_cancel.load(Ordering::Relaxed) {
            return;
        }
        match result {
            Ok(()) => final_state.set_status(ConnStatus::Ended),
            Err(SourceError::Cancelled) => {}
            Err(SourceError::Ended) => final_state.set_status(ConnStatus::Ended),
            Err(error) => final_state.set_status(innertube::error_status(&error)),
        }

        let should_clear = final_state
            .session
            .lock()
            .as_ref()
            .map(|session| Arc::ptr_eq(&session.cancel, &final_cancel))
            .unwrap_or(false);
        if should_clear {
            final_state.session.lock().take();
        }
    });

    *state.session.lock() = Some(Session {
        cancel,
        join,
        video_id,
        url,
    });
}

fn handle_event(event: Event, state: &Arc<AppState>) {
    match event {
        Event::Status { state: status } => state.set_status(status),
        event => {
            if let Some(event) = pipeline::process(event, state) {
                state.counters.sent.fetch_add(1, Ordering::Relaxed);
                let _ = state.hub.send(event);
            }
        }
    }
}

fn cancel_session(state: &Arc<AppState>) {
    let previous = state.session.lock().take();
    if let Some(session) = previous {
        session.cancel.store(true, Ordering::Relaxed);
        session.join.abort();
    }
}

pub fn stop(state: &Arc<AppState>) {
    cancel_session(state);
    state.set_status(ConnStatus::Idle);
}

pub fn start_mock(state: &Arc<AppState>) {
    spawn(
        state,
        Box::new(mock::Mock::demo()),
        "mock:demo".into(),
        "mock://demo".into(),
    );
}

pub fn connect_url(state: &Arc<AppState>, url: &str) -> Result<(), SourceError> {
    let url = url.trim();
    if url.starts_with("replay://") {
        return connect_replay_url(state, url);
    }
    let video_id = match innertube::extract_video_id(url) {
        Ok(video_id) => video_id,
        Err(error) => {
            stop(state);
            state.set_status(innertube::error_status(&error));
            return Err(error);
        }
    };
    let _config_guard = state.config_write_lock.lock();
    let mut config = (*state.config()).clone();
    config.source.kind = config::SourceKind::Innertube;
    config.source.url = url.to_owned();
    config.source.replay_path = None;
    if let Err(error) = config::save_to(&state.config_path, &config) {
        tracing::warn!(%error, "connected source URL could not be persisted");
    }
    state.set_config(config.clone());
    *state.last_url.lock() = url.to_owned();
    state.set_status(ConnStatus::Resolving);
    let _ = state.hub.send(Event::Config { config });
    spawn(
        state,
        Box::new(innertube::Innertube::new(video_id.clone(), "ja".into())),
        video_id,
        url.to_owned(),
    );
    Ok(())
}

fn connect_replay_url(state: &Arc<AppState>, url: &str) -> Result<(), SourceError> {
    let path = url
        .strip_prefix("replay://")
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| SourceError::Replay("replay URL is missing a file path".into()))?;
    connect_replay(state, path)
}

pub fn connect_replay(state: &Arc<AppState>, path: PathBuf) -> Result<(), SourceError> {
    let path_text = path
        .to_str()
        .ok_or_else(|| SourceError::Replay("replay path is not valid UTF-8".into()))?
        .to_owned();
    let display_url = replay_url(Path::new(&path_text));
    let _config_guard = state.config_write_lock.lock();
    let mut config = (*state.config()).clone();
    config.source.kind = config::SourceKind::Replay;
    config.source.url = display_url.clone();
    config.source.replay_path = Some(path_text.clone());
    if let Err(error) = config::save_to(&state.config_path, &config) {
        tracing::warn!(%error, "replay source path could not be persisted");
    }
    state.set_config(config.clone());
    *state.last_url.lock() = display_url.clone();
    state.set_status(ConnStatus::Resolving);
    let _ = state.hub.send(Event::Config { config });
    spawn(
        state,
        Box::new(replay::Replay::new(path)),
        format!("replay:{path_text}"),
        display_url,
    );
    Ok(())
}

pub fn replay_url(path: &Path) -> String {
    format!("replay://{}", path.display())
}

pub fn extract_video_id_candidate(input: &str) -> Result<String, SourceError> {
    innertube::extract_video_id(input)
}

#[derive(Debug, Error)]
pub enum SourceError {
    #[error("invalid video id")]
    InvalidVideoId,
    #[error("not found")]
    NotFound,
    #[error("chat disabled")]
    ChatDisabled,
    #[error("login required")]
    LoginRequired,
    #[error("stream ended")]
    Ended,
    #[error("http {0}")]
    Http(u16),
    #[error("network: {0}")]
    Network(String),
    #[error("parse: {0}")]
    Parse(String),
    #[error("replay: {0}")]
    Replay(String),
    #[error("cancelled")]
    Cancelled,
}

impl SourceError {
    pub fn is_fatal(&self) -> bool {
        matches!(
            self,
            Self::InvalidVideoId
                | Self::NotFound
                | Self::ChatDisabled
                | Self::LoginRequired
                | Self::Ended
                | Self::Replay(_)
                | Self::Cancelled
        )
    }

    pub fn user_message(&self) -> &'static str {
        match self {
            Self::InvalidVideoId => "配信 URL を確認してください。",
            Self::NotFound => "配信が見つかりませんでした。",
            Self::ChatDisabled => "この配信ではチャットが無効です。",
            Self::LoginRequired => "この配信のチャットを読み取れません。",
            Self::Ended => "配信が終了しました。",
            Self::Http(_) | Self::Network(_) => "コメントを取得できませんでした。",
            Self::Parse(_) => "コメント取得の形式を解析できませんでした。",
            Self::Replay(_) => "リプレイファイルを読み込めませんでした。",
            Self::Cancelled => "コメント取得を停止しました。",
        }
    }

    pub fn hint(&self) -> Option<&'static str> {
        match self {
            Self::InvalidVideoId => Some("YouTube Live の URL を貼り直してください。"),
            Self::NotFound => Some("配信が公開中か確認してください。"),
            Self::ChatDisabled => Some("チャットが有効な配信で試してください。"),
            Self::LoginRequired => Some("公開配信の URL を使用してください。"),
            Self::Http(_) | Self::Network(_) => Some("接続を確認すると自動で再試行します。"),
            Self::Parse(_) => Some("診断を実行し、NicoFlow を更新してください。"),
            Self::Replay(_) => Some("JSONL のパスと形式を確認してください。"),
            Self::Ended | Self::Cancelled => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::AtomicU64;
    use std::time::Duration;

    use crate::config::Config;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    fn temp_config_path() -> PathBuf {
        let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "nicoflow-source-{}-{sequence}.json",
            std::process::id()
        ))
    }

    #[test]
    fn errors_are_split_into_fatal_and_retryable() {
        assert!(SourceError::NotFound.is_fatal());
        assert!(!SourceError::Parse("bad".into()).is_fatal());
        assert!(!SourceError::Network("offline".into()).is_fatal());
        assert!(!SourceError::Http(503).is_fatal());
        assert!(SourceError::Replay("bad".into()).is_fatal());
    }

    #[tokio::test]
    async fn mock_session_reaches_pipeline_and_hub() {
        let state = AppState::new(Config::default(), 8787);
        let mut events = state.hub.subscribe();
        start_mock(&state);

        let mut saw_chat = false;
        let mut saw_live = false;
        for _ in 0..8 {
            let event = tokio::time::timeout(Duration::from_millis(500), events.recv())
                .await
                .expect("event timeout")
                .expect("event");
            match event {
                Event::Chat(comment) => {
                    assert!(comment.id.starts_with("mock:"));
                    saw_chat = true;
                }
                Event::Status {
                    state: ConnStatus::Live { .. },
                } => saw_live = true,
                _ => {}
            }
            if saw_chat && saw_live {
                break;
            }
        }
        assert!(saw_live);
        assert!(saw_chat);
        assert!(state.counters.received.load(Ordering::Relaxed) >= 1);
        stop(&state);
        assert!(state.session.lock().is_none());
    }

    #[tokio::test]
    async fn completed_source_ends_and_clears_the_session() {
        let state = AppState::new(Config::default(), 8787);
        let mut events = state.hub.subscribe();
        spawn(
            &state,
            Box::new(mock::Mock::fixed(0, 1)),
            "mock:end".into(),
            "mock://end".into(),
        );

        let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
        let mut ended = false;
        while tokio::time::Instant::now() < deadline {
            let Ok(Ok(event)) =
                tokio::time::timeout(Duration::from_millis(250), events.recv()).await
            else {
                continue;
            };
            if matches!(
                event,
                Event::Status {
                    state: ConnStatus::Ended
                }
            ) {
                ended = true;
                break;
            }
        }
        assert!(ended);
        assert!(state.session.lock().is_none());
    }

    #[test]
    fn invalid_url_sets_the_error_status() {
        let state = AppState::new(Config::default(), 8787);
        assert!(connect_url(&state, "https://example.com/not-live").is_err());
        assert!(
            matches!(
                state.current_status(),
                ConnStatus::Error {
                    kind: crate::state::ErrorKind::InvalidUrl,
                    ..
                }
            ),
            "{:?}",
            state.current_status()
        );
    }

    #[tokio::test]
    async fn replay_url_uses_frozen_config_and_completes() {
        let config_path = temp_config_path();
        let state = AppState::with_config_path(Config::default(), 8787, config_path.clone());
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../testdata/replay_chat.jsonl")
            .canonicalize()
            .expect("fixture");
        let url = replay_url(&fixture);
        let mut events = state.hub.subscribe();

        connect_url(&state, &url).expect("connect replay");

        let config = state.config();
        assert_eq!(config.source.kind, config::SourceKind::Replay);
        assert_eq!(
            config.source.replay_path.as_deref(),
            Some(fixture.to_str().expect("fixture path"))
        );
        assert_eq!(config.source.url, url);
        assert_eq!(state.last_url.lock().as_str(), url);

        let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
        let mut ended = false;
        while tokio::time::Instant::now() < deadline {
            let Ok(Ok(event)) =
                tokio::time::timeout(Duration::from_millis(250), events.recv()).await
            else {
                continue;
            };
            if matches!(
                event,
                Event::Status {
                    state: ConnStatus::Ended
                }
            ) {
                ended = true;
                break;
            }
        }
        assert!(ended);
        assert!(state.session.lock().is_none());
        std::fs::remove_file(config_path).ok();
    }
}
