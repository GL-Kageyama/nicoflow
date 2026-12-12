mod adapter;
mod controller;
mod journal;
mod transport;

pub use adapter::{
    input_kind_for, purpose_supported_on, required_video_requests, source_kind_for_role,
    target_property_for, VIDEO_CONSENT_VERSION,
};
pub use controller::{
    CaptureTargetOption, PreviewFrame, SceneOption, VideoController, VideoPrepareResult,
};
pub use journal::{
    ImageSlotJournal, SceneItemJournal, StagedVideoInputJournal, VideoApplyJournal,
    VideoCompositionJournal, VideoJournalStore, VideoSelectionIntent,
};
pub use transport::{
    CaptureTargetItem, CreatedVideoInput, ObsVideoTransport, UnsupportedVideoTransport,
    VideoCapabilities, VideoInputInfo, VideoSceneInfo, VideoSceneItem,
};
