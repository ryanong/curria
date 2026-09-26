use anyhow::{Result, bail};
use std::path::Path;

use crate::catalog::import::{
    parse_itunes_xml, parse_rekordbox_xml, parse_traktor_nml, scan_directory_id3,
};
use crate::store::Store;

/// Run the import command.
pub fn run(
    store: &Store,
    rekordbox: Option<&Path>,
    traktor: Option<&Path>,
    itunes: Option<&Path>,
    scan: Option<&Path>,
) -> Result<()> {
    let tracks = if let Some(path) = rekordbox {
        eprintln!("Importing from Rekordbox XML: {}", path.display());
        parse_rekordbox_xml(path)?
    } else if let Some(path) = traktor {
        eprintln!("Importing from Traktor NML: {}", path.display());
        parse_traktor_nml(path)?
    } else if let Some(path) = itunes {
        eprintln!("Importing from iTunes XML: {}", path.display());
        parse_itunes_xml(path)?
    } else if let Some(path) = scan {
        eprintln!("Scanning directory for ID3 tags: {}", path.display());
        scan_directory_id3(path)?
    } else {
        bail!("No import source specified. Use --rekordbox, --traktor, --itunes, or --scan.");
    };

    eprintln!("Found {} tracks to import", tracks.len());

    let mut imported = 0;
    for track in &tracks {
        store.upsert_track(track)?;
        imported += 1;
    }

    println!("Import complete: {imported} tracks imported/updated");

    Ok(())
}
