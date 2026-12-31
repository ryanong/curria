//! Which names a sound tag cannot have. Write-back owns every genre token that
//! names a tag, so a sound tag named like a genre the user typed would take
//! that genre out of the files of songs below its line.

use std::collections::HashSet;

use anyhow::Result;
use rusqlite::Connection;
use thiserror::Error;

use crate::catalog::genre_write_queue::GenreWriteQueue;
use crate::catalog::tag_names::TagNames;
use crate::catalog::{CatalogRepository, LabelRepository, TrackId, genre_tokens};

/// Why a sound tag cannot have a name.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UnusableName {
    #[error("The name \"{0}\" is taken by a personal tag. Describe the sound in other words.")]
    PersonalTag(String),
    #[error(
        "Songs in your library already have the genre \"{0}\". Describe the sound in other words."
    )]
    Genre(String),
    #[error("Describe the sound without commas, semicolons or slashes.")]
    Separator,
}

/// Why a sound tag cannot be called `name`, or `None` when it can.
pub fn why_unusable(conn: &Connection, name: &str) -> Result<Option<UnusableName>> {
    if genre_tokens::has_separator(name) {
        return Ok(Some(UnusableName::Separator));
    }
    let personal = LabelRepository::new(conn).labels_in_creation_order()?;
    if let Some(tag) = personal
        .into_iter()
        .find(|tag| genre_tokens::same(tag, name))
    {
        return Ok(Some(UnusableName::PersonalTag(tag)));
    }
    Ok(genre_named(conn, name)?.map(UnusableName::Genre))
}

/// The genre `name` as a song in the library spells it.
fn genre_named(conn: &Connection, name: &str) -> Result<Option<String>> {
    let leaving = songs_losing(conn, name)?;
    Ok(CatalogRepository::new(conn)
        .tracks()?
        .into_iter()
        .filter(|track| !leaving.contains(&track.id()))
        .filter_map(|track| track.tags.genre)
        .flat_map(|genre| genre_tokens::split(&genre))
        .find(|token| genre_tokens::same(token, name)))
}

/// Songs whose files are about to lose `name`, as it named a tag removed since.
fn songs_losing(conn: &Connection, name: &str) -> Result<HashSet<TrackId>> {
    let retired = TagNames::new(conn).retired()?;
    if !retired.iter().any(|tag| genre_tokens::same(tag, name)) {
        return Ok(HashSet::new());
    }
    Ok(GenreWriteQueue::new(conn).all()?.into_iter().collect())
}
