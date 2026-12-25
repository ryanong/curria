//! Made-up audio for the analysis tests, at the analysis sample rate.

use std::f64::consts::PI;

use crate::features::frames::ANALYSIS_SAMPLE_RATE;

/// A sine at the given frequency and peak amplitude.
pub(crate) fn tone_at(hz: f64, amplitude: f64, secs: f64) -> Vec<f32> {
    let rate = ANALYSIS_SAMPLE_RATE as f64;
    (0..(secs * rate) as usize)
        .map(|i| (amplitude * (2.0 * PI * hz * i as f64 / rate).sin()) as f32)
        .collect()
}

/// A 440 Hz sine with the given peak amplitude.
pub(crate) fn tone(amplitude: f64, secs: f64) -> Vec<f32> {
    tone_at(440.0, amplitude, secs)
}

/// White noise from -0.5 to 0.5, the same every time.
pub(crate) fn noise(secs: f64) -> Vec<f32> {
    let mut state = 1u32;
    (0..(secs * ANALYSIS_SAMPLE_RATE as f64) as usize)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state as f64 / u32::MAX as f64 - 0.5) as f32
        })
        .collect()
}

/// Short noise bursts, eight per second.
pub(crate) fn drums(secs: f64) -> Vec<f32> {
    let gap = ANALYSIS_SAMPLE_RATE as usize / 8;
    noise(secs)
        .into_iter()
        .enumerate()
        .map(|(i, s)| if i % gap < gap / 4 { s } else { 0.0 })
        .collect()
}
