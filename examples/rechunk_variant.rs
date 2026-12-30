//! Re-chunk a library under an alternative sampling placement.
//!
//! `pooling_strategies` can only ever *subset* the chunks already stored: it
//! answers "which of the audio we heard carries the label", never "would
//! different audio have been better". Placement questions need
//! listening again, which is what this does.
//!
//! It rewrites the `embeddings` rows of the database it is pointed at, so it
//! must be pointed at a **copy**. The variant is then measured by running
//! `pooling_strategies` against that copy and reading its `all` row.
//!
//! Splits stay paired across variants: `deterministic_split` partitions by
//! song, and every variant holds the same track set — so a given seed selects the same held-out tracks in every
//! variant, and differences are attributable to placement alone.
//!
//! # Variants
//!
//! - `baseline` — reproduces production placement. A control: it should come
//!   back indistinguishable from the un-rechunked database, and if it does not,
//!   something in this harness is wrong.
//! - `dense` — twice the chunk budget (`clamp(floor(d/22.5), 8, 32)`) over the
//!   same 5%–95% span. Tests whether coverage is still the binding constraint,
//!   which the count ladder (`all` > `spread-8` > `spread-4`) hints at.
//! - `centre-dense` — production's chunk *count*, but packed into the middle
//!   45% of the track. This is the actual "classify by the middle" hypothesis:
//!   same compute, spent entirely where the signal is claimed to be. Pooling
//!   could not test it, because the extra middle chunks do not exist until
//!   they are encoded.
//!
//! # Usage
//!
//! ```text
//! cargo run --release --example rechunk_variant -- --db <copy.db> --variant dense
//! ```
//!
//! Re-runnable: tracks already stored at the variant's offsets are skipped.

use anyhow::{Context, Result, bail};
use std::path::Path;

use curria::Library;
use curria::catalog::TrackId;
use curria::embedding;
use curria::embedding::audio_encoder::{Accelerator, AudioEncoder};
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::lab::audio_model_dir;
use curria::signal::{
    CHUNK_DURATION_SECS, MAX_CHUNKS, MIN_CHUNKS, SPAN_END, SPAN_START, TARGET_SAMPLE_RATE,
    load_audio, resample,
};

/// A chunk placement rule: how many chunks, and over what fraction of the track.
struct Variant {
    name: &'static str,
    /// Seconds of audio per chunk, before clamping.
    seconds_per_chunk: f64,
    min_chunks: usize,
    max_chunks: usize,
    span_start: f64,
    span_end: f64,
}

fn variants() -> Vec<Variant> {
    vec![
        Variant {
            name: "baseline",
            seconds_per_chunk: 45.0,
            min_chunks: MIN_CHUNKS,
            max_chunks: MAX_CHUNKS,
            span_start: SPAN_START,
            span_end: SPAN_END,
        },
        Variant {
            name: "dense",
            seconds_per_chunk: 22.5,
            min_chunks: 8,
            max_chunks: 32,
            span_start: SPAN_START,
            span_end: SPAN_END,
        },
        Variant {
            name: "centre-dense",
            seconds_per_chunk: 45.0,
            min_chunks: MIN_CHUNKS,
            max_chunks: MAX_CHUNKS,
            span_start: 0.275,
            span_end: 0.725,
        },
    ]
}

impl Variant {
    fn chunk_count(&self, duration_secs: f64) -> usize {
        if !duration_secs.is_finite() || duration_secs <= 0.0 {
            return self.min_chunks;
        }
        ((duration_secs / self.seconds_per_chunk).floor() as i64)
            .clamp(self.min_chunks as i64, self.max_chunks as i64) as usize
    }

    /// Chunk start offsets, evenly spaced across the variant's span.
    ///
    /// Mirrors `audio::chunk_offsets`, including its non-overlap rule: a
    /// narrow span silently taking fewer chunks is preferable to sampling the
    /// same audio twice, which would give a track's middle artificial weight.
    fn offsets(&self, duration_secs: f64) -> Vec<f64> {
        if !duration_secs.is_finite() || duration_secs <= 0.0 {
            return Vec::new();
        }
        let span_start = self.span_start * duration_secs;
        let span_end = (self.span_end * duration_secs).min(duration_secs);
        let span_len = span_end - span_start;

        if span_len < CHUNK_DURATION_SECS {
            return vec![span_start.max(0.0)];
        }
        let fits = (span_len / CHUNK_DURATION_SECS).floor() as usize;
        let count = self.chunk_count(duration_secs).min(fits).max(1);
        if count == 1 {
            return vec![span_start];
        }
        let last_start = span_end - CHUNK_DURATION_SECS;
        let step = (last_start - span_start) / (count - 1) as f64;
        (0..count).map(|i| span_start + step * i as f64).collect()
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    let db = flag("--db").context("usage: --db <copy.db> --variant <name>")?;
    let wanted = flag("--variant").context("usage: --db <copy.db> --variant <name>")?;
    let variant = variants()
        .into_iter()
        .find(|v| v.name == wanted)
        .with_context(|| {
            format!(
                "unknown variant {wanted:?}; known: {:?}",
                variants().iter().map(|v| v.name).collect::<Vec<_>>()
            )
        })?;

    // Guard against rewriting the real library by accident: this command is
    // destructive to `embeddings` and there is no undo short of re-ingesting.
    if !db.contains("variant") {
        bail!(
            "refusing to rewrite {db:?}: point this at a copy whose path contains \
             'variant', so a stray invocation cannot destroy a real library"
        );
    }

    let library = Library::open_with(Path::new(&db), Default::default())?;
    let mut encoder = AudioEncoder::load(&audio_model_dir()?, Accelerator::platform_default())?;

    let mut tracks: Vec<_> = library
        .labels()
        .training_set(None)?
        .into_iter()
        .filter(|(_, examples)| !examples.positives.is_empty())
        .map(|(record, _)| record)
        .collect();
    tracks.sort_by_key(|t| t.id);

    eprintln!(
        "Variant {:?}: {} labeled tracks, span {:.1}%-{:.1}%, one chunk per {:.1}s, clamp({}, {})",
        variant.name,
        tracks.len(),
        variant.span_start * 100.0,
        variant.span_end * 100.0,
        variant.seconds_per_chunk,
        variant.min_chunks,
        variant.max_chunks
    );

    let (mut done, mut skipped, mut failed, mut chunks_written) = (0usize, 0usize, 0usize, 0usize);
    for (i, track) in tracks.iter().enumerate() {
        if already_at_variant(&library, track.id, &variant, track.duration_secs)? {
            skipped += 1;
            continue;
        }
        match rechunk(
            &library,
            &mut encoder,
            track.id,
            Path::new(&track.path),
            &variant,
        ) {
            Ok(n) => {
                done += 1;
                chunks_written += n;
            }
            Err(e) => {
                failed += 1;
                eprintln!("  failed {}: {e}", track.path);
            }
        }
        if i % 25 == 0 {
            eprintln!(
                "  {}/{} ({} done, {} skipped, {} failed, {} chunks)",
                i + 1,
                tracks.len(),
                done,
                skipped,
                failed,
                chunks_written
            );
        }
    }

    eprintln!(
        "Variant {:?} complete: {done} rechunked, {skipped} already current, {failed} failed, \
         {chunks_written} chunk embeddings written",
        variant.name
    );
    Ok(())
}

/// True when the stored chunks already sit at this variant's offsets, so the
/// work can be skipped. Compared on offsets rather than count because two
/// variants can agree on count while sampling entirely different audio.
fn already_at_variant(
    library: &Library,
    track_id: TrackId,
    variant: &Variant,
    duration_secs: Option<f64>,
) -> Result<bool> {
    let Some(duration) = duration_secs else {
        return Ok(false);
    };
    let stored = library.embeddings().chunk_embeddings(track_id)?;
    let expected = variant.offsets(duration);
    if stored.len() != expected.len() || stored.is_empty() {
        return Ok(false);
    }
    Ok(stored
        .iter()
        .zip(expected.iter())
        .all(|(s, e)| (s.offset_secs - e).abs() < 0.5))
}

fn rechunk(
    library: &Library,
    encoder: &mut AudioEncoder,
    track_id: TrackId,
    path: &Path,
    variant: &Variant,
) -> Result<usize> {
    let (samples, sample_rate) = load_audio(path)?;
    let samples = if sample_rate != TARGET_SAMPLE_RATE {
        resample(&samples, sample_rate, TARGET_SAMPLE_RATE)?
    } else {
        samples
    };

    let duration_secs = samples.len() as f64 / TARGET_SAMPLE_RATE as f64;
    let chunk_samples = (CHUNK_DURATION_SECS * TARGET_SAMPLE_RATE as f64) as usize;

    let placed: Vec<(f64, Vec<f32>)> = variant
        .offsets(duration_secs)
        .into_iter()
        .filter_map(|offset| {
            let start = (offset * TARGET_SAMPLE_RATE as f64) as usize;
            if start >= samples.len() {
                return None;
            }
            let end = (start + chunk_samples).min(samples.len());
            let mut buf = samples[start..end].to_vec();
            buf.resize(chunk_samples, 0.0);
            Some((offset, buf))
        })
        .collect();

    if placed.is_empty() {
        bail!("no chunks could be placed");
    }

    let waveforms: Vec<Vec<f32>> = placed.iter().map(|(_, s)| s.clone()).collect();
    let embeddings = encoder.encode_windows(&waveforms)?;

    let rows: Vec<ChunkEmbedding> = placed
        .iter()
        .zip(embeddings)
        .enumerate()
        .map(|(index, ((offset, _), embedding))| ChunkEmbedding {
            chunk_index: index,
            offset_secs: *offset,
            embedding: embedding.matching,
            tagging: embedding.tagging,
        })
        .collect();
    let written = rows.len();

    let tx = library.db().transaction()?;
    curria::embedding::repository::EmbeddingRepository::new(&tx).write(
        track_id,
        &TrackEmbedding::from_chunks(rows),
        embedding::VERSION,
    )?;
    tx.commit()?;
    Ok(written)
}
