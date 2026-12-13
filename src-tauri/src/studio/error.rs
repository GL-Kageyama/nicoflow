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
    #[error("video operation failed: {0}")]
    Video(&'static str),
    #[error("video protocol failed: {0}")]
    VideoProtocol(String),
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
            Self::Video(code) => code,
            Self::VideoProtocol(_) => "VIDEO_PROTOCOL_ERROR",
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
            Self::SourceKindMismatch(_) => video_safe_message("SOURCE_KIND_MISMATCH"),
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
            Self::Video(code) => video_safe_message(code),
            Self::VideoProtocol(_) => {
                "動画の状態を確認できません。OBS を表示して状態を確認してください。"
            }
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
                | Self::VideoProtocol(_)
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

fn video_safe_message(code: &str) -> &'static str {
    match code {
        "VIDEO_UNSUPPORTED" | "VIDEO_OBS_VERSION_UNSUPPORTED" | "VIDEO_REQUESTS_MISSING" => {
            "この OBS では動画配信を利用できません。OBS を更新して確認してください。"
        }
        "VIDEO_CONSENT_REQUIRED" => {
            "カメラ・画面・音声の取得条件へ同意してから動画機能を有効にしてください。"
        }
        "BASE_SCENE_REQUIRED" => "配信の土台にするシーンを選択してください。",
        "CAPTURE_TARGET_MISSING" | "SOURCE_MISSING" => {
            "選択した映像または音声が見つかりません。OBS を表示して確認してください。"
        }
        "SOURCE_KIND_MISMATCH" => {
            "選択した管理対象の種類が設定と一致しません。OBS を表示して確認してください。"
        }
        "CAPTURE_PERMISSION_REQUIRED" => {
            "映像または音声の取得権限が必要です。OBS を表示して権限を確認してください。"
        }
        "AMBIGUOUS_IMAGE_SOURCE" | "AMBIGUOUS_BASE_SCENE_ITEM" => {
            "管理対象を一意に特定できません。OBS を表示して構成を確認してください。"
        }
        "VIDEO_TARGET_UNCONFIRMED" => {
            "OBS で映像の対象を選択してから、もう一度確認してください。"
        }
        "VIDEO_TARGET_CATALOG_EXPIRED" => {
            "選択肢の有効時間が切れました。もう一度一覧を取得してください。"
        }
        "VIDEO_PREVIEW_FAILED" => {
            "プレビューを取得できませんでした。OBS を表示して状態を確認してください。"
        }
        "VIDEO_PREVIEW_BLACK" => {
            "映像プレビューが黒画面です。OBS を表示して対象映像と表示状態を確認してください。"
        }
        "GAME_CAPTURE_UNAVAILABLE" => {
            "ゲーム画面を取得できません。「ウィンドウ」または「画面」を選んでください。"
        }
        "PREVIEW_REQUIRED" | "VIDEO_NOT_PREPARED" => {
            "配信前に映像プレビューと準備を完了してください。"
        }
        "SCENE_MIGRATION_REQUIRED" => {
            "既存シーンのコメント・画像を専用シーンへ移す確認が必要です。"
        }
        "BASE_SCENE_CYCLE" | "BASE_SCENE_NESTED_CONFLICT" => {
            "選択したシーンの構成を安全に扱えません。OBS を表示して確認してください。"
        }
        "DUPLICATE_AUDIO_DEVICE" => {
            "同じマイクが重複して配信される可能性があります。OBS を表示してミュートを確認してください。"
        }
        "EMBEDDED_AUDIO_UNVERIFIED" => {
            "映像入力の音声を安全に無効化できません。OBS を表示して確認してください。"
        }
        "MICROPHONE_MUTE_UNVERIFIED" => {
            "マイクのミュート状態を確認できません。OBS を表示して確認してください。"
        }
        "IMAGE_COMPOSITION_LOCKED" => {
            "配信中のため映像構成を変更できません。配信停止後にもう一度操作してください。"
        }
        "VIDEO_PREPARE_ROLLBACK_FAILED" | "VIDEO_DISABLE_ROLLBACK_FAILED" => {
            "映像構成の復旧状態を確認できません。OBS を表示して確認してください。"
        }
        "SCENE_CHANGED_BY_USER" => {
            "OBS 側でシーンが変更されました。NicoFlow は自動で戻しません。"
        }
        "RESTORE_SCENE_FAILED" => {
            "配信は停止しましたが、元のシーンへ戻せませんでした。OBS を表示してください。"
        }
        "VIDEO_CAPABILITY_INCOMPLETE" => {
            "必要な映像機能を OBS で確認できません。OBS を表示して更新してください。"
        }
        _ => "動画の準備を完了できません。OBS を表示して状態を確認してください。",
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
        assert!(envelope.safe_message.contains("種類が設定と一致しません"));
    }
}
