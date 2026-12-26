//! Reading audio files: whole, a window at a time, or packet by packet.

#[cfg(any(test, feature = "lab"))]
use anyhow::bail;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{TimeBase, Timestamp};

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::test_audio::{FIXTURES, fixture};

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
}
