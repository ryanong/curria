//! What the next-song ranking knows about a song: how it sounds overall and
//! at its two ends, how intense it is, and its key and tempo.

use std::collections::HashMap;

use anyhow::Result;

use crate::catalog::TrackId;
use crate::embedding::repository::{EmbeddingRepository, TrackChunkEmbedding};
use crate::embedding::vectors::mean_embedding;
use crate::features::intensity::IntensityCurve;
use crate::features::intensity_repository::IntensityRepository;
use crate::features::repository::FeatureRepository;
use crate::infra::db::Db;
use crate::song_tempo::TempoRepository;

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
    /// Camelot code, such as "8A".
    pub key: Option<String>,
    /// The tempo the user set, or else the computed one.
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
            let song = traits.entry(id).or_default();
            song.key = features.camelot();
            song.bpm = features
                .has_pulse()
                .then(|| features.primary_tempo())
                .flatten();
        }
        let ids: Vec<TrackId> = traits.keys().copied().collect();
        let tempos = TempoRepository::new(conn).shown()?;
        for (&id, tempo) in tempos.iter().filter(|(_, tempo)| tempo.is_chosen) {
            traits.entry(id).or_default().bpm = Some(tempo.bpm as f32);
        }
        for (id, measured) in IntensityRepository::new(conn).for_tracks(&ids)? {
            let bpm = tempos.get(&id).map(|tempo| tempo.bpm);
            traits.entry(id).or_default().intensity = Some(measured.at_tempo(bpm));
        }
        let chunks = EmbeddingRepository::new(conn).all_chunk_embeddings()?;
        for (id, song_chunks) in by_track(chunks) {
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
