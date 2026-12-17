//! Changes to the user's music library that wait for a yes.

use std::collections::HashSet;

use curria::{ApprovalReport, ChangeId, HomeChange, WaitingChange, WrittenChange};

use super::Notice;
use super::counts::{counted, songs};
use crate::workers::RequestId;

/// The waiting changes, and which of them the user has ticked.
#[derive(Default)]
pub struct Approvals {
    request: Option<RequestId>,
    changes: Vec<WaitingChange>,
    blocked_by: Option<String>,
    /// Changes whose tick the user moved from where it starts.
    flipped: HashSet<ChangeId>,
}

impl Approvals {
    pub fn awaiting(&mut self, request: RequestId) {
        self.request = Some(request);
    }

    pub fn receive(
        &mut self,
        request: RequestId,
        changes: Vec<WaitingChange>,
        blocked_by: Option<String>,
    ) {
        if self.request == Some(request) {
            self.changes = changes;
            self.blocked_by = blocked_by;
        }
    }

    pub fn changes(&self) -> &[WaitingChange] {
        &self.changes
    }

    /// What the user has to do before anything can be written.
    pub fn blocked_by(&self) -> Option<&str> {
        self.blocked_by.as_deref()
    }

    /// Changes start ticked, except one that is partly written: approving that
    /// again may repeat what is already there.
    pub fn is_ticked(&self, change: &WaitingChange) -> bool {
        change.partly_written == self.flipped.contains(&change.id)
    }

    pub fn flip(&mut self, change: ChangeId) {
        if !self.flipped.remove(&change) {
            self.flipped.insert(change);
        }
    }

    pub fn ticked(&self) -> Vec<ChangeId> {
        self.changes
            .iter()
            .filter(|change| self.is_ticked(change))
            .map(|change| change.id)
            .collect()
    }

    /// The ticks have been acted on, so what is left starts afresh.
    pub fn acted_on(&mut self) {
        self.flipped.clear();
    }
}

pub fn describe_change(change: &HomeChange) -> String {
    match change {
        HomeChange::CreatePlaylist { name, songs } if songs.is_empty() => {
            format!("Create an empty playlist called {name}")
        }
        HomeChange::CreatePlaylist { name, songs: held } => {
            format!("Create a playlist called {name} with {}", songs(held.len()))
        }
        HomeChange::AddToPlaylist {
            name, songs: added, ..
        } => format!("Add {} to {name}", songs(added.len())),
    }
}

/// What the user is told once the changes they approved were tried.
pub fn describe_approval(report: &ApprovalReport) -> Vec<Notice> {
    let mut notices: Vec<_> = report
        .written
        .iter()
        .map(|written| Notice::Info(describe_written(written)))
        .collect();
    if let Some(backup) = report
        .backup
        .as_ref()
        .filter(|_| !report.written.is_empty())
    {
        notices.push(Notice::Info(format!(
            "Your music library was copied to {} first",
            backup.display()
        )));
    }
    if !report.kept.is_empty() {
        notices.push(Notice::Error(format!(
            "{} could not be made. The list says why.",
            counted(report.kept.len(), "change")
        )));
    }
    notices
}

fn describe_written(written: &WrittenChange) -> String {
    let done = match &written.change {
        HomeChange::CreatePlaylist { name, .. } => format!("Created the playlist {name}"),
        HomeChange::AddToPlaylist { name, songs, .. } => format!(
            "Added {} to {name}",
            super::songs(songs.len() - written.left_out.len())
        ),
    };
    if written.left_out.is_empty() {
        return done;
    }
    format!(
        "{done}. Left out, because your music library does not have them: {}",
        written.left_out.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use curria::HomePlaylistId;
    use curria::catalog::TrackId;

    fn change(id: i64, partly_written: bool) -> WaitingChange {
        WaitingChange {
            id: ChangeId(id),
            change: HomeChange::CreatePlaylist {
                name: "Friday".into(),
                songs: vec![TrackId(1), TrackId(2)],
            },
            problem: None,
            partly_written,
        }
    }

    fn approvals_of(changes: Vec<WaitingChange>) -> Approvals {
        let mut approvals = Approvals::default();
        approvals.awaiting(RequestId(1));
        approvals.receive(RequestId(1), changes, None);
        approvals
    }

    #[test]
    fn every_change_starts_ticked_but_one_partly_written() {
        let approvals = approvals_of(vec![change(1, false), change(2, true)]);

        assert_eq!(approvals.ticked(), [ChangeId(1)]);
    }

    #[test]
    fn the_user_chooses_which_changes_to_approve() {
        let mut approvals = approvals_of(vec![change(1, false), change(2, true)]);

        approvals.flip(ChangeId(1));
        approvals.flip(ChangeId(2));

        assert_eq!(approvals.ticked(), [ChangeId(2)]);
    }

    #[test]
    fn a_change_is_described_as_what_the_user_asked_for() {
        let add = HomeChange::AddToPlaylist {
            playlist: HomePlaylistId("1".into()),
            name: "Friday".into(),
            songs: vec![TrackId(1)],
        };

        assert_eq!(
            describe_change(&change(1, false).change),
            "Create a playlist called Friday with 2 songs"
        );
        assert_eq!(describe_change(&add), "Add 1 song to Friday");
    }

    #[test]
    fn songs_that_were_left_out_are_named() {
        let report = ApprovalReport {
            written: vec![WrittenChange {
                change: change(1, false).change,
                left_out: vec!["Aurora".into()],
            }],
            ..ApprovalReport::default()
        };

        assert_eq!(
            describe_approval(&report),
            [Notice::Info(
                "Created the playlist Friday. Left out, because your music library does not \
                 have them: Aurora"
                    .into()
            )]
        );
    }
}
