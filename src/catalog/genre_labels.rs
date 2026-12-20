//! Genre tokens that name a tag give the song a confirmed label for it on
//! sync. Ignored tokens give none.

use anyhow::Result;
use rusqlite::Connection;
use std::collections::HashMap;

use crate::catalog::genre_tokens;
use crate::catalog::ignored_genres::IgnoredGenres;
use crate::catalog::repository::Membership;
use crate::catalog::{CatalogRepository, TrackId};

/// Confirm the labels that `genres` name, by track. Returns how many labels
/// were added or raised.
pub fn confirm_genre_labels<'g>(
    conn: &Connection,
    genres: impl IntoIterator<Item = (TrackId, &'g str)>,
) -> Result<usize> {
    let catalog = CatalogRepository::new(conn);
    let ignored = IgnoredGenres::new(conn);
    let tags: HashMap<String, String> = catalog
        .labels_in_creation_order()?
        .into_iter()
        .map(|tag| (genre_tokens::key(&tag), tag))
        .collect();
    let mut confirmed = 0;
    for (track, genre) in genres {
        for token in genre_tokens::split(genre) {
            let Some(tag) = tags.get(&genre_tokens::key(&token)) else {
                continue;
            };
            if ignored.is_ignored(&token)? {
                continue;
            }
            match catalog.hold_membership(track, tag)? {
                Membership::Seeded | Membership::Raised => confirmed += 1,
                Membership::Kept | Membership::Conflict => {}
            }
        }
    }
    Ok(confirmed)
}
