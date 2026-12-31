//! The songs a phrase can be compared with: those in the library that curria
//! has listened to.

use std::collections::HashSet;

use anyhow::Result;

use crate::catalog::{CatalogRepository, TrackId};
use crate::embedding::repository::EmbeddingRepository;
use crate::infra::db::Db;

/// A song with its mean embedding.
pub type HeardSong = (TrackId, Vec<f32>);

/// Every heard song in the library, hidden ones too.
pub fn in_library(db: &Db) -> Result<Vec<HeardSong>> {
    let present: HashSet<TrackId> = CatalogRepository::new(db.conn())
        .tracks()?
        .iter()
        .map(|track| track.id())
        .collect();
    among(db, &present)
}

/// The heard songs the user has not hidden.
pub fn shown(db: &Db) -> Result<Vec<HeardSong>> {
    among(db, &CatalogRepository::new(db.conn()).shown_ids()?)
}

fn among(db: &Db, songs: &HashSet<TrackId>) -> Result<Vec<HeardSong>> {
    let mut heard = EmbeddingRepository::new(db.conn()).all_mean_embeddings()?;
    heard.retain(|(track_id, _)| songs.contains(track_id));
    Ok(heard)
}
