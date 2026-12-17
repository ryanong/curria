//! What the user is told once a tag has been taught.

use super::{Answer, TagDraft};

pub fn songs(count: usize) -> String {
    if count == 1 {
        "1 song".into()
    } else {
        format!("{count} songs")
    }
}

impl TagDraft {
    pub fn answers_in_words(&self) -> String {
        format!(
            "{} yes, {} partly, {} no",
            self.count(Answer::Yes),
            self.count(Answer::Partly),
            self.count(Answer::No)
        )
    }

    /// A tag taught from an empty playlist has no songs until the playlist has.
    pub fn created_headline(&self) -> String {
        if self.waits_for_playlist() {
            format!("{} is waiting for songs", self.tag())
        } else {
            format!("{} is ready to use", self.tag())
        }
    }

    pub fn created_result(&self) -> String {
        match self.playlist() {
            Some(playlist) if playlist.members == 0 => format!(
                "{} is empty. Add songs to it in your DJ app, then run Sync in Sources, and \
                 Curria learns the tag from them.",
                playlist.path
            ),
            Some(playlist) => format!(
                "Curria learns it from the {} in {}, and keeps up as you change the playlist.",
                songs(playlist.members),
                playlist.path
            ),
            None => format!(
                "You answered {}. You can search for it and add it to any song now.",
                self.answers_in_words()
            ),
        }
    }

    pub fn what_comes_next(&self, examples_needed: usize) -> String {
        let yes = self.count(Answer::Yes);
        let examples = yes.max(self.playlist().map_or(0, |playlist| playlist.members));
        if examples >= examples_needed {
            return "Curria has enough songs to check how well it knows this tag. The result \
                    will be with your tags."
                .into();
        }
        let caution = format!(
            "Curria needs about {examples_needed} songs before it can check how well it knows a \
             tag, so treat early suggestions as guesses."
        );
        match self.playlist() {
            Some(_) => caution,
            None => format!("{} answered Yes so far. {caution}", songs(yes)),
        }
    }

    fn waits_for_playlist(&self) -> bool {
        let is_empty = self
            .playlist()
            .is_some_and(|playlist| playlist.members == 0);
        is_empty && self.count(Answer::Yes) + self.count(Answer::Partly) == 0
    }
}

#[cfg(test)]
mod tests {
    use curria::{HomePlaylistEntry, HomePlaylistId, PlaylistKind};

    use super::*;

    fn taught_from_playlist_of(members: usize) -> TagDraft {
        let mut draft = TagDraft::new();
        draft.name("SUNRISE", &[]);
        draft.choose_playlist(HomePlaylistEntry {
            id: HomePlaylistId("sunrise".into()),
            path: "Morning".into(),
            kind: PlaylistKind::Playlist,
            members,
            training_label: None,
        });
        draft
    }

    #[test]
    fn an_empty_playlist_leaves_the_tag_waiting_for_songs() {
        let draft = taught_from_playlist_of(0);

        assert_eq!(draft.created_headline(), "SUNRISE is waiting for songs");
        assert!(draft.created_result().starts_with("Morning is empty."));
    }

    #[test]
    fn a_playlist_with_songs_makes_the_tag_ready_to_use() {
        let draft = taught_from_playlist_of(60);

        assert_eq!(draft.created_headline(), "SUNRISE is ready to use");
        assert_eq!(
            draft.created_result(),
            "Curria learns it from the 60 songs in Morning, and keeps up as you change the \
             playlist."
        );
    }
}
