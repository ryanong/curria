//! Spike: what does it cost to decode only the windows we embed?
//!
//! Ingest currently decodes 100% of every file to embed ~21% of it. Replacing
//! that with seek-and-decode is only a win if the per-window overhead —
//! opening the file, probing the container, constructing a decoder, and
//! seeking — stays below the decoding it skips. On a 3-minute track that is
//! not obvious: 4 chunks × 10 s is 40 s of audio against a 180 s full decode,
//! so barely 4.5x of headroom for the overhead to eat.
//!
//! This answers design Open Question 1, and therefore whether windowed
//! decoding needs a short-track fallback threshold (task 5.6). It measures
//! three strategies against each other:
//!
//!   - `full`     — decode the entire file (what ingest does today)
//!   - `fresh`    — open + probe + decoder + seek, once per window
//!   - `shared`   — open + probe + decoder once, then seek per window
//!
//! `shared` is the interesting one: setup is per *file*, not per *window*, so
//! it should collapse the overhead the risk is about.
//!
//! Usage:
//!
//! ```text
//! cargo run --release --example spike_decode_cost -- <audio-file>...
//! ```
//!
//! Point it at synthetic files (see the change's tasks.md) rather than library
//! audio, so the numbers can be published.

use anyhow::{Context, Result, bail};
use std::path::Path;
use std::time::{Duration, Instant};

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;

use curria::signal::{CHUNK_DURATION_SECS, chunk_offsets};

/// Repetitions per measurement; the minimum is reported, since the thing being
/// measured is a cost floor and every source of noise only adds.
const REPS: usize = 3;

struct Opened {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    channels: usize,
    sample_rate: u32,
    /// Container-reported frame count, if it declares one.
    num_frames: Option<u64>,
}

fn open(path: &Path) -> Result<Opened> {
    let file = std::fs::File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let format = symphonia::default::get_probe().probe(
        &hint,
        mss,
        FormatOptions::default(),
        MetadataOptions::default(),
    )?;

    let track = format
        .default_track(TrackType::Audio)
        .context("no audio track")?;
    let track_id = track.id;
    let num_frames = track.num_frames;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|cp| cp.audio())
        .context("no audio codec parameters")?;
    let sample_rate = params.sample_rate.context("unknown sample rate")?;
    let channels = params.channels.as_ref().map(|c| c.count()).unwrap_or(1);
    let decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())?;

    Ok(Opened {
        format,
        decoder,
        track_id,
        channels,
        sample_rate,
        num_frames,
    })
}

/// Mono-mix a decoded buffer onto `out`.
fn push_mono(out: &mut Vec<f32>, decoded: GenericAudioBufferRef<'_>, channels: usize) {
    let mut interleaved: Vec<f32> = Vec::new();
    decoded.copy_to_vec_interleaved(&mut interleaved);
    if channels > 1 {
        out.extend(
            interleaved
                .chunks(channels)
                .map(|f| f.iter().sum::<f32>() / channels as f32),
        );
    } else {
        out.extend_from_slice(&interleaved);
    }
}

/// Decode everything from the current position to end of stream.
fn decode_all(o: &mut Opened) -> Result<usize> {
    let mut out: Vec<f32> = Vec::new();
    while let Some(packet) = o.format.next_packet()? {
        if packet.track_id != o.track_id {
            continue;
        }
        match o.decoder.decode(&packet) {
            Ok(buf) => push_mono(&mut out, buf, o.channels),
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(out.len())
}

/// Seek to `offset_secs` and decode `CHUNK_DURATION_SECS` of mono audio.
///
/// Deliberately approximate: this measures cost, not placement. Exactness is
/// section 5's job (seek early, then trim to the requested sample index).
fn decode_window(o: &mut Opened, offset_secs: f64) -> Result<usize> {
    let time = Time::try_new(offset_secs as i64, (offset_secs.fract() * 1e9) as u32)
        .context("bad seek time")?;
    o.format.seek(
        SeekMode::Coarse,
        SeekTo::Time {
            time,
            track_id: Some(o.track_id),
        },
    )?;
    o.decoder.reset();

    let wanted = (CHUNK_DURATION_SECS * o.sample_rate as f64) as usize;
    let mut out: Vec<f32> = Vec::with_capacity(wanted);
    while out.len() < wanted {
        let Some(packet) = o.format.next_packet()? else {
            break;
        };
        if packet.track_id != o.track_id {
            continue;
        }
        match o.decoder.decode(&packet) {
            Ok(buf) => push_mono(&mut out, buf, o.channels),
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(out.len())
}

/// Minimum wall time over [`REPS`] runs.
fn best<T>(mut f: impl FnMut() -> Result<T>) -> Result<Duration> {
    let mut best = Duration::MAX;
    for _ in 0..REPS {
        let t = Instant::now();
        f()?;
        best = best.min(t.elapsed());
    }
    Ok(best)
}

fn main() -> Result<()> {
    let files: Vec<String> = std::env::args().skip(1).collect();
    if files.is_empty() {
        bail!("usage: spike_decode_cost <audio-file>...");
    }

    println!(
        "{:<22} {:>7} {:>4} {:>9} {:>9} {:>9} {:>10} {:>10} {:>8}",
        "file", "dur(s)", "n", "setup", "full", "window", "fresh×n", "shared", "speedup"
    );
    println!("{:-<104}", "");

    for file in &files {
        let path = Path::new(file);
        let probe = open(path)?;
        let sample_rate = probe.sample_rate;
        let duration_secs = probe
            .num_frames
            .map(|n| n as f64 / sample_rate as f64)
            .context("container reports no frame count")?;
        drop(probe);

        let offsets = chunk_offsets(duration_secs);
        let n = offsets.len();

        // Setup only: open, probe, resolve track, construct decoder.
        let setup = best(|| open(path))?;

        // Whole-file decode, as ingest does today.
        let full = best(|| {
            let mut o = open(path)?;
            decode_all(&mut o)
        })?;

        // One window, from a decoder that is already open.
        let mut shared_open = open(path)?;
        let window = best(|| decode_window(&mut shared_open, offsets[n / 2]))?;

        // Strategy A: a fresh decoder per window.
        let fresh = best(|| {
            for &offset in &offsets {
                let mut o = open(path)?;
                decode_window(&mut o, offset)?;
            }
            Ok(())
        })?;

        // Strategy B: one decoder, seeked per window.
        let shared = best(|| {
            let mut o = open(path)?;
            for &offset in &offsets {
                decode_window(&mut o, offset)?;
            }
            Ok(())
        })?;

        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        println!(
            "{:<22} {:>7.0} {:>4} {:>8.1}ms {:>8.1}ms {:>8.1}ms {:>9.1}ms {:>9.1}ms {:>7.2}x",
            path.file_name().unwrap().to_string_lossy(),
            duration_secs,
            n,
            ms(setup),
            ms(full),
            ms(window),
            ms(fresh),
            ms(shared),
            full.as_secs_f64() / shared.as_secs_f64()
        );
    }

    println!(
        "\n`speedup` is full-decode wall time over the shared-reader windowed strategy.\n\
         Below 1.00x, windowed decoding costs more than it saves and a short-track\n\
         fallback would be needed."
    );
    Ok(())
}
