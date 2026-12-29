use curria::catalog::TrackId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    No,
    Partly,
    Yes,
}

impl Answer {
    pub fn fit(self) -> u8 {
        match self {
            Self::No => 1,
            Self::Partly => 3,
            Self::Yes => 5,
        }
    }

    /// What switching a sound tag on or off for a song says about it.
    pub fn of_switch(is_on: bool) -> Self {
        if is_on { Self::Yes } else { Self::No }
    }

    /// The answer a press moves on to: no, yes, partly, and no again.
    pub fn next(self) -> Self {
        match self {
            Self::No => Self::Yes,
            Self::Yes => Self::Partly,
            Self::Partly => Self::No,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undoable {
    pub track: TrackId,
    pub tag: String,
}

/// capitals, and keeps the spelling it was created with. Nothing is added when
pub fn tag_to_add(existing: &[String], song_tags: &[String], typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    let same = |name: &&String| name.eq_ignore_ascii_case(typed);
    if song_tags.iter().any(|name| same(&name)) {
        return None;
    }
    Some(
        existing
            .iter()
            .find(same)
            .cloned()
            .unwrap_or_else(|| typed.to_string()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn no_is_saved_as_a_fit_of_1() {
        assert_eq!(Answer::No.fit(), 1);
    }

    #[test]
    fn partly_is_saved_as_a_fit_of_3() {
        assert_eq!(Answer::Partly.fit(), 3);
    }

    #[test]
    fn yes_is_saved_as_a_fit_of_5() {
        assert_eq!(Answer::Yes.fit(), 5);
    }

    #[test]
    fn a_new_tag_keeps_the_users_spelling() {
        assert_eq!(
            tag_to_add(&names(&["STILL"]), &[], "Lyrical"),
            Some("Lyrical".into())
        );
    }

    #[test]
    fn the_same_tag_in_other_capitals_is_the_existing_tag() {
        assert_eq!(
            tag_to_add(&names(&["STILL"]), &[], "still"),
            Some("STILL".into())
        );
    }

    #[test]
    fn the_same_tag_in_other_capitals_is_not_added_twice() {
        assert_eq!(
            tag_to_add(&names(&["STILL"]), &names(&["STILL"]), "Still"),
            None
        );
    }

    #[test]
    fn a_blank_tag_is_not_added() {
        assert_eq!(tag_to_add(&[], &[], "   "), None);
    }
}
