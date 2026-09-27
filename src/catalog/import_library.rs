//! Import tracks from a DJ library export or a directory of tagged files.

use anyhow::Result;
use std::path::PathBuf;

use crate::catalog::CatalogRepository;
use crate::catalog::import::{
    ParsedLibrary, parse_itunes_xml, parse_rekordbox_xml, parse_traktor_nml, scan_directory_id3,
};
use crate::infra::db::Db;

/// Where tracks are imported from.
#[derive(Debug, Clone)]
pub enum ImportSource {
    Rekordbox(PathBuf),
    Traktor(PathBuf),
    Itunes(PathBuf),
    /// A directory scanned for audio files, reading their ID3 tags.
    Scan(PathBuf),
}

/// What an import did.
#[derive(Debug)]
pub struct ImportReport {
    /// Tracks the source described.
    pub found: usize,
    /// Tracks inserted or updated.
    pub imported: usize,
    /// Parse problems the source had; the tracks around them still imported.
    pub warnings: Vec<String>,
}

pub struct ImportLibrary<'a> {
    db: &'a Db,
}

impl<'a> ImportLibrary<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    pub fn run(&self, source: &ImportSource) -> Result<ImportReport> {
        let ParsedLibrary { tracks, warnings } = match source {
            ImportSource::Rekordbox(path) => parse_rekordbox_xml(path)?,
            ImportSource::Traktor(path) => parse_traktor_nml(path)?,
            ImportSource::Itunes(path) => parse_itunes_xml(path)?,
            ImportSource::Scan(path) => scan_directory_id3(path)?,
        };

        let catalog = CatalogRepository::new(self.db.conn());
        for track in &tracks {
            catalog.upsert_track(track)?;
        }

        Ok(ImportReport {
            found: tracks.len(),
            imported: tracks.len(),
            warnings,
        })
    }
}
