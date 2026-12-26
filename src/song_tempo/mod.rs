//! The tempo shown for a song: its file's BPM where it has one, otherwise a
//! tempo measured from its analysis, with half or double time chosen from how
//! it sounds and from the songs that sound most like it.
//!
//! Lives outside `features` because the neighbour vote reads file BPMs, which
//! the feature, embedding and modeling code must never receive.

pub mod grade;
pub mod measure_tempo;
pub mod neighbour_vote;
pub mod octave;
pub mod queue_bpm_writes;
pub mod repository;
pub mod shown_tempo;

pub use grade::{BeatMeasurements, Grade, MeasuredTempo};
pub use measure_tempo::{MeasureTempo, TEMPO_VERSION};
pub use repository::{TempoCheck, TempoRepository};
pub use shown_tempo::ShownTempo;
pub use queue_bpm_writes::{BpmOffer, QueueBpmWrites};
