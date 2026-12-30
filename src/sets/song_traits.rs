//! What the next-song ranking knows about a song: how it sounds overall and
//! at its two ends, how intense it is, and its key and tempo.

use std::collections::HashMap;

use anyhow::Result;

use crate::catalog::TrackId;
use crate::embedding::repository::{EmbeddingRepository, TrackChunkEmbedding};
use crate::embedding::vectors::mean_embedding;
use crate::features::MusicalKey;
use crate::features::intensity::IntensityCurve;
use crate::features::intensity_repository::IntensityRepository;
use crate::features::repository::FeatureRepository;
use crate::infra::db::Db;
use crate::song_tempo::{ShownBpm, TempoRepository};

/// Seconds at each end of a song compared when two songs meet.
pub const END_WINDOW_SECS: f64 = 30.0;

/// Bars skipped at each end when the tempo is known: intros and outros are
/// where DJs mix, after the first and before the last 16 bars.
const BARS_SKIPPED: f64 = 16.0;

#[derive(Debug, Clone, Default)]
pub struct SongTraits {
    /// The mean of the song's sound, normalised.
    pub sound: Option<Vec<f32>>,
    /// How its opening sounds.
    pub opening: Option<Vec<f32>>,
    /// How its ending sounds.
    pub ending: Option<Vec<f32>>,
    pub intensity: Option<IntensityCurve>,
    pub key: Option<MusicalKey>,
    /// The BPM shown for it; `None` for an Ambient song, whose tempo is not
    /// slow but unknown.
    pub bpm: Option<f32>,
}

impl SongTraits {
    /// Overall intensity at the opening: the first part of the curve.
    pub fn opening_intensity(&self) -> Option<f32> {
        self.intensity.as_ref().map(|curve| curve.parts()[0])
    }

    /// Overall intensity at the ending: the last part of the curve.
    pub fn ending_intensity(&self) -> Option<f32> {
        self.intensity
            .as_ref()
            .and_then(|curve| curve.parts().last().copied())
    }
}

/// Reads every song's traits at once.
pub struct LoadSongTraits<'a> {
    db: &'a Db,
}

impl<'a> LoadSongTraits<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    pub fn run(&self) -> Result<HashMap<TrackId, SongTraits>> {
        let conn = self.db.conn();
        let mut traits: HashMap<TrackId, SongTraits> = HashMap::new();
        for (id, _, features) in FeatureRepository::new(conn).all()? {
            traits.entry(id).or_default().key = features.sure_key();
        }
        let chunks = by_track(EmbeddingRepository::new(conn).all_chunk_embeddings()?);
        for &id in chunks.keys() {
            traits.entry(id).or_default();
        }
        let tempos = TempoRepository::new(conn).shown()?;
        let shown_bpm = |id: &TrackId| tempos.get(id).copied().and_then(ShownBpm::bpm);
        for (id, song) in &mut traits {
            song.bpm = shown_bpm(id).map(|bpm| bpm as f32);
        }
        let ids: Vec<TrackId> = traits.keys().copied().collect();
        for (id, measured) in IntensityRepository::new(conn).for_tracks(&ids)? {
            traits.entry(id).or_default().intensity = Some(measured.at_tempo(shown_bpm(&id)));
        }
        for (id, song_chunks) in chunks {
            let song = traits.entry(id).or_default();
            song.sound = Some(mean_of(&song_chunks, |_| true));
            let skip = song.bpm.map_or(0.0, seconds_of_bars);
            let length = song_chunks.last().map_or(0.0, |chunk| chunk.0);
            song.opening = window(&song_chunks, skip, skip + END_WINDOW_SECS);
            song.ending = window(&song_chunks, length - skip - END_WINDOW_SECS, length - skip);
        }
        Ok(traits)
    }
}

fn seconds_of_bars(bpm: f32) -> f64 {
    BARS_SKIPPED * 4.0 * 60.0 / f64::from(bpm.max(1.0))
}

/// Each track's chunks as (offset, vector), in order.
fn by_track(chunks: Vec<TrackChunkEmbedding>) -> HashMap<TrackId, Vec<(f64, Vec<f32>)>> {
    let mut tracks: HashMap<TrackId, Vec<(f64, Vec<f32>)>> = HashMap::new();
    for chunk in chunks {
        tracks
            .entry(chunk.track_id)
            .or_default()
            .push((chunk.offset_secs, chunk.embedding));
    }
    for chunks in tracks.values_mut() {
        chunks.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    tracks
}

/// The sound of the chunks starting within `from..=to`, or of the chunk
/// nearest that window when none does, as with a short song.
fn window(chunks: &[(f64, Vec<f32>)], from: f64, to: f64) -> Option<Vec<f32>> {
    let (from, to) = (from.max(0.0), to.max(0.0));
    if chunks.iter().any(|chunk| (from..=to).contains(&chunk.0)) {
        return Some(mean_of(chunks, |offset| (from..=to).contains(&offset)));
    }
    let middle = (from + to) / 2.0;
    chunks
        .iter()
        .min_by(|a, b| (a.0 - middle).abs().total_cmp(&(b.0 - middle).abs()))
        .map(|chunk| chunk.1.clone())
}

fn mean_of(chunks: &[(f64, Vec<f32>)], keep: impl Fn(f64) -> bool) -> Vec<f32> {
    let vectors: Vec<Vec<f32>> = chunks
        .iter()
        .filter(|chunk| keep(chunk.0))
        .map(|chunk| chunk.1.clone())
        .collect();
    mean_embedding(&vectors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Library;
    use crate::catalog::TrackMetadata;
    use crate::features::{self, AudioFeatures, TempoCandidate};
    use crate::song_tempo::{Grade, MeasuredTempo, TEMPO_VERSION};

    const FEATURES: &str = include_str!("../../tests/fixtures/tone.mp3.features.json");

    /// The BPM the ranking gets for a song heard at 126 and measured as this.
    fn bpm_of_song_heard_at_126(measured: MeasuredTempo) -> Option<f32> {
        let library = Library::in_memory().unwrap();
        let metadata = TrackMetadata {
            path: "/music/song.mp3".into(),
            ..Default::default()
        };
        let song = library.catalog().upsert_track(&metadata).unwrap();
        let mut heard: AudioFeatures = serde_json::from_str(FEATURES).unwrap();
        heard.beat_confidence = 0.5;
        heard.tempo_candidates = vec![TempoCandidate {
            bpm: 126.0,
            strength: 1.0,
            octave_of_primary: None,
        }];
        library
            .features()
            .upsert(song, &heard, features::VERSION)
            .unwrap();
        library
            .tempos()
            .replace_all(&[(song, measured)], TEMPO_VERSION)
            .unwrap();

        LoadSongTraits::new(library.db()).run().unwrap()[&song].bpm
    }

    #[test]
    fn an_estimate_at_half_the_strongest_candidate_is_the_songs_tempo() {
        let estimate = MeasuredTempo {
            bpm: Some(63.0),
            grade: Grade::Estimate,
        };

        assert_eq!(bpm_of_song_heard_at_126(estimate), Some(63.0));
    }

    #[test]
    fn an_ambient_song_has_no_known_tempo() {
        let no_beat = MeasuredTempo {
            bpm: None,
            grade: Grade::None,
        };

        assert_eq!(bpm_of_song_heard_at_126(no_beat), None);
    }
}
