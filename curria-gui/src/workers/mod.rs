//! Worker threads, each owning a `Library`, so use cases run off the UI
//! thread. Fast queries and long jobs run on separate workers so a job never
//! delays browsing; both report back on one [`Event`] channel.

mod channel_progress;
mod events;
mod job_worker;
mod query_worker;

pub use channel_progress::{CancelFlag, ChannelProgress};
pub use events::{Event, JobId, JobReport, JobUpdate, RequestId};
pub use job_worker::{JobCommand, JobKind, JobWorker};
pub use query_worker::{QueryCommand, QueryWorker};
