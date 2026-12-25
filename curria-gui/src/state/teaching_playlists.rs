//! Adding and removing playlists that teach a tag, one at a time. What will
//! happen to songs the tag already has is said before it is done.

use curria::{HomePlaylistEntry, TrainingPlaylist};

use super::counts::songs;
use crate::workers::RequestId;

/// What the user is doing to the playlists that teach.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TeacherChange {
    #[default]
    None,
    Adding(NewTeacher),
    /// About to stop a playlist teaching this tag.
    Removing(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewTeacher {
    pub playlist: Option<HomePlaylistEntry>,
    /// `None` for a new tag named after the playlist.
    pub tag: Option<String>,
    /// Songs that have the tag and are not in the playlist, once the user has
    /// to say what becomes of them.
    pub outside: Option<usize>,
    request: Option<RequestId>,
}

impl NewTeacher {
    pub fn sent(&mut self, request: RequestId) {
        self.request = Some(request);
    }

    pub fn owns(&self, request: RequestId) -> bool {
        self.request == Some(request)
    }

    pub fn is_being_added(&self) -> bool {
        self.request.is_some()
    }

    pub fn can_be_added(&self) -> bool {
        self.playlist.is_some() && !self.is_being_added()
    }

    pub fn needs_decision(&mut self, tag: String, outside: usize) {
        self.request = None;
        self.tag = Some(tag);
        self.outside = Some(outside);
    }

    /// It was refused, so the user can choose differently.
    pub fn failed(&mut self) {
        self.request = None;
    }
}

/// A playlist that teaches a tag, as the screen lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teacher {
    pub tag: String,
    /// `None` when the playlist is gone from the home, or cannot be read.
    pub playlist: Option<HomePlaylistEntry>,
    pub is_gone: bool,
    /// Songs in the playlist at the last read.
    pub songs: usize,
    /// Songs that joined it at the last read.
    pub joined: usize,
}

impl Teacher {
    pub fn of(training: &TrainingPlaylist, playlist: Option<&HomePlaylistEntry>) -> Self {
        Self {
            tag: training.label.clone(),
            playlist: playlist.cloned(),
            is_gone: training.orphaned,
            songs: training.songs,
            joined: training.joined,
        }
    }

    pub fn name(&self) -> &str {
        match &self.playlist {
            Some(playlist) => &playlist.path,
            None if self.is_gone => "A playlist that is gone",
            None => "A playlist that cannot be read now",
        }
    }

    pub fn what_removing_does(&self) -> String {
        let tag = &self.tag;
        if self.is_gone {
            return format!("Its songs already lost {tag} when the playlist went.");
        }
        match &self.playlist {
            Some(playlist) => format!(
                "The {} in it will no longer be tagged {tag}. The playlist itself does not change.",
                songs(playlist.members)
            ),
            None => format!("The songs in it will no longer be tagged {tag}."),
        }
    }
}
