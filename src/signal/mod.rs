use anyhow::{Context, Result, bail, ensure};
use audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler, WindowFunction};
use std::path::{Path, PathBuf};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{TimeBase, Timestamp};

/// Duration of each chunk in seconds.
pub const CHUNK_DURATION_SECS: f64 = 10.0;

/// Fraction of the track where the sampling span begins. Starting at 5%
/// rather than 0% skips leading silence, which the mel front-end would
/// otherwise encode as near-silent frames.
pub const SPAN_START: f64 = 0.05;

/// Fraction of the track where the sampling span ends (avoids fade-outs).
pub const SPAN_END: f64 = 0.95;

/// One chunk per this many seconds of audio, before clamping.
const SECONDS_PER_CHUNK: f64 = 45.0;

/// Minimum number of chunks per track.
pub const MIN_CHUNKS: usize = 4;

/// Maximum number of chunks per track. The cap under-samples tracks longer
/// than ~13 minutes; that is an accepted trade-off.
pub const MAX_CHUNKS: usize = 16;

/// Target sample rate for CLAP model input.
pub const TARGET_SAMPLE_RATE: u32 = 48_000;

/// Samples in one chunk at the target rate.
pub const CHUNK_SAMPLES: usize = (CHUNK_DURATION_SECS * TARGET_SAMPLE_RATE as f64) as usize;

/// Frames handed to the resampler per internal step.
///
/// The next three constants are the resampler's quality profile. They are part
/// of what `embedding::VERSION` covers: they determine the audio the encoder
/// sees, so they are written out explicitly rather than inherited from
/// `Fft::new`'s defaults, which a future rubato release could change without
/// the version noticing.
///
/// Chosen by measurement — see task 1.5 in the change's `tasks.md`. Against
/// the linear interpolation this replaces, a 40 kHz tone downsampled from
/// 96 kHz folds into CLAP's mel range at −159.7 dB rather than −0.6 dB, the
/// 14 kHz passband is flat to −0.63 dB rather than −3.61 dB, and it costs
/// ~3 ms per 10 s chunk.
const RESAMPLER_CHUNK_FRAMES: usize = 1024;

/// FFT sub-chunks per chunk. 1024 / 4 = 256-frame sub-chunks, which is the
/// profile that measured best in 1.5.
const RESAMPLER_SUB_CHUNKS: usize = 4;

/// Anti-aliasing window.
const RESAMPLER_WINDOW: WindowFunction = WindowFunction::BlackmanHarris2;

/// Audio decoded on each side of a window and discarded after resampling.
///
/// A band-limited resampler has filter state, so the first output samples of
/// an isolated window are computed against silence rather than against the
/// audio that really precedes them. Decoding this much context on each side
/// and dropping it afterwards makes a chunk depend only on the track's audio
/// and the requested offset, not on where the decode happened to begin. It is
/// part of the analyzer version for the same reason the profile above is.
const RESAMPLE_MARGIN_SECS: f64 = 0.1;

/// A single extracted audio chunk and where it came from in the track.
#[derive(Debug, Clone)]
pub struct AudioChunk {
    /// Position of the chunk's start within the track, in seconds.
    pub offset_secs: f64,
    /// Exactly `CHUNK_DURATION_SECS` worth of 48 kHz mono samples.
    pub samples: Vec<f32>,
}

/// Number of chunks to extract for a track of the given duration:
/// `clamp(floor(duration_secs / 45), 4, 16)`.
///
/// Pure in `duration_secs`, so chunk placement is fully deterministic and
/// reproducible across runs.
pub fn chunk_count_for_duration(duration_secs: f64) -> usize {
    if !duration_secs.is_finite() || duration_secs <= 0.0 {
        return MIN_CHUNKS;
    }
    ((duration_secs / SECONDS_PER_CHUNK).floor() as i64).clamp(MIN_CHUNKS as i64, MAX_CHUNKS as i64)
        as usize
}

/// Chunk start offsets in seconds, evenly spaced across the 5%–95% span.
///
/// Chunks never overlap. If the span cannot hold
/// [`chunk_count_for_duration`] non-overlapping chunks, as many as fit are
/// returned instead (the caller is expected to warn and proceed).
pub fn chunk_offsets(duration_secs: f64) -> Vec<f64> {
    if !duration_secs.is_finite() || duration_secs <= 0.0 {
        return Vec::new();
    }

    let span_start = SPAN_START * duration_secs;
    let span_end = (SPAN_END * duration_secs).min(duration_secs);
    let span_len = span_end - span_start;

    if span_len < CHUNK_DURATION_SECS {
        // Not even one full chunk fits inside the span; take one from the start
        // of the track and let the extractor zero-pad it.
        return vec![0.0];
    }

    // Largest chunk count the span can hold without overlap.
    let fits = (span_len / CHUNK_DURATION_SECS).floor() as usize;
    let count = chunk_count_for_duration(duration_secs).min(fits).max(1);

    if count == 1 {
        return vec![span_start];
    }

    let last_start = span_end - CHUNK_DURATION_SECS;
    let step = (last_start - span_start) / (count - 1) as f64;

    (0..count).map(|i| span_start + step * i as f64).collect()
}

/// Stream properties read from the container without decoding any audio.
#[derive(Debug, Clone, Copy)]
pub struct TrackInfo {
    /// Sample rate of the encoded stream, in Hz.
    pub sample_rate: u32,
    /// Channel count of the encoded stream.
    pub channels: usize,
    /// Playable frame count as reported by the container, if it reports one.
    pub num_frames: Option<u64>,
}

impl TrackInfo {
    /// Track duration derived from the container's frame count.
    ///
    /// `None` when the container reports no frame count; the caller must then
    /// fall back to decoding the file in full to learn its duration.
    pub fn duration_secs(&self) -> Option<f64> {
        let frames = self.num_frames?;
        if frames == 0 || self.sample_rate == 0 {
            return None;
        }
        Some(frames as f64 / self.sample_rate as f64)
    }
}

/// How far before a window's first sample to seek, in seconds.
///
/// Seeking lands at a packet boundary at or before the request, and a codec
/// carrying state across packets (MP3's bit reservoir, MDCT overlap) needs a
/// few frames to converge on the output a front-to-back decode would produce.
/// Decoding this much extra and discarding it removes that dependency. It is
/// pure overhead against a 10 s window, so it is kept small.
const SEEK_PREROLL_SECS: f64 = 0.5;

/// Decode forward rather than seek when the next window starts within this
/// many seconds of where the reader already is. Seeking is not free and a
/// short forward decode is cheaper; correctness does not depend on the choice.
const FORWARD_DECODE_SECS: f64 = 1.0;

/// A reader that decodes only the spans of a file that are asked for.
///
/// The position a window starts at is exact and does not depend on how the
/// decoder got there: seeking is treated purely as a way to skip work, and the
/// sample range that reaches the caller is selected from each packet's own
/// timestamp. A seek that lands early, or a container with no seek index at
/// all, costs extra decoding and changes nothing about the output.
pub struct WindowedDecoder {
    path: PathBuf,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    time_base: Option<TimeBase>,
    info: TrackInfo,
    /// Frame index the next packet will start at, when known. `None` after a
    /// seek whose landing point has not been observed yet.
    position: Option<u64>,
    /// Reused interleaved staging buffer, so a window does not allocate per
    /// packet.
    interleaved: Vec<f32>,
    /// Frame index of the first frame in `interleaved` after `next_block`.
    block_start: u64,
    /// Frames to decode and discard ahead of a window, so the codec's state
    /// has converged on what a front-to-back decode would produce.
    preroll_frames: u64,
    /// Packets that failed to decode and were skipped, for the caller to
    /// report.
    warnings: Vec<String>,
}

impl WindowedDecoder {
    /// Open `path` and read its stream properties, decoding nothing.
    pub fn open(path: &Path) -> Result<Self> {
        let (format, decoder, track_id, time_base, info) = open_stream(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            format,
            decoder,
            track_id,
            time_base,
            info,
            position: Some(0),
            interleaved: Vec::new(),
            block_start: 0,
            preroll_frames: (SEEK_PREROLL_SECS * info.sample_rate as f64) as u64,
            warnings: Vec::new(),
        })
    }

    /// Warnings collected since the last call: packets that failed to decode
    /// and were skipped.
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    /// Stream properties, as reported by the container.
    pub fn info(&self) -> TrackInfo {
        self.info
    }

    /// Decode `frames` frames of mono audio starting at frame `start_frame`,
    /// at the file's own sample rate.
    ///
    /// Returns fewer frames than asked for only when the stream ends first.
    pub fn read_window(&mut self, start_frame: u64, frames: usize) -> Result<Vec<f32>> {
        // `read_all` asks for everything; only reserve what the container says
        // it holds, so an open-ended request cannot ask for a huge allocation.
        let capacity = match self.info.num_frames {
            Some(n) => frames.min(n as usize),
            None => frames.min(self.info.sample_rate as usize * 60),
        };
        let mut out: Vec<f32> = Vec::with_capacity(capacity);
        if frames == 0 {
            return Ok(out);
        }
        let end_frame = start_frame.saturating_add(frames as u64);

        if !self.positioned_for(start_frame) {
            self.seek_before(start_frame.saturating_sub(self.preroll_frames))?;
        }

        let channels = self.info.channels.max(1);
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => break,
                Err(e) => return Err(e).context("Error reading audio packet"),
            };
            if packet.track_id != self.track_id {
                continue;
            }

            // The frame index of a packet's first *emitted* sample. Encoder
            // delay is carried as a negative timestamp plus a matching
            // `trim_start`, so adding the two lands on the playable timeline
            // that a full decode produces. Verified against MP3 (with and
            // without a Xing header), M4A and FLAC.
            let packet_start = (packet.pts.get() + packet.trim_start.get() as i64).max(0) as u64;

            let decoded = match self.decoder.decode(&packet) {
                Ok(buf) => buf,
                Err(symphonia::core::errors::Error::DecodeError(msg)) => {
                    self.warnings
                        .push(format!("decode error (skipping packet): {msg}"));
                    continue;
                }
                Err(e) => return Err(e).context("Fatal decode error"),
            };

            let decoded_frames = decoded.frames() as u64;
            self.position = Some(packet_start + decoded_frames);
            if decoded_frames == 0 || packet_start + decoded_frames <= start_frame {
                continue;
            }
            if packet_start >= end_frame {
                break;
            }

            decoded.copy_to_vec_interleaved(&mut self.interleaved);

            let from = start_frame.saturating_sub(packet_start) as usize;
            let to = (end_frame.min(packet_start + decoded_frames) - packet_start) as usize;
            for frame in self.interleaved[from * channels..to * channels].chunks_exact(channels) {
                out.push(frame.iter().sum::<f32>() / channels as f32);
            }

            if out.len() >= frames {
                break;
            }
        }

        Ok(out)
    }

    /// Decode the whole stream to mono, at the file's own sample rate.
    pub fn read_all(&mut self) -> Result<Vec<f32>> {
        self.read_window(0, usize::MAX)
    }

    /// Decode the next packet into the reader's staging buffer.
    ///
    /// Returns the number of frames decoded, or `None` once the stream ends.
    /// The samples themselves are read back through [`Self::block`], and stay
    /// valid until the next call.
    ///
    /// This is the streaming entry point the analysis pass uses. A feature
    /// estimator needs the *whole* track rather than the sampled chunks the
    /// encoder sees, and a 71-minute track decoded whole into memory is 750 MB
    /// at mono f32 — so it is consumed a packet at a time instead. Returning
    /// interleaved samples rather than a downmix is what lets `stereo_width`
    /// be measured at all; the caller downmixes.
    pub fn next_block(&mut self) -> Result<Option<usize>> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                Err(e) => return Err(e).context("Error reading audio packet"),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let packet_start = (packet.pts.get() + packet.trim_start.get() as i64).max(0) as u64;

            let decoded = match self.decoder.decode(&packet) {
                Ok(buf) => buf,
                Err(symphonia::core::errors::Error::DecodeError(msg)) => {
                    self.warnings
                        .push(format!("decode error (skipping packet): {msg}"));
                    continue;
                }
                Err(e) => return Err(e).context("Fatal decode error"),
            };

            let frames = decoded.frames();
            self.position = Some(packet_start + frames as u64);
            if frames == 0 {
                continue;
            }
            decoded.copy_to_vec_interleaved(&mut self.interleaved);
            self.block_start = packet_start;
            return Ok(Some(frames));
        }
    }

    /// The interleaved samples left by the most recent [`Self::next_block`].
    pub fn block(&self) -> &[f32] {
        &self.interleaved
    }

    /// The frame index the most recent block starts at.
    pub fn block_start(&self) -> u64 {
        self.block_start
    }

    /// Continue decoding from at or a little before `frame`, for playing a
    /// stream from the middle. The next block may start earlier than `frame`;
    /// [`Self::block_start`] says where.
    pub fn seek_to(&mut self, frame: u64) -> Result<()> {
        self.seek_before(frame.saturating_sub(self.preroll_frames))
    }

    /// Whether the reader can reach `start_frame` by decoding forward, without
    /// paying for a seek and its pre-roll.
    fn positioned_for(&self, start_frame: u64) -> bool {
        let forward = (FORWARD_DECODE_SECS * self.info.sample_rate as f64) as u64;
        matches!(self.position, Some(p) if p <= start_frame && start_frame - p <= forward)
    }

    /// Position the reader at or before frame `frame`.
    ///
    /// Rewinding to the very start reopens the file rather than seeking: a
    /// window at frame 0 has no room for pre-roll, so the decoder has to be
    /// genuinely fresh rather than reset. A container that cannot seek at all
    /// is handled the same way — slower, never wrong.
    fn seek_before(&mut self, frame: u64) -> Result<()> {
        if frame == 0 {
            return self.reopen();
        }

        let ts = self.frame_to_ts(frame);
        let seeked = self.format.seek(
            SeekMode::Accurate,
            SeekTo::Timestamp {
                ts: Timestamp::new(ts),
                track_id: self.track_id,
            },
        );

        match seeked {
            Ok(_) => {
                self.decoder.reset();
                self.position = None;
                Ok(())
            }
            Err(_) => self.reopen(),
        }
    }

    /// Reopen the file, returning the reader to the state it had at `open`.
    fn reopen(&mut self) -> Result<()> {
        let (format, decoder, track_id, time_base, info) = open_stream(&self.path)?;
        self.format = format;
        self.decoder = decoder;
        self.track_id = track_id;
        self.time_base = time_base;
        self.info = info;
        self.position = Some(0);
        Ok(())
    }

    /// Convert a frame index into the track's timestamp units.
    fn frame_to_ts(&self, frame: u64) -> i64 {
        let rate = self.info.sample_rate.max(1) as u128;
        let ts = match self.time_base {
            Some(tb) => frame as u128 * tb.denom.get() as u128 / (tb.numer.get() as u128 * rate),
            None => frame as u128,
        };
        ts.min(i64::MAX as u128) as i64
    }
}

type OpenStream = (
    Box<dyn FormatReader>,
    Box<dyn AudioDecoder>,
    u32,
    Option<TimeBase>,
    TrackInfo,
);

/// Probe `path`, select its default audio track and build a decoder for it,
/// without decoding any audio.
fn open_stream(path: &Path) -> Result<OpenStream> {
    let file = std::fs::File::open(path)
        .with_context(|| format!("Failed to open audio file: {}", path.display()))?;

    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .with_context(|| format!("Unsupported audio format: {}", path.display()))?;

    let track = format
        .default_track(TrackType::Audio)
        .context("No audio tracks found in file")?;
    let track_id = track.id;
    let time_base = track.time_base;
    let num_frames = track.num_frames;

    let audio_params = track
        .codec_params
        .as_ref()
        .and_then(|cp| cp.audio())
        .context("No audio codec parameters")?;

    let sample_rate = audio_params.sample_rate.context("Unknown sample rate")?;
    let channels = audio_params
        .channels
        .as_ref()
        .map(|c| c.count())
        .unwrap_or(1);

    let decoder = symphonia::default::get_codecs()
        .make_audio_decoder(audio_params, &AudioDecoderOptions::default())
        .context("Failed to create audio decoder")?;

    Ok((
        format,
        decoder,
        track_id,
        time_base,
        TrackInfo {
            sample_rate,
            channels,
            num_frames,
        },
    ))
}

#[cfg(any(test, feature = "lab"))]
/// Load an audio file and decode it to mono f32 PCM samples.
///
/// Returns the decoded samples and the original sample rate. This decodes the
/// whole file; it is the fallback for containers that report no duration, and
/// the reference the windowed path is tested against.
pub fn load_audio(path: &Path) -> Result<(Vec<f32>, u32)> {
    let mut reader = WindowedDecoder::open(path)?;
    let sample_rate = reader.info().sample_rate;
    let samples = reader.read_all()?;

    if samples.is_empty() {
        bail!("No audio samples decoded from {}", path.display());
    }

    Ok((samples, sample_rate))
}

/// Build the pinned band-limited resampler for one conversion.
///
/// The resampler carries filter state, so the chunk path builds one per window
/// rather than sharing it: a reused resampler would make a chunk depend on what
/// was resampled before it. The streaming path deliberately does the opposite
/// and keeps one alive for a whole track, which is why this is shared rather
/// than inlined — both paths must use the same profile.
fn build_resampler(src_rate: u32, target_rate: u32) -> Result<Fft<f32>> {
    Fft::<f32>::new_custom(
        src_rate as usize,
        target_rate as usize,
        RESAMPLER_CHUNK_FRAMES,
        RESAMPLER_SUB_CHUNKS,
        1,
        RESAMPLER_WINDOW,
        FixedSync::Input,
    )
    .with_context(|| format!("Cannot resample {src_rate} Hz to {target_rate} Hz"))
}

/// Resample mono audio from `src_rate` to `target_rate`, band-limited.
///
/// Content above the output's Nyquist frequency is attenuated rather than
/// mirrored back into the audible band, which bare interpolation cannot do.
///
/// This runs the whole clip through the same [`StreamResampler`] the analysis
/// pass uses, rather than rubato's own whole-clip `process_all`. That is not
/// just tidiness: `process_all` compacts away the filter delay by copying only
/// `output_delay` frames rather than the whole block it produced, which leaves
/// the frames between the delay and the end of the first chunk holding stale
/// audio. Driving the stream ourselves never takes that path, and gives the
/// two callers byte-identical output by construction.
pub fn resample(samples: &[f32], src_rate: u32, target_rate: u32) -> Result<Vec<f32>> {
    if src_rate == target_rate || samples.is_empty() {
        return Ok(samples.to_vec());
    }

    let mut resampler = StreamResampler::new(src_rate, target_rate)?;
    let mut out = Vec::with_capacity(
        (samples.len() as f64 * target_rate as f64 / src_rate as f64).ceil() as usize,
    );
    resampler.push(samples, &mut out)?;
    resampler.finish(&mut out)?;
    Ok(out)
}

/// A resampler that converts an arbitrarily long stream in bounded memory.
///
/// [`resample`] converts a whole clip at once, which the analysis pass cannot
/// use: a 71-minute track at its own rate is 750 MB of `f32` before conversion
/// even begins. This wrapper keeps one resampler alive across calls so the
/// stream can be fed a packet at a time, which is *not* the same as calling
/// [`resample`] per packet — a fresh resampler starts against silence, so
/// per-packet conversion would stamp a filter transient into the output at
/// every packet boundary, and the analysis would read those as onsets.
///
/// The conversion profile is the same pinned one [`resample`] uses, so the
/// analysis stream and the embedding stream are band-limited identically.
pub struct StreamResampler {
    resampler: Option<Fft<f32>>,
    /// Input frames not yet handed to the resampler.
    pending: Vec<f32>,
    /// Output frames still to be discarded, to compensate the filter's delay.
    ///
    /// The resampler's first output frames are computed against the silence it
    /// started from, and dropping exactly its reported delay keeps output
    /// frame `n` aligned with the input instant it came from. Feature
    /// timestamps — where a modulation happened, where an onset is — are read
    /// off that alignment.
    skip: usize,
}

impl StreamResampler {
    /// A resampler from `src_rate` to `target_rate`.
    ///
    /// Equal rates give a pass-through, which costs nothing and keeps the
    /// caller from having to special-case it.
    pub fn new(src_rate: u32, target_rate: u32) -> Result<Self> {
        if src_rate == target_rate {
            return Ok(Self {
                resampler: None,
                pending: Vec::new(),
                skip: 0,
            });
        }
        let resampler = build_resampler(src_rate, target_rate)?;
        let skip = resampler.output_delay();
        Ok(Self {
            resampler: Some(resampler),
            pending: Vec::with_capacity(RESAMPLER_CHUNK_FRAMES * 2),
            skip,
        })
    }

    /// Convert `samples`, appending whatever whole chunks they complete to `out`.
    pub fn push(&mut self, samples: &[f32], out: &mut Vec<f32>) -> Result<()> {
        let Some(resampler) = self.resampler.as_mut() else {
            out.extend_from_slice(samples);
            return Ok(());
        };
        self.pending.extend_from_slice(samples);

        let mut consumed = 0usize;
        loop {
            let need = resampler.input_frames_next();
            if self.pending.len() - consumed < need {
                break;
            }
            let input = InterleavedSlice::new(&self.pending[consumed..consumed + need], 1, need)
                .map_err(|e| anyhow::anyhow!("Cannot wrap samples for resampling: {e}"))?;
            let produced = resampler
                .process(&input, None)
                .map_err(|e| anyhow::anyhow!("Resampling failed: {e}"))?
                .take_data();
            append_after_skip(&produced, &mut self.skip, out);
            consumed += need;
        }
        self.pending.drain(..consumed);
        Ok(())
    }

    /// Flush the samples still held back, padding the last chunk with silence.
    ///
    /// The padding is the resampler's own convention for a short final chunk
    /// and affects only the tail of the last output chunk, which is the end of
    /// the track.
    pub fn finish(mut self, out: &mut Vec<f32>) -> Result<()> {
        let Some(resampler) = self.resampler.as_mut() else {
            out.extend_from_slice(&self.pending);
            return Ok(());
        };
        if self.pending.is_empty() {
            return Ok(());
        }

        let need = resampler.input_frames_next();
        let partial = self.pending.len().min(need);
        self.pending.resize(need, 0.0);
        let input = InterleavedSlice::new(&self.pending[..need], 1, need)
            .map_err(|e| anyhow::anyhow!("Cannot wrap samples for resampling: {e}"))?;
        let indexing = Indexing {
            input_offset: 0,
            output_offset: 0,
            partial_len: Some(partial),
            active_channels_mask: None,
        };
        let produced = resampler
            .process(&input, Some(&indexing))
            .map_err(|e| anyhow::anyhow!("Resampling failed: {e}"))?
            .take_data();

        // Only the frames the real input accounts for are kept; the rest is
        // the silence the padding produced.
        let ratio = resampler.resample_ratio();
        let real = ((partial as f64 * ratio).round() as usize).min(produced.len());
        append_after_skip(&produced[..real], &mut self.skip, out);
        Ok(())
    }
}

/// Append `produced` to `out`, first consuming any outstanding delay skip.
fn append_after_skip(produced: &[f32], skip: &mut usize, out: &mut Vec<f32>) {
    let drop = (*skip).min(produced.len());
    *skip -= drop;
    out.extend_from_slice(&produced[drop..]);
}

/// Extract multi-chunk audio segments from a decoded track.
///
/// Returns `clamp(floor(duration / 45), 4, 16)` chunks (or as many as fit for
/// short tracks), each exactly `CHUNK_DURATION_SECS` seconds long, evenly
/// spaced across the 5%–95% span of the track.
pub fn extract_chunks(samples: &[f32], sample_rate: u32) -> Vec<AudioChunk> {
    let chunk_samples = (CHUNK_DURATION_SECS * sample_rate as f64) as usize;
    let total_samples = samples.len();

    if total_samples == 0 || chunk_samples == 0 {
        return Vec::new();
    }

    let duration_secs = total_samples as f64 / sample_rate as f64;

    chunk_offsets(duration_secs)
        .into_iter()
        .filter_map(|offset_secs| {
            let start = (offset_secs * sample_rate as f64) as usize;
            if start >= total_samples {
                return None;
            }
            let end = (start + chunk_samples).min(total_samples);
            let mut chunk = samples[start..end].to_vec();
            // Zero-pad the tail only when the track ran out of audio.
            chunk.resize(chunk_samples, 0.0);
            Some(AudioChunk {
                offset_secs,
                samples: chunk,
            })
        })
        .collect()
}

/// Extract this track's chunks by decoding only the spans it embeds.
///
/// Chunk placement comes from the container's reported duration, so the file
/// does not need decoding before the offsets are known. When the container
/// reports no frame count, the file is decoded in full to learn its duration
/// instead — slower for those files, never wrong.
///
/// The chunks and the duration they were placed from, plus any decode
/// warnings raised along the way.
#[derive(Debug, Clone)]
pub struct ExtractedChunks {
    pub chunks: Vec<AudioChunk>,
    pub duration_secs: f64,
    pub warnings: Vec<String>,
}

pub fn extract_chunks_from_file(path: &Path) -> Result<ExtractedChunks> {
    let mut reader = WindowedDecoder::open(path)?;
    let info = reader.info();

    let Some(duration_secs) = info.duration_secs() else {
        return extract_chunks_by_full_decode(&mut reader, path);
    };

    let window_frames = (CHUNK_DURATION_SECS * info.sample_rate as f64).round() as usize;
    let margin_frames = (RESAMPLE_MARGIN_SECS * info.sample_rate as f64).round() as u64;
    let mut chunks = Vec::new();

    for offset_secs in chunk_offsets(duration_secs) {
        let start_frame = (offset_secs * info.sample_rate as f64) as u64;
        // Decode context on both sides so the resampler's filter is warmed up
        // over the audio that really precedes the chunk. A chunk at the very
        // start of a track has none to warm up on, which is not a defect: no
        // audio precedes it there either.
        let lead = margin_frames.min(start_frame);
        let padded = (lead + window_frames as u64 + margin_frames) as usize;

        let window = reader.read_window(start_frame - lead, padded)?;
        if window.len() <= lead as usize {
            continue;
        }
        chunks.push(AudioChunk {
            offset_secs,
            samples: fit_chunk(&window, info.sample_rate, lead as usize)?,
        });
    }

    if chunks.is_empty() {
        bail!("No audio samples decoded from {}", path.display());
    }

    Ok(ExtractedChunks {
        chunks,
        duration_secs,
        warnings: reader.take_warnings(),
    })
}

/// Fallback for a container that reports no frame count: decode everything,
/// then place chunks against the decoded length.
fn extract_chunks_by_full_decode(
    reader: &mut WindowedDecoder,
    path: &Path,
) -> Result<ExtractedChunks> {
    let src_rate = reader.info().sample_rate;
    let samples = reader.read_all()?;
    if samples.is_empty() {
        bail!("No audio samples decoded from {}", path.display());
    }

    let samples = if src_rate == TARGET_SAMPLE_RATE {
        samples
    } else {
        resample(&samples, src_rate, TARGET_SAMPLE_RATE)?
    };
    let duration_secs = samples.len() as f64 / TARGET_SAMPLE_RATE as f64;

    Ok(ExtractedChunks {
        chunks: extract_chunks(&samples, TARGET_SAMPLE_RATE),
        duration_secs,
        warnings: reader.take_warnings(),
    })
}

/// Resample one decoded window to the model's rate, discard the leading
/// context margin, and fix the length at exactly [`CHUNK_SAMPLES`].
///
/// `lead_frames` is how many source frames of context precede the chunk in
/// `window`. A window is short only when the track ended inside it, in which
/// case the tail is zero-padded.
fn fit_chunk(window: &[f32], src_rate: u32, lead_frames: usize) -> Result<Vec<f32>> {
    let mut samples = if src_rate == TARGET_SAMPLE_RATE {
        window[lead_frames.min(window.len())..].to_vec()
    } else {
        let ratio = TARGET_SAMPLE_RATE as f64 / src_rate as f64;
        let lead_out = (lead_frames as f64 * ratio).round() as usize;

        let mut resampler = build_resampler(src_rate, TARGET_SAMPLE_RATE)?;
        // The retained region must begin after the filter has seen enough
        // input to have forgotten the silence it started against. rubato
        // reports that span as `output_delay`; the margin has to exceed it,
        // and this is checked rather than asserted in a comment.
        ensure!(
            lead_frames == 0 || lead_out >= resampler.output_delay(),
            "resampler context margin of {lead_out} output frames is shorter than its \
             {} frame filter delay",
            resampler.output_delay()
        );

        let input = InterleavedSlice::new(window, 1, window.len())
            .map_err(|e| anyhow::anyhow!("Cannot wrap samples for resampling: {e}"))?;
        let output = resampler
            .process_all(&input, window.len(), None)
            .map_err(|e| anyhow::anyhow!("Resampling failed: {e}"))?
            .take_data();

        output[lead_out.min(output.len())..].to_vec()
    };

    samples.resize(CHUNK_SAMPLES, 0.0);
    Ok(samples)
}

/// Format a chunk offset in seconds as `m:ss`.
pub fn format_offset(offset_secs: f64) -> String {
    let total = offset_secs.max(0.0).round() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A committed fixture: 6 s of synthetic stereo tones at 44.1 kHz,
    /// transcoded to each container. No library audio is involved.
    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/audio")
            .join(name)
    }

    /// Every container the fixture set covers. The `_noxing` MP3 has no Xing
    /// header, so it has neither a seek index nor an accurate duration — the
    /// case where a seek is least likely to land where it was asked to.
    const FIXTURES: [&str; 5] = [
        "tone.mp3",
        "tone_noxing.mp3",
        "tone.m4a",
        "tone_nopns.m4a",
        "tone.flac",
    ];

    /// The fixtures a windowed decode can reproduce bit for bit.
    ///
    /// `tone.m4a` is excluded and tested separately: it was encoded with AAC
    /// perceptual noise substitution, where the decoder *synthesises* the
    /// content of noise bands from a generator whose state depends on how much
    /// of the stream has been decoded. Those samples are not determined by the
    /// file at all, so no decode strategy can reproduce them exactly.
    /// `tone_nopns.m4a` is the same audio encoded with `-aac_pns 0`, and is
    /// bit-identical.
    const BIT_IDENTICAL_FIXTURES: [&str; 4] =
        ["tone.mp3", "tone_noxing.mp3", "tone_nopns.m4a", "tone.flac"];

    #[test]
    fn chunk_count_boundaries() {
        assert_eq!(
            chunk_count_for_duration(150.0),
            4,
            "floor(150/45)=3 clamps up"
        );
        assert_eq!(chunk_count_for_duration(369.0), 8);
        assert_eq!(chunk_count_for_duration(720.0), 16);
        assert_eq!(
            chunk_count_for_duration(4294.0),
            16,
            "floor(4294/45)=95 clamps down"
        );
        assert_eq!(chunk_count_for_duration(110.0), 4);
        assert_eq!(
            chunk_count_for_duration(180.0),
            4,
            "floor(180/45)=4 exactly"
        );
    }

    #[test]
    fn offsets_stay_in_span_and_do_not_overlap() {
        for duration in [110.0, 150.0, 240.0, 369.0, 600.0, 720.0, 4294.0] {
            let offsets = chunk_offsets(duration);
            let span_start = SPAN_START * duration;
            let span_end = SPAN_END * duration;

            assert!(!offsets.is_empty(), "{duration}s yielded no chunks");
            for w in offsets.windows(2) {
                assert!(
                    w[1] - w[0] >= CHUNK_DURATION_SECS - 1e-9,
                    "chunks overlap at {duration}s: {w:?}"
                );
            }
            assert!(
                offsets[0] >= span_start - 1e-9,
                "{duration}s starts before span"
            );
            let last_end = offsets[offsets.len() - 1] + CHUNK_DURATION_SECS;
            assert!(last_end <= span_end + 1e-9, "{duration}s ends past span");
        }
    }

    #[test]
    fn offsets_are_deterministic() {
        for duration in [110.0, 369.0, 4294.0] {
            assert_eq!(chunk_offsets(duration), chunk_offsets(duration));
        }
    }

    #[test]
    fn short_track_yields_as_many_chunks_as_fit() {
        // 0.9 * 60 = 54s of span holds 5 non-overlapping 10s chunks, so the
        // 4-chunk minimum is satisfiable.
        assert_eq!(chunk_offsets(60.0).len(), 4);

        // 0.9 * 30 = 27s of span holds only 2.
        assert_eq!(chunk_offsets(30.0).len(), 2);

        // Nothing fits at all: one padded chunk from the head of the track.
        assert_eq!(chunk_offsets(8.0), vec![0.0]);
    }

    #[test]
    fn extract_chunks_reports_offsets() {
        let sample_rate = 48_000u32;
        let samples = vec![0.25f32; 369 * sample_rate as usize];
        let chunks = extract_chunks(&samples, sample_rate);

        assert_eq!(chunks.len(), 8);
        for chunk in &chunks {
            assert_eq!(chunk.samples.len(), 10 * sample_rate as usize);
        }
        assert_eq!(
            chunks.iter().map(|c| c.offset_secs).collect::<Vec<_>>(),
            chunk_offsets(369.0)
        );
    }

    #[test]
    fn container_duration_matches_decoded_length() {
        for name in FIXTURES {
            let path = fixture(name);
            let info = WindowedDecoder::open(&path).unwrap().info();
            let reported = info.duration_secs().expect("fixture reports a duration");

            let (samples, rate) = load_audio(&path).unwrap();
            let decoded = samples.len() as f64 / rate as f64;

            // `tone_noxing.mp3` has no Xing header, so its duration is
            // estimated from bitrate; the others are exact. 10% is loose
            // enough for that estimate and tight enough to catch a unit error.
            assert!(
                (reported - decoded).abs() / decoded < 0.10,
                "{name}: container says {reported}s, decode says {decoded}s"
            );
        }
    }

    #[test]
    fn duration_is_unknown_without_a_frame_count() {
        let info = TrackInfo {
            sample_rate: 44_100,
            channels: 2,
            num_frames: None,
        };
        assert_eq!(info.duration_secs(), None);
    }

    #[test]
    fn seek_decoded_window_matches_full_decode() {
        for name in BIT_IDENTICAL_FIXTURES {
            let path = fixture(name);
            let (full, rate) = load_audio(&path).unwrap();
            let mut reader = WindowedDecoder::open(&path).unwrap();

            // Fractions of the decoded length, so the last window stays
            // inside every fixture regardless of its duration. They land
            // mid-packet, and are visited out of order so a backwards seek is
            // exercised too.
            let len = rate as usize / 2;
            for fraction in [0.4f64, 0.0, 0.75, 0.2] {
                let start = (full.len() as f64 * fraction) as usize;
                let window = reader.read_window(start as u64, len).unwrap();

                assert_eq!(window.len(), len, "{name} @{fraction}: short window");
                assert_eq!(
                    window.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
                    full[start..start + len]
                        .iter()
                        .map(|s| s.to_bits())
                        .collect::<Vec<_>>(),
                    "{name} @{fraction}: seeked window differs from full decode"
                );
            }
        }
    }

    #[test]
    fn window_starts_at_the_requested_sample_without_a_seek_index() {
        // A VBR MP3 with no Xing header has no seek index, so the seek is a
        // best-effort guess. The window must still begin at exactly the
        // requested sample: correctness comes from trimming, not from seek
        // precision.
        let path = fixture("tone_noxing.mp3");
        let (full, rate) = load_audio(&path).unwrap();
        let mut reader = WindowedDecoder::open(&path).unwrap();

        // Sample offsets that are not multiples of the 1152-frame MP3 packet,
        // so a packet-aligned seek cannot accidentally be right.
        for start in [1u64, 577, 100_003, 150_001] {
            let len = 4096;
            let window = reader.read_window(start, len).unwrap();
            assert_eq!(window.len(), len, "short window at {start}");
            assert_eq!(
                window[0].to_bits(),
                full[start as usize].to_bits(),
                "window at sample {start} (rate {rate}) does not start there"
            );
            assert!(
                window
                    .iter()
                    .zip(&full[start as usize..])
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "window at sample {start} diverges from full decode"
            );
        }
    }

    #[test]
    fn windowed_extraction_yields_exact_length_chunks() {
        for name in FIXTURES {
            let path = fixture(name);
            let ExtractedChunks {
                chunks,
                duration_secs: duration,
                ..
            } = extract_chunks_from_file(&path).unwrap();

            // The 6 s fixture cannot hold a 10 s chunk in its 5%-95% span, so
            // one zero-padded chunk is taken from the head of the track.
            assert_eq!(chunks.len(), 1, "{name}");
            assert_eq!(chunks[0].offset_secs, 0.0, "{name}");
            assert_eq!(
                chunks[0].samples.len(),
                (CHUNK_DURATION_SECS * TARGET_SAMPLE_RATE as f64) as usize,
                "{name}: chunk is not exactly 10 s at the target rate"
            );
            // `tone_noxing.mp3` reports a bitrate estimate rather than a real
            // duration, which for a 6 s VBR file lands ~18% low. Chunk
            // placement still falls inside the audio, which is what matters.
            assert!(
                (4.0..7.0).contains(&duration),
                "{name}: duration {duration}"
            );
        }
    }

    #[test]
    fn full_decode_fallback_still_produces_chunks() {
        // The path taken when a container reports no frame count. It is
        // exercised directly because every fixture container does report one.
        let path = fixture("tone.flac");
        let mut reader = WindowedDecoder::open(&path).unwrap();
        let ExtractedChunks {
            chunks,
            duration_secs: duration,
            ..
        } = extract_chunks_by_full_decode(&mut reader, &path).unwrap();

        assert_eq!(chunks.len(), 1);
        assert_eq!(
            chunks[0].samples.len(),
            (CHUNK_DURATION_SECS * TARGET_SAMPLE_RATE as f64) as usize
        );
        assert!((5.0..7.0).contains(&duration), "duration {duration}");
    }

    #[test]
    fn aac_noise_substitution_is_the_only_inexact_case() {
        // AAC perceptual noise substitution replaces low-energy bands with
        // noise the decoder generates itself, from a generator advanced by
        // every packet decoded since the start of the stream. A window decoded
        // after a seek therefore gets different noise — which is why
        // `tone.m4a` cannot join the bit-identity test above.
        //
        // Measured here so the size of the effect is on record: the worst
        // sample differs by 2.1e-5 against a 0.512 peak (-93 dB), and the RMS
        // error is 4.9e-6. One least-significant bit of a 16-bit sample is
        // 3.1e-5, so the discrepancy is smaller than the quantisation of the
        // CD-quality audio it came from.
        let path = fixture("tone.m4a");
        let (full, rate) = load_audio(&path).unwrap();
        let start = full.len() / 2;
        let len = rate as usize / 2;

        let mut reader = WindowedDecoder::open(&path).unwrap();
        let window = reader.read_window(start as u64, len).unwrap();

        let max_abs = window
            .iter()
            .zip(&full[start..])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);

        assert!(
            max_abs < 1.0e-4,
            "windowed AAC decode differs by {max_abs}, far more than noise substitution explains"
        );
    }

    /// A deterministic test signal: a tone plus a higher partial, so a
    /// resampler's passband and its phase behaviour both show up.
    fn test_signal(rate: u32, secs: f64, phase: f64) -> Vec<f32> {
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

    /// The linear interpolation this change replaced, kept here so the
    /// aliasing test states its baseline in the same run rather than quoting
    /// a number from elsewhere.
    fn linear_resample(samples: &[f32], src_rate: u32, target_rate: u32) -> Vec<f32> {
        let ratio = target_rate as f64 / src_rate as f64;
        let output_len = (samples.len() as f64 * ratio) as usize;
        (0..output_len)
            .map(|i| {
                let src_idx = i as f64 / ratio;
                let idx0 = src_idx.floor() as usize;
                let idx1 = (idx0 + 1).min(samples.len() - 1);
                let frac = (src_idx - idx0 as f64) as f32;
                samples[idx0] * (1.0 - frac) + samples[idx1] * frac
            })
            .collect()
    }

    #[test]
    fn resampling_does_not_alias_ultrasonic_content() {
        // A 30 kHz tone at 96 kHz is entirely above the 24 kHz Nyquist of the
        // output, so *everything* the resampled signal contains is alias
        // energy. Edges are skipped: start-up and run-out transients are an
        // artefact of resampling a finite clip.
        let rate = 96_000u32;
        let n = rate as usize * 2;
        let tone: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f64::consts::PI * 30_000.0 * i as f64 / rate as f64).sin() as f32)
            .collect();

        let peak = |samples: &[f32]| {
            samples[4_000..samples.len() - 4_000]
                .iter()
                .fold(0.0f32, |m, s| m.max(s.abs()))
        };

        let band_limited = peak(&resample(&tone, rate, TARGET_SAMPLE_RATE).unwrap());
        let linear = peak(&linear_resample(&tone, rate, TARGET_SAMPLE_RATE));

        // Measured: the band-limited resampler leaves 3.7e-8 (-148 dB) where
        // linear interpolation passes 1.0 (0 dB) of the 30 kHz tone straight
        // into the band CLAP listens to -- a 2.7e7x difference.
        assert!(
            band_limited < 1.0e-5,
            "alias residual {band_limited} is not attenuated"
        );
        assert!(
            linear > 0.5,
            "the linear baseline should alias badly; measured {linear}"
        );
        assert!(
            linear / band_limited > 10_000.0,
            "attenuation against the linear baseline is only {}x",
            linear / band_limited
        );
    }

    #[test]
    fn chunk_audio_does_not_depend_on_surrounding_context() {
        // The same passage of audio, sitting at two different offsets in two
        // tracks whose surrounding material is unrelated. The chunk taken from
        // it must be identical in both, which is what lets an offset be
        // compared across tracks at all.
        let rate = 44_100u32;
        let margin = (RESAMPLE_MARGIN_SECS * rate as f64).round() as usize;
        let chunk_frames = (CHUNK_DURATION_SECS * rate as f64) as usize;
        let passage = test_signal(rate, CHUNK_DURATION_SECS + 2.0 * RESAMPLE_MARGIN_SECS, 0.0);

        // Two tracks: different lead-ins, different lengths, different
        // material either side of the shared passage.
        let mut track_a: Vec<f32> = test_signal(rate, 3.0, 11.0);
        let start_a = track_a.len() + margin;
        track_a.extend_from_slice(&passage);
        track_a.extend(test_signal(rate, 2.0, 77.0));

        let mut track_b: Vec<f32> = test_signal(rate, 7.5, 913.0);
        let start_b = track_b.len() + margin;
        track_b.extend_from_slice(&passage);
        track_b.extend(test_signal(rate, 30.0, 5.0));

        let cut = |track: &[f32], start: usize| {
            fit_chunk(
                &track[start - margin..start + chunk_frames + margin],
                rate,
                margin,
            )
            .unwrap()
        };
        let from_a = cut(&track_a, start_a);
        let from_b = cut(&track_b, start_b);

        assert_ne!(start_a, start_b, "the two offsets must actually differ");
        assert!(
            from_a
                .iter()
                .zip(&from_b)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "the same audio at a different offset produced a different chunk"
        );

        // And the margin genuinely does something: cutting the same chunk with
        // no context ahead of it gives a different answer, which is the
        // cold-filter error the margin exists to keep out of the output.
        let cold = fit_chunk(&passage[margin..], rate, 0).unwrap();
        let cold_error = cold
            .iter()
            .zip(&from_a)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            cold_error > 0.0,
            "the context margin changed nothing, so it is not being used"
        );
    }

    #[test]
    fn every_chunk_is_exactly_ten_seconds_at_any_source_rate() {
        for rate in [8_000u32, 11_025, 22_050, 44_100, 48_000, 96_000] {
            let margin = (RESAMPLE_MARGIN_SECS * rate as f64).round() as usize;
            for lead in [0, margin] {
                let window = test_signal(
                    rate,
                    CHUNK_DURATION_SECS + 2.0 * RESAMPLE_MARGIN_SECS,
                    lead as f64,
                );
                let chunk = fit_chunk(&window, rate, lead).unwrap();
                assert_eq!(
                    chunk.len(),
                    CHUNK_SAMPLES,
                    "{rate} Hz with {lead} frames of lead"
                );
            }

            // A window cut short by the end of the track is padded, not
            // truncated.
            let short = test_signal(rate, 1.0, 0.0);
            assert_eq!(fit_chunk(&short, rate, 0).unwrap().len(), CHUNK_SAMPLES);
        }
    }

    #[test]
    fn the_context_margin_exceeds_the_resampler_filter_delay() {
        // 6.4 as a property rather than a comment: `fit_chunk` refuses a
        // margin shorter than the filter it is meant to warm up. Asserted
        // here for every rate the library can hold.
        for rate in [8_000u32, 11_025, 22_050, 44_100, 96_000] {
            let margin_out = (RESAMPLE_MARGIN_SECS * rate as f64).round()
                * TARGET_SAMPLE_RATE as f64
                / rate as f64;
            let delay = build_resampler(rate, TARGET_SAMPLE_RATE)
                .unwrap()
                .output_delay();
            assert!(
                margin_out.round() as usize >= delay,
                "{rate} Hz: margin is {margin_out} output frames against a {delay} frame delay"
            );
        }
    }

    #[test]
    fn chunk_offsets_are_stable_across_runs_of_the_same_file() {
        let path = fixture("tone.mp3");
        let first = extract_chunks_from_file(&path).unwrap();
        let second = extract_chunks_from_file(&path).unwrap();

        assert_eq!(first.duration_secs, second.duration_secs);
        assert_eq!(
            first
                .chunks
                .iter()
                .map(|c| c.offset_secs)
                .collect::<Vec<_>>(),
            second
                .chunks
                .iter()
                .map(|c| c.offset_secs)
                .collect::<Vec<_>>()
        );
        assert!(
            first.chunks[0]
                .samples
                .iter()
                .zip(&second.chunks[0].samples)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "the same file produced different chunk audio on a second run"
        );
    }

    /// Feed `samples` through a [`StreamResampler`] in packets of ragged sizes.
    fn stream_resample(samples: &[f32], src: u32, dst: u32, packets: &[usize]) -> Vec<f32> {
        let mut resampler = StreamResampler::new(src, dst).unwrap();
        let mut out = Vec::new();
        let mut i = 0usize;
        let mut p = 0usize;
        while i < samples.len() {
            let n = packets[p % packets.len()].min(samples.len() - i);
            resampler.push(&samples[i..i + n], &mut out).unwrap();
            i += n;
            p += 1;
        }
        resampler.finish(&mut out).unwrap();
        out
    }

    #[test]
    fn streaming_a_track_in_packets_matches_converting_it_whole() {
        // The analysis pass cannot hold a whole track at its source rate, so
        // it streams. Streaming must not change the audio: the same track fed
        // in arbitrary packet sizes has to come out as the clip converted in
        // one call, or every feature read off the stream is reading different
        // audio than the embeddings did.
        let src = 44_100u32;
        let signal = test_signal(src, 4.0, 0.0);
        let whole = resample(&signal, src, TARGET_SAMPLE_RATE).unwrap();
        let streamed = stream_resample(&signal, src, TARGET_SAMPLE_RATE, &[1024, 4096, 63, 7717]);

        // `resample` drives the same stream, so both are delay-compensated and
        // already aligned; they must agree sample for sample.
        let n = streamed.len().min(whole.len());
        assert!(
            n > TARGET_SAMPLE_RATE as usize * 3,
            "only {n} frames to compare"
        );
        let err = whole[..n]
            .iter()
            .zip(&streamed[..n])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            err < 1.0e-4,
            "streamed output diverges from the whole-clip conversion by {err}"
        );
    }

    #[test]
    fn packet_boundaries_do_not_stamp_transients_into_the_stream() {
        // The naive alternative -- calling `resample` once per packet -- throws
        // the filter state away at every boundary and splices the results, so
        // the waveform jumps where the packets meet. The analysis would read
        // those jumps as onsets. A steady tone stays smooth through the
        // stream; the spliced baseline does not.
        let src = 44_100u32;
        let n = src as usize * 2;
        let tone: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f64::consts::PI * 440.0 * i as f64 / src as f64).sin() as f32)
            .collect();
        let packet = 2_000usize;

        let streamed = stream_resample(&tone, src, TARGET_SAMPLE_RATE, &[packet]);
        let per_packet: Vec<f32> = tone
            .chunks(packet)
            .flat_map(|c| resample(c, src, TARGET_SAMPLE_RATE).unwrap())
            .collect();

        // A 440 Hz tone at 48 kHz turns over slowly, so its second difference
        // is ~3e-3 per sample. A splice breaks that; the size of the break is
        // the size of the discontinuity. Skip each signal's run-in and run-out.
        let worst_jump = |s: &[f32]| {
            let skip = TARGET_SAMPLE_RATE as usize / 10;
            s[skip..s.len() - skip]
                .windows(3)
                .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
                .fold(0.0f32, f32::max)
        };

        let streamed_jump = worst_jump(&streamed);
        let spliced_jump = worst_jump(&per_packet);
        assert!(
            streamed_jump < 0.01,
            "the streamed tone jumps by {streamed_jump}, so a boundary left a discontinuity"
        );
        assert!(
            spliced_jump > streamed_jump * 10.0,
            "the per-packet baseline should be visibly worse; it jumped by {spliced_jump} \
             against {streamed_jump}"
        );
    }
}
