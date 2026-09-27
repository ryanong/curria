use anyhow::{Result, bail};
use std::path::PathBuf;

use crate::catalog::import_library::ImportSource;
use crate::library::Library;

pub fn run(
    library: &Library,
    rekordbox: Option<PathBuf>,
    traktor: Option<PathBuf>,
    itunes: Option<PathBuf>,
    scan: Option<PathBuf>,
) -> Result<()> {
    let source = if let Some(path) = rekordbox {
        eprintln!("Importing from Rekordbox XML: {}", path.display());
        ImportSource::Rekordbox(path)
    } else if let Some(path) = traktor {
        eprintln!("Importing from Traktor NML: {}", path.display());
        ImportSource::Traktor(path)
    } else if let Some(path) = itunes {
        eprintln!("Importing from iTunes XML: {}", path.display());
        ImportSource::Itunes(path)
    } else if let Some(path) = scan {
        eprintln!("Scanning directory for ID3 tags: {}", path.display());
        ImportSource::Scan(path)
    } else {
        bail!("No import source specified. Use --rekordbox, --traktor, --itunes, or --scan.");
    };

    let report = library.import().run(&source)?;
    for warning in &report.warnings {
        eprintln!("Warning: {warning}");
    }
    eprintln!("Found {} tracks to import", report.found);
    println!("Import complete: {} tracks imported/updated", report.imported);
    Ok(())
}
