//! Spike: which resampler profile, and what does the quality cost?
//!
//! Every song is resampled to the 24 kHz the listening model hears. Whatever a
//! profile lets fold back into the audible range is fed to the model, which
//! makes it a defect in every stored embedding rather than merely a performance
//! question.
//!
//! The profile is baked into `embedding::VERSION`, so it wants measuring on both
//! axes rather than picking by reputation.
//!
//! Three measurements per candidate:
//!
//! - **alias** — a full-scale 18 kHz tone at 48 kHz is entirely above the
//!   24 kHz output's Nyquist, so *everything* the output contains is error.
//!   Reported as the peak residual relative to a full-scale tone. Lower is
//!   better.
//! - **passband** — a 10 kHz tone at 44.1 kHz must survive the conversion.
//!   Reported relative to full scale; 0 dB is perfect, and a large negative
//!   number means the filter rolls off into content the model can hear.
//! - **cost** — wall time to convert one 10 s chunk, which is the unit ingest
//!   actually pays.
//!
//! Usage:
//!
//! ```text
//! cargo run --release --example spike_resampler_quality
//! ```

use anyhow::Result;
use rustfft::{FftPlanner, num_complex::Complex32};
use std::time::{Duration, Instant};

use audioadapter_buffers::direct::InterleavedSlice;
use rubato::{
    Async, Fft, FixedAsync, FixedSync, PolynomialDegree, Resampler, SincInterpolationParameters,
    SincInterpolationType, WindowFunction,
};

/// Analysis transform size. 65,536 bins over 24 kHz is 0.37 Hz per bin, far
/// finer than any feature being measured.
const FFT_LEN: usize = 65_536;

/// Chunk size handed to rubato. Only affects efficiency and internal delay,
/// not the passband, so it is not part of the profile being chosen.
const CHUNK: usize = 1024;

/// Builds a resampler for a given source rate.
type Build = fn(u32) -> Box<dyn Resampler<f32>>;

/// A resampler configuration under test.
struct Profile {
    name: &'static str,
    /// `None` marks the incumbent linear interpolation, which is not a rubato
    /// resampler at all.
    build: Option<Build>,
}

fn profiles() -> Vec<Profile> {
    fn sinc(len: usize, window: WindowFunction) -> impl Fn(u32) -> Box<dyn Resampler<f32>> {
        move |src: u32| {
            let params = SincInterpolationParameters::new(len, window)
                .interpolation(SincInterpolationType::Cubic)
                .oversampling_factor(256);
            Box::new(
                Async::<f32>::new_sinc(
                    24_000.0 / src as f64,
                    1.0,
                    &params,
                    CHUNK,
                    1,
                    FixedAsync::Input,
                )
                .unwrap(),
            )
        }
    }
    // `fn` pointers cannot capture, so each profile gets its own thunk.
    vec![
        Profile {
            name: "linear (current)",
            build: None,
        },
        Profile {
            name: "poly cubic",
            build: Some(|src| {
                Box::new(
                    Async::<f32>::new_poly(
                        24_000.0 / src as f64,
                        1.0,
                        PolynomialDegree::Cubic,
                        CHUNK,
                        1,
                        FixedAsync::Input,
                    )
                    .unwrap(),
                )
            }),
        },
        Profile {
            name: "fft default",
            build: Some(|src| {
                Box::new(Fft::<f32>::new(src as usize, 24_000, CHUNK, 1, FixedSync::Input).unwrap())
            }),
        },
        Profile {
            name: "fft 1 sub-chunk",
            build: Some(|src| {
                Box::new(
                    Fft::<f32>::new_custom(
                        src as usize,
                        24_000,
                        CHUNK,
                        1,
                        1,
                        WindowFunction::BlackmanHarris2,
                        FixedSync::Input,
                    )
                    .unwrap(),
                )
            }),
        },
        Profile {
            name: "sinc 64 bh2",
            build: Some(|src| sinc(64, WindowFunction::BlackmanHarris2)(src)),
        },
        Profile {
            name: "sinc 128 bh2",
            build: Some(|src| sinc(128, WindowFunction::BlackmanHarris2)(src)),
        },
        Profile {
            name: "sinc 256 bh2",
            build: Some(|src| sinc(256, WindowFunction::BlackmanHarris2)(src)),
        },
        Profile {
            name: "sinc 256 blackman2",
            build: Some(|src| sinc(256, WindowFunction::Blackman2)(src)),
        },
    ]
}

/// The incumbent: linear interpolation, copied from `src/audio.rs` so the
/// baseline measured here is the baseline that ships.
fn linear(samples: &[f32], src_rate: u32, target_rate: u32) -> Vec<f32> {
    if src_rate == target_rate {
        return samples.to_vec();
    }
    let ratio = target_rate as f64 / src_rate as f64;
    let output_len = (samples.len() as f64 * ratio) as usize;
    let mut output = Vec::with_capacity(output_len);
    for i in 0..output_len {
        let src_idx = i as f64 / ratio;
        let idx0 = src_idx.floor() as usize;
        let idx1 = (idx0 + 1).min(samples.len() - 1);
        let frac = (src_idx - idx0 as f64) as f32;
        output.push(samples[idx0] * (1.0 - frac) + samples[idx1] * frac);
    }
    output
}

fn run(profile: &Profile, samples: &[f32], src: u32) -> Vec<f32> {
    match profile.build {
        None => linear(samples, src, 24_000),
        Some(build) => {
            let mut resampler = build(src);
            let input = InterleavedSlice::new(samples, 1, samples.len()).unwrap();
            let out = resampler.process_all(&input, samples.len(), None).unwrap();
            out.take_data()
        }
    }
}

/// A full-scale sine.
fn tone(freq: f64, rate: u32, secs: f64) -> Vec<f32> {
    let n = (rate as f64 * secs) as usize;
    (0..n)
        .map(|i| (2.0 * std::f64::consts::PI * freq * i as f64 / rate as f64).sin() as f32)
        .collect()
}

/// Magnitude at a specific frequency, in dB relative to full scale.
fn db_at(samples: &[f32], rate: u32, freq: f64, skip: usize) -> f64 {
    let body: Vec<f32> = samples
        .iter()
        .skip(skip)
        .take(samples.len().saturating_sub(2 * skip))
        .copied()
        .collect();

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_LEN);
    let mut buffer = vec![Complex32::new(0.0, 0.0); FFT_LEN];
    let n = body.len().min(FFT_LEN);
    for i in 0..n {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos();
        buffer[i] = Complex32::new((body[i] as f64 * w) as f32, 0.0);
    }
    fft.process(&mut buffer);

    let reference = n as f64 / 4.0;
    // The tone rarely lands exactly on a bin, so take the local maximum.
    let centre = (freq / rate as f64 * FFT_LEN as f64).round() as usize;
    let lo = centre.saturating_sub(8);
    let hi = (centre + 8).min(FFT_LEN / 2);
    let peak = buffer[lo..hi]
        .iter()
        .map(|c| c.norm() as f64)
        .fold(0.0f64, f64::max);
    20.0 * (peak / reference).max(1e-12).log10()
}

fn main() -> Result<()> {
    // The probe that matters. The model hears up to 12 kHz, so
    // out-of-band content is only a problem when it folds *into* that range.
    // Downsampling 48 kHz to 24 kHz mirrors about 12 kHz: an 18 kHz tone lands
    // at 6 kHz, squarely inside what the encoder listens to.
    let fold_in_band = tone(18_000.0, 48_000, 2.0);
    // A second alias probe just above the output Nyquist, which discriminates
    // how steep the transition is. It folds to 11.5 kHz, where music has
    // little to say, so it is reported for completeness rather than as a
    // decision criterion.
    let fold_near_nyquist = tone(12_500.0, 48_000, 2.0);
    // Passband probe near the top of what the model hears, at the library's
    // dominant rate: the filter must not eat content the encoder does use.
    let pass_in = tone(10_000.0, 44_100, 2.0);
    // Cost probe: one 10 s chunk, at both rates the library actually contains.
    let cost_96 = tone(997.0, 96_000, 10.0);
    let cost_44 = tone(997.0, 44_100, 10.0);

    println!(
        "{:<20} {:>11} {:>11} {:>11} {:>13} {:>13}",
        "profile", "6kHz fold", "11.5k fold", "10kHz dB", "10s @96k", "10s @44.1k"
    );
    println!("{:-<86}", "");

    for profile in profiles() {
        let in_band = db_at(
            &run(&profile, &fold_in_band, 48_000),
            24_000,
            6_000.0,
            2_000,
        );
        let near_nyq = db_at(
            &run(&profile, &fold_near_nyquist, 48_000),
            24_000,
            11_500.0,
            2_000,
        );
        let passband = db_at(&run(&profile, &pass_in, 44_100), 24_000, 10_000.0, 2_000);

        let time = |samples: &[f32], src: u32| -> Duration {
            let mut best = Duration::MAX;
            for _ in 0..5 {
                let t = Instant::now();
                let out = run(&profile, samples, src);
                best = best.min(t.elapsed());
                std::hint::black_box(out);
            }
            best
        };
        let t96 = time(&cost_96, 96_000);
        let t44 = time(&cost_44, 44_100);

        println!(
            "{:<20} {:>10.1}  {:>10.1}  {:>10.2}  {:>11.2}ms {:>11.2}ms",
            profile.name,
            in_band,
            near_nyq,
            passband,
            t96.as_secs_f64() * 1000.0,
            t44.as_secs_f64() * 1000.0
        );
    }

    println!(
        "\n6kHz fold: an 18 kHz tone at 48 kHz mirrored into what the model hears; a\n\
         large negative number is good. 11.5k fold: the same test just above Nyquist,\n\
         informational only. 10kHz dB: passband preservation, where 0.00 is perfect.\n\
         Cost is per 10 s chunk."
    );
    Ok(())
}
