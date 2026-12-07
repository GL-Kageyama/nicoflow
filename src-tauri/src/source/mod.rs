use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;
use tokio::sync::mpsc::Sender;

use crate::state::Event;

pub mod innertube;
pub mod parse;

#[async_trait]
pub trait Source: Send + 'static {
    async fn run(&mut self, tx: Sender<Event>, cancel: Arc<AtomicBool>) -> Result<(), SourceError>;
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

    #[test]
    fn errors_are_split_into_fatal_and_retryable() {
        assert!(SourceError::NotFound.is_fatal());
        assert!(!SourceError::Parse("bad".into()).is_fatal());
        assert!(!SourceError::Network("offline".into()).is_fatal());
        assert!(!SourceError::Http(503).is_fatal());
    }
}
