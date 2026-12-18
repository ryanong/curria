//! An NML file split around its `PLAYLISTS` subtree: the bytes before and
//! after it are kept as they are, so a write cannot disturb tracks, cues or
//! grids.

use anyhow::{Context, Result};

use crate::catalog::home::traktor::nml::{Element, find_element};

pub struct PlaylistsSplice<'a> {
    before: &'a [u8],
    pub playlists: Element,
    after: &'a [u8],
}

impl<'a> PlaylistsSplice<'a> {
    pub fn parse(src: &'a [u8]) -> Result<Self> {
        let (span, playlists) =
            find_element(src, "PLAYLISTS")?.context("The collection has no PLAYLISTS section")?;
        Ok(Self {
            before: &src[..span.start],
            playlists,
            after: &src[span.end..],
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.before.to_vec();
        self.playlists.write_to(&mut out);
        out.extend_from_slice(self.after);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &[u8] = include_bytes!("../../../../tests/fixtures/traktor/collection.nml");

    #[test]
    fn an_unchanged_splice_is_byte_identical() {
        let splice = PlaylistsSplice::parse(FIXTURE).unwrap();

        assert_eq!(splice.to_bytes(), FIXTURE);
    }
}
