use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;
use tokio::sync::mpsc::{self, Sender};

use crate::pipeline;
use crate::state::{AppState, ConnStatus, ErrorKind, Event, Session};

pub mod innertube;
pub mod mock;
pub mod parse;

#[async_trait]
pub trait Source: Send + 'static {
    async fn run(&mut self, tx: Sender<Event>, cancel: Arc<AtomicBool>) -> Result<(), SourceError>;
}

pub fn spawn(state: &Arc<AppState>, source: Box<dyn Source>, video_id: String, url: String) {
    stop(state);
    state.hub.send(Event::Clear).ok();

    let (tx, mut rx) = mpsc::channel(1024);
    let cancel = Arc::new(AtomicBool::new(false));
    let source_cancel = cancel.clone();
    let pipeline_state = state.clone();
    let final_state = state.clone();
    let final_cancel = cancel.clone();

    let join = tokio::spawn(async move {
        let source_task = tokio::spawn(async move {
            let mut source = source;
            source.run(tx, source_cancel).await
        });

        while let Some(event) = rx.recv().await {
            if matches!(event, Event::Status { .. }) {
                if let Event::Status { state } = event {
                    pipeline_state.set_status(state);
                }
                continue;
            }
            if let Some(event) = pipeline::process(event, &pipeline_state) {
                pipeline_state.counters.sent.fetch_add(1, Ordering::Relaxed);
                let _ = pipeline_state.hub.send(event);
            }
        }

        if final_cancel.load(Ordering::Relaxed) {
            return;
        }
        match source_task.await {
            Ok(Ok(())) => final_state.set_status(ConnStatus::Ended),
            Ok(Err(SourceError::Cancelled)) => {}
            Ok(Err(SourceError::Ended)) => final_state.set_status(ConnStatus::Ended),
            Ok(Err(error)) => final_state.set_status(innertube::error_status(&error)),
            Err(error) => final_state.set_status(ConnStatus::Error {
                kind: ErrorKind::Internal,
                message: "コメント取得タスクが停止しました。".into(),
                hint: Some(format!("NicoFlow を再起動してください: {error}")),
            }),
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

pub fn stop(state: &Arc<AppState>) {
    let previous = state.session.lock().take();
    if let Some(session) = previous {
        session.cancel.store(true, Ordering::Relaxed);
        session.join.abort();
    }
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
            Self::Ended | Self::Cancelled => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    use crate::config::Config;

    #[test]
    fn errors_are_split_into_fatal_and_retryable() {
        assert!(SourceError::NotFound.is_fatal());
        assert!(!SourceError::Parse("bad".into()).is_fatal());
        assert!(!SourceError::Network("offline".into()).is_fatal());
        assert!(!SourceError::Http(503).is_fatal());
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
}
