use thiserror::Error;

use super::types::EngineError;

#[derive(Debug, Error)]
pub enum StudioError {
    #[error("Studio is disabled")]
    Disabled,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("OBS was not found")]
    ObsNotFound,
    #[error("OBS is not running")]
    ObsNotRunning,
    #[error("OBS authentication failed")]
    ObsAuthFailed,
    #[error("OBS version is unsupported")]
    ObsVersionUnsupported,
    #[error("OBS disconnected")]
    ObsDisconnected,
    #[error("source not found: {0}")]
    SourceNotFound(String),
    #[error("source kind mismatch: {0}")]
    SourceKindMismatch(String),
    #[error("image format is unsupported")]
    ImageFormatUnsupported,
    #[error("image is too large")]
    ImageTooLarge,
    #[error("image is corrupt")]
    ImageCorrupt,
    #[error("image store write failed")]
    ImageStoreWriteFailed,
    #[error("image apply failed: {0}")]
    ImageApplyFailed(String),
    #[error("image apply result is uncertain")]
    ImageApplyUncertain,
    #[error("configuration write failed: {0}")]
    ConfigWriteFailed(String),
    #[error("operation is already running")]
    Busy,
    #[error("stream start failed: {0}")]
    StreamStartFailed(String),
    #[error("stream stop failed: {0}")]
    StreamStopFailed(String),
    #[error("unsupported window operation")]
    WindowUnsupported,
    #[error("I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("OBS protocol failed: {0}")]
    Protocol(String),
}

impl StudioError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Disabled => "STUDIO_DISABLED",
            Self::InvalidInput(_) => "INVALID_INPUT",
            Self::ObsNotFound => "OBS_NOT_FOUND",
            Self::ObsNotRunning => "OBS_NOT_RUNNING",
            Self::ObsAuthFailed => "OBS_AUTH_FAILED",
            Self::ObsVersionUnsupported => "OBS_VERSION_UNSUPPORTED",
            Self::ObsDisconnected => "OBS_DISCONNECTED",
            Self::SourceNotFound(_) => "SOURCE_NOT_FOUND",
            Self::SourceKindMismatch(_) => "SOURCE_KIND_MISMATCH",
            Self::ImageFormatUnsupported => "IMAGE_FORMAT_UNSUPPORTED",
            Self::ImageTooLarge => "IMAGE_TOO_LARGE",
            Self::ImageCorrupt => "IMAGE_CORRUPT",
            Self::ImageStoreWriteFailed => "IMAGE_STORE_WRITE_FAILED",
            Self::ImageApplyFailed(_) => "IMAGE_APPLY_FAILED",
            Self::ImageApplyUncertain => "IMAGE_APPLY_UNCERTAIN",
            Self::ConfigWriteFailed(_) => "CONFIG_WRITE_FAILED",
            Self::Busy => "BUSY",
            Self::StreamStartFailed(_) => "STREAM_START_FAILED",
            Self::StreamStopFailed(_) => "STREAM_STOP_FAILED",
            Self::WindowUnsupported => "WINDOW_UNSUPPORTED",
            Self::Io(_) => "IO_FAILED",
            Self::Protocol(_) => "OBS_PROTOCOL_ERROR",
        }
    }

    pub fn safe_message(&self) -> &'static str {
        match self {
            Self::Disabled => "OBS Hidden Studio は無効です。",
            Self::InvalidInput(_) => "入力内容を確認してください。",
            Self::ObsNotFound => "OBS が見つかりません。インストール先を確認してください。",
            Self::ObsNotRunning => "OBS が起動していません。",
            Self::ObsAuthFailed => {
                "OBS に接続できません。OBS を表示して WebSocket 設定を確認してください。"
            }
            Self::ObsVersionUnsupported => "OBS 28 以降へ更新してください。",
            Self::ObsDisconnected => "OBS との接続が切れました。自動再接続します。",
            Self::SourceNotFound(_) => {
                "管理対象の画像ソースが見つかりません。OBS を表示して確認してください。"
            }
            Self::SourceKindMismatch(_) => "管理対象が画像ソースではありません。",
            Self::ImageFormatUnsupported => "PNG または JPEG を選択してください。",
            Self::ImageTooLarge => "画像の容量または寸法が上限を超えています。",
            Self::ImageCorrupt => "画像を読み込めません。別のファイルを選択してください。",
            Self::ImageStoreWriteFailed => "画像を保存できません。容量と権限を確認してください。",
            Self::ImageApplyFailed(_) => "画像を適用できませんでした。直前の画像を表示しています。",
            Self::ImageApplyUncertain => {
                "画像の反映状態を確認できません。OBS を表示して状態を確認してください。"
            }
            Self::ConfigWriteFailed(_) => "設定を保存できませんでした。",
            Self::Busy => "別の操作を処理中です。完了後に再試行してください。",
            Self::StreamStartFailed(_) => {
                "配信を開始できませんでした。OBS の配信設定を確認してください。"
            }
            Self::StreamStopFailed(_) => "配信を停止できませんでした。OBS を表示してください。",
            Self::WindowUnsupported => "この環境では OBS の表示操作を利用できません。",
            Self::Io(_) => "ファイル操作に失敗しました。",
            Self::Protocol(_) => "OBS の応答を確認できませんでした。",
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(
            self,
            Self::ObsDisconnected
                | Self::ImageStoreWriteFailed
                | Self::ImageApplyFailed(_)
                | Self::ImageApplyUncertain
                | Self::Busy
                | Self::StreamStartFailed(_)
                | Self::StreamStopFailed(_)
                | Self::Io(_)
                | Self::Protocol(_)
        )
    }

    pub fn envelope(&self) -> EngineError {
        EngineError {
            code: self.code().into(),
            message: self.safe_message().into(),
            safe_message: self.safe_message().into(),
            retryable: self.retryable(),
            slot_id: None,
            operation_id: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_envelope_uses_safe_messages_without_private_values() {
        let envelope = StudioError::ObsAuthFailed.envelope();
        assert_eq!(envelope.code, "OBS_AUTH_FAILED");
        assert!(!envelope.retryable);
        assert!(!envelope.message.contains("password"));
        assert!(!envelope.safe_message.contains("password"));

        let envelope = StudioError::SourceKindMismatch("private-source".into()).envelope();
        assert!(!envelope.message.contains("private-source"));
        assert!(!envelope.safe_message.contains("private-source"));
    }
}
