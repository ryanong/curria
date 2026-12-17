//! Playing real files through the decoder, with no audio device.

use std::path::{Path, PathBuf};

use curria_gui::playback::{FileSongs, OpenError, Song, SongOpener};

const SOURCE_RATE: u32 = 44_100;
const OUTPUT_RATE: u32 = 48_000;

/// A mono 16-bit WAV of `secs` seconds of a 440 Hz tone.
fn write_wav(dir: &Path, secs: u32) -> PathBuf {
    let samples: Vec<i16> = (0..SOURCE_RATE * secs)
        .map(|i| {
            ((i as f32 * 440.0 * std::f32::consts::TAU / SOURCE_RATE as f32).sin() * 8000.0) as i16
        })
        .collect();
    let data_len = samples.len() as u32 * 2;
    let mut bytes = Vec::new();
    bytes.extend(b"RIFF");
    bytes.extend((36 + data_len).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(SOURCE_RATE.to_le_bytes());
    bytes.extend((SOURCE_RATE * 2).to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data_len.to_le_bytes());
    for sample in samples {
        bytes.extend(sample.to_le_bytes());
    }
    let path = dir.join("tone.wav");
    std::fs::write(&path, bytes).unwrap();
    path
}

fn read_to_end(song: &mut dyn Song) -> usize {
    let mut samples = Vec::new();
    while song.read(&mut samples).unwrap() {}
    samples.len() / 2
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("curria-gui-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_file_plays_to_its_end_at_the_output_rate() {
    let dir = scratch_dir("end");
    let path = write_wav(&dir, 2);
    let mut song = FileSongs.open(path.to_str().unwrap(), OUTPUT_RATE).unwrap();

    let frames = read_to_end(song.as_mut());

    let expected = 2 * OUTPUT_RATE as usize;
    assert!(
        frames.abs_diff(expected) < 2_000,
        "read {frames} frames, expected about {expected}"
    );
}

#[test]
fn seeking_plays_only_what_comes_after_the_point() {
    let dir = scratch_dir("seek");
    let path = write_wav(&dir, 4);
    let mut song = FileSongs.open(path.to_str().unwrap(), OUTPUT_RATE).unwrap();

    song.seek(3.0).unwrap();
    let frames = read_to_end(song.as_mut());

    let expected = OUTPUT_RATE as usize;
    assert!(
        frames.abs_diff(expected) < 2_000,
        "read {frames} frames, expected about {expected}"
    );
}

#[test]
fn a_song_knows_its_length() {
    let dir = scratch_dir("length");
    let path = write_wav(&dir, 3);

    let song = FileSongs.open(path.to_str().unwrap(), OUTPUT_RATE).unwrap();

    assert_eq!(song.duration_secs(), Some(3.0));
}

#[test]
fn a_file_that_is_not_there_is_missing() {
    let result = FileSongs.open("/nowhere/at/all.mp3", OUTPUT_RATE);

    assert!(matches!(result, Err(OpenError::Missing)));
}

#[test]
fn a_file_that_is_not_audio_cannot_be_played() {
    let dir = scratch_dir("notaudio");
    let path = dir.join("notes.txt");
    std::fs::write(&path, "not audio").unwrap();

    let result = FileSongs.open(path.to_str().unwrap(), OUTPUT_RATE);

    assert!(matches!(result, Err(OpenError::Unreadable(_))));
}
