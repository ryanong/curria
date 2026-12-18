//! How many songs Similar, More intense and Calmer offer after five songs
//! spread across the library's intensities, to check the six-point band.
//!
//! `cargo run --release --example next_song_counts -- LIBRARY.db`

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use curria::journeys::{Direction, KeyFit};
use curria::{Config, Library, ListedTrack, TrackOrder};

const SAMPLES: usize = 5;

fn main() -> Result<()> {
    let db = PathBuf::from(std::env::args().nth(1).context("give a library")?);
    let library = Library::open_with(&db, Config::default())?;
    let mut songs: Vec<ListedTrack> = library
        .list_tracks()
        .run(None, TrackOrder::Id)?
        .into_iter()
        .filter(|song| song.intensity.is_some())
        .collect();
    songs.sort_by(|a, b| overall(a).total_cmp(&overall(b)));
    println!("{} songs with an intensity", songs.len());
    println!("| Song | Intensity | Key | Similar | More intense | Calmer | Same key | Blends |");
    println!("|---|---|---|---|---|---|---|---|");
    for nth in 0..SAMPLES {
        let from = &songs[(songs.len() - 1) * (2 * nth + 1) / (2 * SAMPLES)];
        let others: Vec<_> = songs
            .iter()
            .filter(|s| s.track.id() != from.track.id())
            .collect();
        let count = |direction: Direction| {
            others
                .iter()
                .filter(|s| direction.fits(overall(from), overall(s)))
                .count()
        };
        let keyed = |fit: KeyFit| {
            others
                .iter()
                .filter(|s| KeyFit::between(from.camelot.as_deref(), s.camelot.as_deref()) == fit)
                .count()
        };
        println!(
            "| {} | {:.0} | {} | {} | {} | {} | {} | {} |",
            from.track.display_title(),
            overall(from),
            from.camelot.as_deref().unwrap_or("?"),
            count(Direction::Similar),
            count(Direction::MoreIntense),
            count(Direction::Calmer),
            keyed(KeyFit::Same),
            keyed(KeyFit::Blends),
        );
    }
    Ok(())
}

fn overall(song: &ListedTrack) -> f32 {
    song.intensity
        .expect("filtered to measured songs")
        .overall()
}
