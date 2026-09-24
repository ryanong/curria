//! Reading Traktor's beatgrid tempo out of the `TRAKTOR4` ID3 private frame.
//!
//! This is reference data, not a computed feature. It exists so the tempo
//! estimator can be scored against a tempo somebody else's analyser committed
//! to — see the tempo validation gate in the change design. Nothing here feeds
//! the classifier.
//!
//! # Why not read the `TBPM` tag instead
//!
//! Both exist, and they are not equivalent. `TBPM` in this library is written
//! as a rounded integer, so it cannot distinguish 121.5 from 122 and carries
//! ±0.5 BPM of quantisation before any estimator error. Traktor's beatgrid
//! tempo is a full `f32` — 80.00032, 60.446 — because it is the value the
//! beatgrid was actually laid out with. Scoring against it needs no rounding
//! allowance, which makes it the stronger of the two references.
//!
//! # Frame layout
//!
//! The private frame owner is the literal string `TRAKTOR4`. Its payload is a
//! tree of chunks, each a 12-byte header followed by its body:
//!
//! ```text
//! offset 0  4 bytes  chunk id, ASCII, stored byte-reversed ("DMRT" is "TRMD")
//! offset 4  4 bytes  body length, little-endian u32
//! offset 8  4 bytes  chunk version, little-endian u32
//! offset 12 ...      body
//! ```
//!
//! The chunks this module cares about nest as `TRMD > DATA > HBPM`, where
//! `HBPM`'s body is a single little-endian `f32`. Traktor pads the frame with
//! zero bytes after the top-level `TRMD` chunk, so a zero-length chunk id
//! terminates the walk rather than being an error.
//!
//! The layout is not documented by Native Instruments. It was recovered by
//! inspecting the 166 files in the reference library that carry the frame, all
//! of which parse consistently and whose `HBPM` agrees with their `TBPM` tag
//! wherever both are present.

use anyhow::{Context, Result};
use lofty::config::ParseOptions;
use lofty::file::AudioFile;
use lofty::id3::v2::Frame;
use lofty::mpeg::MpegFile;
use std::path::Path;

/// Owner string identifying Traktor's private frame.
const TRAKTOR_OWNER: &str = "TRAKTOR4";

/// Chunk ids, as they read once un-reversed.
const CHUNK_TRMD: &[u8; 4] = b"TRMD";
const CHUNK_DATA: &[u8; 4] = b"DATA";
const CHUNK_HBPM: &[u8; 4] = b"HBPM";

/// Size of a chunk header: id, length, version.
const CHUNK_HEADER: usize = 12;

/// Tempo bounds a beatgrid value must fall within to be believed.
///
/// A parse that wandered off the chunk boundaries will still produce a
/// well-formed `f32`; these bounds reject the implausible ones rather than
/// feeding garbage into the validation report.
const MIN_BPM: f32 = 20.0;
const MAX_BPM: f32 = 400.0;

/// Read the Traktor beatgrid tempo from `path`, if the file carries one.
///
/// Returns `Ok(None)` for a file with no `TRAKTOR4` frame, no `HBPM` chunk, or
/// an implausible tempo — all of which mean "no reference tempo here", not a
/// failure. Only an unreadable file is an error.
pub fn beatgrid_bpm(path: &Path) -> Result<Option<f32>> {
    // ID3v2 lives in MPEG and AIFF containers. Every file in the reference set
    // is an mp3; an AIFF arm can be added if that stops being true.
    let is_mp3 = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("mp3"));
    if !is_mp3 {
        return Ok(None);
    }

    let file = std::fs::File::open(path)
        .with_context(|| format!("opening {} to read its Traktor frame", path.display()))?;
    let mut reader = std::io::BufReader::new(file);

    // Audio properties are the expensive part of a read and are not wanted
    // here, so they are turned off.
    let parsed = MpegFile::read_from(&mut reader, ParseOptions::new().read_properties(false));
    let Ok(parsed) = parsed else {
        // A container lofty cannot parse carries no reference tempo, which is
        // the same situation as a file with no Traktor frame.
        return Ok(None);
    };
    let Some(tag) = parsed.id3v2() else {
        return Ok(None);
    };

    // There is usually more than one PRIV frame, so `get(PRIV)` is not enough.
    for frame in tag {
        let Frame::Private(private) = frame else {
            continue;
        };
        if private.owner != TRAKTOR_OWNER {
            continue;
        }
        if let Some(bpm) = parse_hbpm(&private.private_data) {
            return Ok(Some(bpm));
        }
    }

    Ok(None)
}

/// Walk a `TRAKTOR4` payload and return its `HBPM` value.
pub fn parse_hbpm(payload: &[u8]) -> Option<f32> {
    let body = find_chunk(payload, CHUNK_HBPM, 0)?;
    if body.len() != 4 {
        return None;
    }
    let bpm = f32::from_le_bytes([body[0], body[1], body[2], body[3]]);
    (bpm.is_finite() && (MIN_BPM..=MAX_BPM).contains(&bpm)).then_some(bpm)
}

/// Depth-first search for a chunk by id.
///
/// Only the two known container chunks are descended into; anything else is
/// treated as opaque, so a payload chunk whose bytes happen to look like a
/// chunk header is not mistaken for structure.
fn find_chunk<'a>(buf: &'a [u8], want: &[u8; 4], depth: usize) -> Option<&'a [u8]> {
    // The real tree is three levels deep. The bound stops a malformed frame
    // from recursing without end.
    const MAX_DEPTH: usize = 8;
    if depth > MAX_DEPTH {
        return None;
    }

    let mut at = 0usize;
    while at + CHUNK_HEADER <= buf.len() {
        let mut id = [0u8; 4];
        id.copy_from_slice(&buf[at..at + 4]);
        id.reverse();

        let len = u32::from_le_bytes([buf[at + 4], buf[at + 5], buf[at + 6], buf[at + 7]]) as usize;
        // Zero length is the trailing pad, not a chunk.
        if len == 0 || at + CHUNK_HEADER + len > buf.len() {
            return None;
        }
        let body = &buf[at + CHUNK_HEADER..at + CHUNK_HEADER + len];

        if &id == want {
            return Some(body);
        }
        if &id == CHUNK_TRMD || &id == CHUNK_DATA {
            if let Some(found) = find_chunk(body, want, depth + 1) {
                return Some(found);
            }
        }
        at += CHUNK_HEADER + len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build one chunk: byte-reversed id, little-endian length, version, body.
    fn chunk(id: &[u8; 4], version: u32, body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(CHUNK_HEADER + body.len());
        let mut reversed = *id;
        reversed.reverse();
        out.extend_from_slice(&reversed);
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(body);
        out
    }

    /// A payload shaped like the real thing: the tempo nested two levels down,
    /// sibling chunks around it, and trailing zero padding.
    fn payload(bpm: f32) -> Vec<u8> {
        let mut data = chunk(b"ANDB", 0, &1.5f32.to_le_bytes());
        data.extend(chunk(b"BITR", 0, &320_000u32.to_le_bytes()));
        data.extend(chunk(b"HBPM", 0, &bpm.to_le_bytes()));
        data.extend(chunk(b"TLEN", 0, &316u32.to_le_bytes()));

        let mut trmd = chunk(b"CHKS", 0, &0u32.to_le_bytes());
        trmd.extend(chunk(b"DATA", 16, &data));

        let mut out = chunk(b"TRMD", 2, &trmd);
        out.extend(std::iter::repeat_n(0u8, 512));
        out
    }

    #[test]
    fn finds_the_tempo_nested_under_trmd_and_data() {
        assert_eq!(parse_hbpm(&payload(122.0)), Some(122.0));
    }

    #[test]
    fn keeps_the_fractional_part() {
        // The whole reason to prefer this over `TBPM`: it is not an integer.
        assert_eq!(parse_hbpm(&payload(80.000_32)), Some(80.000_32));
    }

    #[test]
    fn trailing_padding_is_not_an_error() {
        let mut p = payload(128.0);
        p.extend(std::iter::repeat_n(0u8, 4096));
        assert_eq!(parse_hbpm(&p), Some(128.0));
    }

    #[test]
    fn a_payload_without_the_chunk_yields_none() {
        let data = chunk(b"BITR", 0, &320_000u32.to_le_bytes());
        let trmd = chunk(b"DATA", 16, &data);
        assert_eq!(parse_hbpm(&chunk(b"TRMD", 2, &trmd)), None);
    }

    #[test]
    fn an_implausible_tempo_is_rejected() {
        assert_eq!(parse_hbpm(&payload(0.0)), None);
        assert_eq!(parse_hbpm(&payload(1.0e9)), None);
        assert_eq!(parse_hbpm(&payload(f32::NAN)), None);
    }

    #[test]
    fn truncation_does_not_panic() {
        let full = payload(120.0);
        for cut in 0..full.len().min(200) {
            let _ = parse_hbpm(&full[..cut]);
        }
    }

    #[test]
    fn garbage_does_not_panic() {
        let mut rng: u32 = 0x9e37_79b9;
        let noise: Vec<u8> = (0..4096)
            .map(|_| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (rng >> 24) as u8
            })
            .collect();
        let _ = parse_hbpm(&noise);
    }
}
