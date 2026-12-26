//! Band-limited sample-rate conversion, for a whole clip or a stream.

use anyhow::{Context, Result};
use audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler, WindowFunction};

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

/// Build the pinned band-limited resampler for one conversion.
///
/// The resampler carries filter state, so the chunk path builds one per window
/// rather than sharing it: a reused resampler would make a chunk depend on what
/// was resampled before it. The streaming path deliberately does the opposite
/// and keeps one alive for a whole track, which is why this is shared rather
/// than inlined — both paths must use the same profile.
pub(super) fn build_resampler(src_rate: u32, target_rate: u32) -> Result<Fft<f32>> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::TARGET_SAMPLE_RATE;
    use crate::signal::test_audio::test_signal;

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
