//! Worker threads, each owning a `Library`, so use cases run off the UI
//! thread. Fast queries, long jobs and model updates run on separate workers
//! so a job never delays browsing or learning; all report back on one [`Event`] channel.

mod channel_progress;
mod events;
mod genre_write_worker;
mod job_worker;
mod keep_awake;
mod model_download_worker;
mod playback_worker;
mod query_worker;
mod update_schedule;
mod update_worker;

pub use channel_progress::{CancelFlag, ChannelProgress};
pub use events::{ClosestSongs, Event, JobId, JobReport, JobUpdate, RequestId};
pub use genre_write_worker::GenreWriteWorker;
pub use job_worker::{JobCommand, JobKind, JobWorker};
pub use model_download_worker::ModelDownloadWorker;
pub use playback_worker::{PlaybackCommand, PlaybackWorker};
pub use query_worker::{
    ChosenHome, EncodeText, FolderChange, QueryCommand, QueryWorker, SearchReach, SoundChange,
};
pub use update_schedule::{UpdateSignal, UpdateTiming};
pub use update_worker::UpdateWorker;
