//! How much of a track's energy is hits rather than sustained sound, frame by
//! frame and overall. Sustained sound holds steady along time in a band; a hit
//! spreads across bands in one frame. Median filters along each axis estimate
//! the two, and each band's energy is split by their soft mask.
//!
//! Articulation and intensity both read this split, so it is measured once.

use crate::features::frames::{FrameSeries, N_BANDS};
use crate::features::stats::for_each_sorted_window;

/// Frames either side a band's sustained level is the median over.
const SUSTAIN_FRAMES: usize = 8;

/// Bands either side a frame's hit level is the median over.
const HIT_BANDS: usize = 4;

pub(crate) struct HarmonicPercussive {
    /// Each frame's share of its energy that is hits, zero for a silent frame.
    pub percussive_shares: Vec<f64>,
    /// The whole track's share of energy that is sustained, zero for silence.
    pub harmonic_share: f32,
}

impl HarmonicPercussive {
    pub fn of(series: &FrameSeries) -> Self {
        let frames = series.frames;
        let sustained = sustained_levels(series);
        let mut hit_levels = vec![0.0f64; N_BANDS];
        let (mut track_hits, mut track_energy) = (0.0, 0.0);
        let percussive_shares = (0..frames)
            .map(|frame| {
                let bands = &series.bands[frame * N_BANDS..(frame + 1) * N_BANDS];
                for_each_sorted_window(bands, HIT_BANDS, |nth, window| {
                    hit_levels[nth] = upper_median(window);
                });
                let (mut hits, mut all) = (0.0, 0.0);
                for nth in 0..N_BANDS {
                    let hit = hit_levels[nth] * hit_levels[nth];
                    let held = sustained[nth * frames + frame].powi(2);
                    let energy = (bands[nth] as f64).powi(2);
                    if hit + held > 0.0 {
                        hits += energy * hit / (hit + held);
                    }
                    all += energy;
                }
                track_hits += hits;
                track_energy += all;
                if all > 0.0 { hits / all } else { 0.0 }
            })
            .collect();
        let harmonic_share = if track_energy > 0.0 {
            (1.0 - track_hits / track_energy) as f32
        } else {
            0.0
        };
        Self {
            percussive_shares,
            harmonic_share,
        }
    }
}

/// Each band's median level over the frames around each frame, band by band
/// so the window reads memory in order.
fn sustained_levels(series: &FrameSeries) -> Vec<f64> {
    let frames = series.frames;
    let mut column = vec![0.0f32; frames];
    let mut levels = Vec::with_capacity(frames * N_BANDS);
    for nth in 0..N_BANDS {
        for (frame, level) in column.iter_mut().enumerate() {
            *level = series.bands[frame * N_BANDS + nth];
        }
        for_each_sorted_window(&column, SUSTAIN_FRAMES, |_, window| {
            levels.push(upper_median(window));
        });
    }
    levels
}

/// The middle value, or the upper of the two middle ones.
fn upper_median(sorted: &[f32]) -> f64 {
    sorted[sorted.len() / 2] as f64
}
