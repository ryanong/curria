use crate::look::{Rgb, tag_colour};

#[derive(Default)]
pub struct TagColours {
    in_creation_order: Vec<String>,
}

impl TagColours {
    pub fn know(&mut self, tags_in_creation_order: Vec<String>) {
        self.in_creation_order = tags_in_creation_order;
    }

    pub fn of(&self, tag: &str) -> Rgb {
        let created_nth = self
            .in_creation_order
            .iter()
            .position(|known| known.eq_ignore_ascii_case(tag))
            .unwrap_or(self.in_creation_order.len());
        tag_colour(created_nth)
    }

    pub fn names(&self) -> &[String] {
        &self.in_creation_order
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_keeps_its_colour_when_later_tags_appear() {
        let mut colours = TagColours::default();
        colours.know(vec!["STILL".into()]);
        let before = colours.of("STILL");

        colours.know(vec!["STILL".into(), "FLOWING".into()]);

        assert_eq!(colours.of("STILL"), before);
    }

    #[test]
    fn tags_created_one_after_another_have_different_colours() {
        let mut colours = TagColours::default();
        colours.know(vec!["STILL".into(), "FLOWING".into()]);

        assert_ne!(colours.of("STILL"), colours.of("FLOWING"));
    }
}
