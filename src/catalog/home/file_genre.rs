//! Writing the genre tag of an audio file, and nothing else. The tag is
//! saved into a copy beside the file, which then replaces it, so a failed
//! write never leaves a half-written file.

use anyhow::{Context, Result, anyhow};
use lofty::config::WriteOptions;
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::{Accessor, Tag, TagExt};
use std::path::{Path, PathBuf};

pub use super::file_tags::read_file_genre;

/// Make `genre` the genre tag of the file at `path`. An empty genre removes
/// the tag's genre.
pub fn write_file_genre(path: &Path, genre: &str) -> Result<()> {
    let copy = copy_beside(path)?;
    let written = write_genre_into(&copy, genre).and_then(|()| {
        std::fs::rename(&copy, path)
            .with_context(|| format!("Failed to replace {}", path.display()))
    });
    if written.is_err() {
        let _ = std::fs::remove_file(&copy);
    }
    written
}

fn copy_beside(path: &Path) -> Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or_else(|| anyhow!("{} is not a file", path.display()))?;
    let copy = path.with_file_name(format!(".{}.curria-genre", name.to_string_lossy()));
    std::fs::copy(path, &copy).with_context(|| format!("Failed to copy {}", path.display()))?;
    Ok(copy)
}

fn write_genre_into(path: &Path, genre: &str) -> Result<()> {
    // The copy has no audio extension, so its type is told from its content.
    let failed = || format!("Failed to read the tags of {}", path.display());
    let probe = Probe::open(path).with_context(failed)?;
    let probe = probe.guess_file_type().with_context(failed)?;
    let mut tagged = probe.read().with_context(failed)?;
    // Write into the tag the file already uses, as the tags reader does.
    let tag_type = match tagged.primary_tag().or_else(|| tagged.first_tag()) {
        Some(tag) => tag.tag_type(),
        None => {
            tagged.insert_tag(Tag::new(tagged.primary_tag_type()));
            tagged.primary_tag_type()
        }
    };
    let tag = tagged.tag_mut(tag_type).expect("the file has this tag");
    if genre.is_empty() {
        tag.remove_genre();
    } else {
        tag.set_genre(genre.to_string());
    }
    tag.save_to_path(path, WriteOptions::default())
        .with_context(|| format!("Failed to write the genre of {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::load_audio;

    fn copy_of(fixture: &str) -> PathBuf {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/audio")
            .join(fixture);
        let unique = uuid::Uuid::new_v4();
        let dir = std::env::temp_dir().join(format!("curria-genre-{unique}"));
        std::fs::create_dir_all(&dir).unwrap();
        let copy = dir.join(fixture);
        std::fs::copy(source, &copy).unwrap();
        copy
    }

    fn title_and_artist(path: &Path) -> (Option<String>, Option<String>) {
        let tagged = lofty::read_from_path(path).unwrap();
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
        (
            tag.and_then(|t| t.title().map(|v| v.to_string())),
            tag.and_then(|t| t.artist().map(|v| v.to_string())),
        )
    }

    fn assert_round_trip(fixture: &str) {
        let file = copy_of(fixture);
        let (audio, others) = (load_audio(&file).unwrap(), title_and_artist(&file));

        write_file_genre(&file, "Deep House; FLOWING").unwrap();

        assert_eq!(
            read_file_genre(&file).as_deref(),
            Some("Deep House; FLOWING"),
            "{fixture}"
        );
        assert_eq!(title_and_artist(&file), others, "{fixture}");
        assert_eq!(load_audio(&file).unwrap(), audio, "{fixture}");
        assert_eq!(
            std::fs::read_dir(file.parent().unwrap()).unwrap().count(),
            1
        );
    }

    #[test]
    fn writing_genre_keeps_other_tags_and_audio_in_mp3() {
        assert_round_trip("tone.mp3");
    }

    #[test]
    fn writing_genre_keeps_other_tags_and_audio_in_m4a() {
        assert_round_trip("tone.m4a");
    }

    #[test]
    fn writing_genre_keeps_other_tags_and_audio_in_flac() {
        assert_round_trip("tone.flac");
    }

    #[test]
    fn writing_genre_keeps_other_tags_and_audio_in_aiff() {
        assert_round_trip("tone.aiff");
    }

    #[test]
    fn writing_genre_keeps_other_tags_and_audio_in_wav() {
        assert_round_trip("tone.wav");
    }

    #[test]
    fn an_empty_genre_removes_it() {
        let file = copy_of("tone.mp3");
        write_file_genre(&file, "House").unwrap();

        write_file_genre(&file, "").unwrap();

        assert_eq!(read_file_genre(&file), None);
    }

    #[test]
    fn a_missing_file_is_an_error_and_leaves_nothing_behind() {
        let file = copy_of("tone.mp3");
        std::fs::remove_file(&file).unwrap();

        assert!(write_file_genre(&file, "House").is_err());
        assert_eq!(
            std::fs::read_dir(file.parent().unwrap()).unwrap().count(),
            0
        );
    }

    /// Give `path` the atoms an iTunes Store purchase carries.
    fn mark_as_purchased(path: &Path) {
        use lofty::file::AudioFile;
        use lofty::mp4::{Atom, AtomData, AtomIdent, Mp4File};
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .unwrap();
        let mut mp4 = Mp4File::read_from(&mut file, lofty::config::ParseOptions::new()).unwrap();
        let ilst = mp4.ilst_mut().unwrap();
        for (fourcc, value) in [(*b"apID", "buyer@example.com"), (*b"ownr", "A Buyer")] {
            ilst.insert(Atom::new(
                AtomIdent::Fourcc(fourcc),
                AtomData::UTF8(value.to_string()),
            ));
        }
        ilst.save_to_path(path, WriteOptions::default()).unwrap();
    }

    fn purchase_atom(path: &Path, fourcc: [u8; 4]) -> Option<String> {
        use lofty::file::AudioFile;
        use lofty::mp4::{AtomData, AtomIdent, Mp4File};
        let mut file = std::fs::File::open(path).unwrap();
        let mp4 = Mp4File::read_from(&mut file, lofty::config::ParseOptions::new()).unwrap();
        let atom = mp4.ilst()?.get(&AtomIdent::Fourcc(fourcc))?;
        match atom.data().next()? {
            AtomData::UTF8(value) => Some(value.clone()),
            _ => None,
        }
    }

    #[test]
    fn a_genre_written_to_a_purchase_keeps_who_bought_it() {
        let file = copy_of("tone.m4a");
        mark_as_purchased(&file);

        write_file_genre(&file, "House; FLOWING").unwrap();

        assert_eq!(
            purchase_atom(&file, *b"apID").as_deref(),
            Some("buyer@example.com")
        );
        assert_eq!(purchase_atom(&file, *b"ownr").as_deref(), Some("A Buyer"));
    }
}
