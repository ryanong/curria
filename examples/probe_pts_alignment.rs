//! Probe: does packet PTS map linearly onto the raw decoded frame index?
//!
//! Windowed decoding needs to convert "sample N of the track" into "seek here,
//! then discard this many frames". That conversion is only sound if the frame
//! index implied by a packet's PTS matches the index the same frame would have
//! in a straight front-to-back decode. Encoder delay and packet trimming could
//! break that. Measure it rather than assume it.

use anyhow::{Context, Result};
use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

fn main() -> Result<()> {
    for file in std::env::args().skip(1) {
        let path = Path::new(&file);
        let f = std::fs::File::open(path)?;
        let mss = MediaSourceStream::new(Box::new(f), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let mut format = symphonia::default::get_probe().probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )?;
        let track = format.default_track(TrackType::Audio).context("no track")?;
        let track_id = track.id;
        let num_frames = track.num_frames;
        let start_ts = track.start_ts;
        let time_base = track.time_base;
        let delay = track.delay;
        let padding = track.padding;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|cp| cp.audio())
            .context("no params")?;
        let sample_rate = params.sample_rate.context("no rate")?;
        let mut decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())?;

        let mut raw: u64 = 0;
        let mut mismatches = 0usize;
        let mut first_pts: Option<i64> = None;
        let mut first_trim: Option<(u64, u64)> = None;
        let mut packets = 0usize;

        while let Some(packet) = format.next_packet()? {
            if packet.track_id != track_id {
                continue;
            }
            let pts = packet.pts.get();
            if first_pts.is_none() {
                first_pts = Some(pts);
                first_trim = Some((packet.trim_start.get(), packet.trim_end.get()));
            }
            let decoded = match decoder.decode(&packet) {
                Ok(b) => b,
                Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
                Err(e) => return Err(e.into()),
            };
            let n = decoded.frames() as u64;
            if pts != raw as i64 {
                if mismatches < 6 {
                    println!(
                        "  mismatch pkt#{packets} pts={pts} raw={raw} frames={n} \
                         trim=({}, {})",
                        packet.trim_start.get(),
                        packet.trim_end.get()
                    );
                }
                mismatches += 1;
            }
            raw += n;
            packets += 1;
        }

        println!(
            "{:<24} rate={sample_rate} frames_decoded={raw} num_frames={:?} packets={packets} \
             first_pts={:?} first_trim={:?} start_ts={:?} tb={:?} delay={:?} pad={:?} \
             pts!=raw in {mismatches} packets",
            path.file_name().unwrap().to_string_lossy(),
            num_frames,
            first_pts,
            first_trim,
            start_ts,
            time_base,
            delay,
            padding,
        );
    }
    Ok(())
}
