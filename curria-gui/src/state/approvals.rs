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

    /// Rows the write action will write.
    pub fn ticked_rows(&self) -> usize {
        let ticked = self.ticked();
        self.rows()
            .iter()
            .filter(|row| row.changes.iter().all(|id| ticked.contains(id)))
            .count()
    }

    /// The waiting changes as the user sees them: one row per playlist
    /// change, one row for every genre change together, and one for every
    /// BPM change of each kind together.
    pub fn rows(&self) -> Vec<ChangeRow> {
        let (genres, others): (Vec<_>, Vec<_>) = self
            .changes
            .iter()
            .partition(|change| matches!(change.change, HomeChange::SetGenre { .. }));
        let (bpms, others): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|change| matches!(change.change, HomeChange::SetBpm { .. }));
        let mut rows: Vec<_> = others.into_iter().map(ChangeRow::single).collect();
        if !genres.is_empty() {
            rows.push(ChangeRow::grouped(&genres, "Genre field"));
        }
        for kind in BpmChange::ALL {
            let of_kind: Vec<_> = bpms
                .iter()
                .copied()
                .filter(|change| BpmChange::of(&change.change) == Some(kind))
                .collect();
            if !of_kind.is_empty() {
                rows.push(ChangeRow::grouped(&of_kind, kind.field()));
            }
        }
        rows
    }

    /// The ticks have been acted on, so what is left starts afresh.
    pub fn acted_on(&mut self) {
        self.flipped.clear();
    }
}

/// What a BPM change does, which the user approves apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BpmChange {
    Sure,
    Estimate,
    /// Replaces a BPM curria wrote.
    Correction,
}

impl BpmChange {
    const ALL: [Self; 3] = [Self::Sure, Self::Correction, Self::Estimate];

    fn of(change: &HomeChange) -> Option<Self> {
        match change {
            HomeChange::SetBpm {
                replaces: Some(_), ..
            } => Some(Self::Correction),
            HomeChange::SetBpm {
                is_estimate: true, ..
            } => Some(Self::Estimate),
            HomeChange::SetBpm { .. } => Some(Self::Sure),
            _ => None,
        }
    }

    fn field(self) -> &'static str {
        match self {
            Self::Sure => "BPM",
            Self::Estimate => "Estimated BPM",
            Self::Correction => "Corrected BPM",
        }
    }
}

/// One row of waiting changes, skipped or written together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeRow {
    pub changes: Vec<ChangeId>,
    pub words: String,
    pub detail: Option<String>,
    pub problem: Option<String>,
    pub partly_written: bool,
}

/// Songs named in a genre row before the rest are counted.
const GENRE_SONGS_NAMED: usize = 3;

impl ChangeRow {
    fn single(change: &WaitingChange) -> Self {
        Self {
            changes: vec![change.id],
            words: describe_change(&change.change),
            detail: None,
            problem: change.problem.clone(),
            partly_written: change.partly_written,
        }
    }

    /// Song changes of one kind, as `{field} on N songs`.
    fn grouped(changes: &[&WaitingChange], field: &str) -> Self {
        let titles: Vec<&str> = changes
            .iter()
            .filter_map(|change| match &change.change {
                HomeChange::SetGenre { title, .. } | HomeChange::SetBpm { title, .. } => {
                    Some(title.as_str())
                }
                _ => None,
            })
            .collect();
        Self {
            changes: changes.iter().map(|change| change.id).collect(),
            words: format!("{field} on {}", songs(changes.len())),
            detail: Some(name_some(&titles)),
            problem: changes.iter().find_map(|change| change.problem.clone()),
            partly_written: false,
        }
    }
}

fn name_some(titles: &[&str]) -> String {
    let named = titles[..titles.len().min(GENRE_SONGS_NAMED)].join(", ");
    let rest = titles.len().saturating_sub(GENRE_SONGS_NAMED);
    if rest == 0 {
        return named;
    }
    format!("{named} and {rest} more")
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
        HomeChange::SetGenre { title, genre, .. } if genre.is_empty() => {
            format!("Clear the genre of {title}")
        }
        HomeChange::SetGenre { title, genre, .. } => {
            format!("Set the genre of {title} to {genre}")
        }
        HomeChange::SetBpm {
            title,
            bpm,
            replaces: Some(wrote),
            ..
        } => format!("Change {title} from {wrote} to {bpm} BPM"),
        HomeChange::SetBpm {
            title,
            bpm,
            is_estimate: true,
            ..
        } => format!("Give {title} an estimated {bpm} BPM"),
        HomeChange::SetBpm { title, bpm, .. } => format!("Give {title} {bpm} BPM"),
    }
}

/// What the user is told once the changes they approved were tried.
pub fn describe_approval(report: &ApprovalReport) -> Vec<Notice> {
    let (bpms, others): (Vec<_>, Vec<_>) = report
        .written
        .iter()
        .partition(|written| matches!(written.change, HomeChange::SetBpm { .. }));
    let mut notices: Vec<_> = others
        .into_iter()
        .map(|written| Notice::Info(describe_written(written)))
        .collect();
    if !bpms.is_empty() {
        notices.push(Notice::Info(format!("Gave {} a BPM", songs(bpms.len()))));
    }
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
        HomeChange::SetGenre { title, .. } => format!("Set the genre of {title}"),
        HomeChange::SetBpm { title, bpm, .. } => format!("Gave {title} {bpm} BPM"),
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

    fn genre(id: i64, title: &str) -> WaitingChange {
        WaitingChange {
            id: ChangeId(id),
            change: HomeChange::SetGenre {
                song: TrackId(id),
                title: title.into(),
                genre: "Tribal".into(),
            },
            problem: None,
            partly_written: false,
        }
    }

    #[test]
    fn genre_changes_share_one_row_after_the_playlists() {
        let approvals = approvals_of(vec![
            genre(1, "Ke Ahi"),
            change(2, false),
            genre(3, "Odo"),
            genre(4, "Mirage"),
            genre(5, "Lamma"),
        ]);

        let rows = approvals.rows();

        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[1].changes,
            [ChangeId(1), ChangeId(3), ChangeId(4), ChangeId(5)]
        );
        assert_eq!(rows[1].words, "Genre field on 4 songs");
        assert_eq!(
            rows[1].detail.as_deref(),
            Some("Ke Ahi, Odo, Mirage and 1 more")
        );
    }

    fn bpm(id: i64, title: &str, is_estimate: bool, replaces: Option<u32>) -> WaitingChange {
        WaitingChange {
            id: ChangeId(id),
            change: HomeChange::SetBpm {
                song: TrackId(id),
                title: title.into(),
                bpm: 63,
                is_estimate,
                replaces,
            },
            problem: None,
            partly_written: false,
        }
    }

    #[test]
    fn sure_corrected_and_estimated_bpms_have_a_row_each() {
        let approvals = approvals_of(vec![
            bpm(1, "Ke Ahi", true, None),
            bpm(2, "Odo", false, None),
            bpm(3, "Mirage", false, Some(126)),
            bpm(4, "Lamma", true, None),
        ]);

        let rows: Vec<_> = approvals
            .rows()
            .into_iter()
            .map(|row| (row.words, row.detail.unwrap()))
            .collect();

        assert_eq!(
            rows,
            [
                ("BPM on 1 song".to_string(), "Odo".to_string()),
                ("Corrected BPM on 1 song".into(), "Mirage".into()),
                ("Estimated BPM on 2 songs".into(), "Ke Ahi, Lamma".into()),
            ]
        );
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
