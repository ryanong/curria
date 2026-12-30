//! The tempo shown for a song: the one the user set, else its file's BPM,
//! else a tempo measured from its analysis, with half or double time chosen
//! from how it sounds and from the songs that sound most like it.
//!
//! Lives outside `features` because the neighbour vote reads the user's
//! tempos and file BPMs, which the feature, embedding and modeling code must
//! never receive.

mod bpms_to_offer;
pub mod choose_tempo;
pub mod grade;
mod intensity_tempo;
pub mod measure_tempo;
pub mod neighbour_vote;
pub mod octave;
pub mod queue_bpm_writes;
pub mod repository;
pub mod shown_tempo;

pub use choose_tempo::{CHOOSABLE_BPM, ChooseTempo};
pub use grade::{BeatMeasurements, Grade, MeasuredTempo, SuggestedTempos};
pub use measure_tempo::{MeasureTempo, TEMPO_VERSION};
pub use queue_bpm_writes::{BpmKind, BpmOffer, QueueBpmWrites};
pub use repository::{TempoCheck, TempoRepository};
pub use shown_tempo::{ShownBpm, ShownTempo, TempoSources, WrittenBpm};
