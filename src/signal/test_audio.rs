//! Audio the signal tests share.

use std::path::{Path, PathBuf};

/// A committed fixture: 6 s of synthetic stereo tones at 44.1 kHz,
/// transcoded to each container. No library audio is involved.
pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/audio")
        .join(name)
}

/// Every container the fixture set covers. The `_noxing` MP3 has no Xing
/// header, so it has neither a seek index nor an accurate duration — the
/// case where a seek is least likely to land where it was asked to.
pub const FIXTURES: [&str; 5] = [
    "tone.mp3",
    "tone_noxing.mp3",
    "tone.m4a",
    "tone_nopns.m4a",
    "tone.flac",
];

/// A deterministic test signal: a tone plus a higher partial, so a
/// resampler's passband and its phase behaviour both show up.
pub fn test_signal(rate: u32, secs: f64, phase: f64) -> Vec<f32> {
    let n = (rate as f64 * secs) as usize;
    (0..n)
        .map(|i| {
            let t = (i as f64 + phase) / rate as f64;
            let a = (2.0 * std::f64::consts::PI * 440.0 * t).sin();
            let b = (2.0 * std::f64::consts::PI * 3_150.0 * t).sin();
            (0.6 * a + 0.3 * b) as f32
        })
        .collect()
}
