use async_trait::async_trait;
use serde::Serialize;
use thiserror::Error;

pub mod manual;
pub mod obs;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EnsureResult {
    pub state: String,
    pub source_name: String,
    pub scene: String,
    pub message: String,
}

#[derive(Debug, Error)]
pub enum OutputError {
    #[error("OBS の接続情報がありません: {0}")]
    Config(String),
    #[error("OBS に接続できません: {0}")]
    Connection(String),
    #[error("OBS の操作に失敗しました: {0}")]
    Protocol(String),
    #[error("OBS を自動設定できません: {0}")]
    Unavailable(String),
}

impl OutputError {
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Config(_) => "OBS の websocket 設定を確認してください。",
            Self::Connection(_) => "OBS を起動し、websocket を有効にしてください。",
            Self::Protocol(_) => "OBS のシーン設定を確認して再試行してください。",
            Self::Unavailable(_) => "手動設定用 URL を OBS のブラウザソースに貼ってください。",
        }
    }

    pub fn reason(&self) -> String {
        self.to_string()
    }
}

#[async_trait]
pub trait Output: Send + Sync {
    async fn ensure(&self) -> Result<EnsureResult, OutputError>;
    async fn set_visible(&self, on: bool) -> Result<(), OutputError>;
    async fn refresh(&self) -> Result<(), OutputError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_result_uses_camel_case_fields() {
        let result = EnsureResult {
            state: "ready".into(),
            source_name: "NicoFlow".into(),
            scene: "Main".into(),
            message: "追加しました".into(),
        };
        let value = serde_json::to_value(result).expect("serialize");
        assert_eq!(value["state"], "ready");
        assert_eq!(value["sourceName"], "NicoFlow");
    }
}
