//! An NML file split around one subtree, `PLAYLISTS` or `COLLECTION`: the
//! bytes before and after it are kept as they are, so a write cannot disturb
//! anything outside it.

use anyhow::{Context, Result};

use crate::catalog::home::traktor::nml::{Element, find_element};

pub struct Splice<'a> {
    before: &'a [u8],
    pub element: Element,
    after: &'a [u8],
}

impl<'a> Splice<'a> {
    /// Split `src` around the first element called `name`.
    pub fn parse(src: &'a [u8], name: &str) -> Result<Self> {
        let (span, element) = find_element(src, name)?
            .with_context(|| format!("The collection has no {name} section"))?;
        Ok(Self {
            before: &src[..span.start],
            element,
            after: &src[span.end..],
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.before.to_vec();
        self.element.write_to(&mut out);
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
        let splice = Splice::parse(FIXTURE, "PLAYLISTS").unwrap();

        assert_eq!(splice.to_bytes(), FIXTURE);
    }
}
