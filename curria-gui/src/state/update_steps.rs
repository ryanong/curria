//! An update in plain words: what each step has done, is doing, or has left.

use curria::{LibraryStanding, UpdateStep};

use super::counts::{songs, with_thousands};

/// How far the update that is running has got.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Running {
    /// `None` until the first step starts.
    pub step: Option<UpdateStep>,
    /// Completed part of the step, once its size is known.
    pub fraction: Option<f32>,
}

/// How the last update ended, when it did not finish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfinished {
    pub step: Option<UpdateStep>,
    /// `None` when the user stopped it.
    pub failure: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Resting,
    Running,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepRow {
    pub name: &'static str,
    pub detail: String,
    pub state: StepState,
}

pub fn headline(
    standing: &LibraryStanding,
    running: Option<Running>,
    unfinished: Option<&Unfinished>,
) -> String {
    if running.is_some() {
        return "Updating your library".into();
    }
    match unfinished {
        Some(Unfinished { failure: None, .. }) => "The update was stopped".into(),
        Some(Unfinished {
            failure: Some(_), ..
        }) => "The update did not finish".into(),
        None => what_is_new(standing),
    }
}

fn what_is_new(standing: &LibraryStanding) -> String {
    if standing.songs == 0 && standing.home_read_on.is_none() {
        "No songs yet".into()
    } else if standing.waiting > 0 {
        format!("{} to listen to", songs(standing.waiting))
    } else if standing.learning_is_due {
        "New tags to learn from".into()
    } else if standing.suggesting_is_due {
        "New songs to suggest tags for".into()
    } else {
        "Everything is up to date".into()
    }
}

pub fn step_rows(
    standing: &LibraryStanding,
    running: Option<Running>,
    unfinished: Option<&Unfinished>,
) -> Vec<StepRow> {
    UpdateStep::ALL
        .into_iter()
        .filter(|&step| is_shown(step, standing, running, unfinished))
        .map(|step| {
            let state = state_of(step, running, unfinished);
            let detail = match state {
                StepState::Running => progress(running.and_then(|running| running.fraction)),
                StepState::Stopped => format!("stopped, {}", standing_of(step, standing)),
                StepState::Failed => "did not finish".into(),
                StepState::Resting => standing_of(step, standing),
            };
            StepRow {
                name: name_of(step),
                detail,
                state,
            }
        })
        .collect()
}

/// Getting the models is a one-off, shown only until it is done.
fn is_shown(
    step: UpdateStep,
    standing: &LibraryStanding,
    running: Option<Running>,
    unfinished: Option<&Unfinished>,
) -> bool {
    step != UpdateStep::GetModels
        || !standing.models_ready
        || state_of(step, running, unfinished) != StepState::Resting
}

fn state_of(
    step: UpdateStep,
    running: Option<Running>,
    unfinished: Option<&Unfinished>,
) -> StepState {
    if let Some(running) = running {
        return if running.step == Some(step) {
            StepState::Running
        } else {
            StepState::Resting
        };
    }
    match unfinished {
        Some(end) if end.step == Some(step) && end.failure.is_some() => StepState::Failed,
        Some(end) if end.step == Some(step) => StepState::Stopped,
        _ => StepState::Resting,
    }
}

fn name_of(step: UpdateStep) -> &'static str {
    match step {
        UpdateStep::ReadHome => "Read your music library",
        UpdateStep::GetModels => "Get the listening models",
        UpdateStep::Listen => "Listen to new songs",
        UpdateStep::Learn => "Learn from your tags",
        UpdateStep::Suggest => "Suggest tags",
    }
}

fn progress(fraction: Option<f32>) -> String {
    match fraction {
        Some(fraction) => format!("{:.0}% done", fraction * 100.0),
        None => "working…".into(),
    }
}

fn standing_of(step: UpdateStep, standing: &LibraryStanding) -> String {
    match step {
        UpdateStep::ReadHome if standing.home.is_none() => "none chosen".into(),
        UpdateStep::ReadHome => match &standing.home_read_on {
            Some(date) => format!("{}, {}", songs(standing.songs), in_words(date)),
            None => "not read yet".into(),
        },
        UpdateStep::GetModels => "about 1.5 GB to download, once".into(),
        UpdateStep::Listen if standing.waiting > 0 => {
            format!("{} waiting", songs(standing.waiting))
        }
        UpdateStep::Listen => dated("none waiting".into(), standing.listened_on.as_deref()),
        UpdateStep::Learn => learning(standing),
        UpdateStep::Suggest if standing.suggested_on.is_none() => "nothing suggested yet".into(),
        UpdateStep::Suggest => dated(
            format!("{} across your tags", with_thousands(standing.suggestions)),
            standing.suggested_on.as_deref(),
        ),
    }
}

fn learning(standing: &LibraryStanding) -> String {
    if standing.tagged_songs == 0 {
        return "no tagged songs yet".into();
    }
    let tagged = format!(
        "{} tagged song{}",
        with_thousands(standing.tagged_songs),
        if standing.tagged_songs == 1 { "" } else { "s" }
    );
    match (standing.learning_is_due, &standing.learned_on) {
        (_, None) => format!("{tagged}, not learned from yet"),
        (true, Some(date)) => format!("{tagged}, some new since {}", in_words(date)),
        (false, Some(date)) => format!("{tagged}, {}", in_words(date)),
    }
}

fn dated(words: String, date: Option<&str>) -> String {
    match date {
        Some(date) => format!("{words}, {}", in_words(date)),
        None => words,
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// `2026-12-16` as `16 December`.
fn in_words(date: &str) -> String {
    let parts: Vec<usize> = date
        .split('-')
        .filter_map(|part| part.parse().ok())
        .collect();
    match parts[..] {
        [_, month @ 1..=12, day] => format!("{day} {}", MONTHS[month - 1]),
        _ => date.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curria::HomeLocation;

    fn up_to_date() -> LibraryStanding {
        LibraryStanding {
            home: Some(HomeLocation::PlaylistFiles {
                music_dir: "/Music".into(),
                playlist_dir: "/Playlists".into(),
            }),
            home_read_on: Some("2026-12-17".into()),
            songs: 1011,
            listened_on: Some("2026-12-16".into()),
            tagged_songs: 917,
            learned_on: Some("2026-12-16".into()),
            suggestions: 335,
            suggested_on: Some("2026-12-16".into()),
            models_ready: true,
            ..LibraryStanding::default()
        }
    }

    fn details(rows: &[StepRow]) -> Vec<&str> {
        rows.iter().map(|row| row.detail.as_str()).collect()
    }

    #[test]
    fn an_up_to_date_library_says_what_each_step_did_and_when() {
        let standing = up_to_date();

        assert_eq!(headline(&standing, None, None), "Everything is up to date");
        assert_eq!(
            details(&step_rows(&standing, None, None)),
            [
                "1,011 songs, 17 December",
                "none waiting, 16 December",
                "917 tagged songs, 16 December",
                "335 across your tags, 16 December",
            ]
        );
    }

    #[test]
    fn new_songs_are_what_an_update_is_for() {
        let standing = LibraryStanding {
            waiting: 12,
            ..up_to_date()
        };

        assert_eq!(headline(&standing, None, None), "12 songs to listen to");
        assert_eq!(
            step_rows(&standing, None, None)[1].detail,
            "12 songs waiting"
        );
    }

    #[test]
    fn a_running_update_shows_how_far_its_step_has_got() {
        let running = Some(Running {
            step: Some(UpdateStep::Listen),
            fraction: Some(0.375),
        });

        let rows = step_rows(&up_to_date(), running, None);

        assert_eq!(
            headline(&up_to_date(), running, None),
            "Updating your library"
        );
        assert_eq!(rows[1].state, StepState::Running);
        assert_eq!(rows[1].detail, "38% done");
        assert_eq!(rows[2].state, StepState::Resting);
    }

    #[test]
    fn a_stopped_update_shows_where_it_stopped_and_what_is_left() {
        let standing = LibraryStanding {
            waiting: 50,
            ..up_to_date()
        };
        let stopped = Unfinished {
            step: Some(UpdateStep::Listen),
            failure: None,
        };

        let rows = step_rows(&standing, None, Some(&stopped));

        assert_eq!(
            headline(&standing, None, Some(&stopped)),
            "The update was stopped"
        );
        assert_eq!(rows[1].state, StepState::Stopped);
        assert_eq!(rows[1].detail, "stopped, 50 songs waiting");
    }

    #[test]
    fn a_failed_update_shows_which_step_did_not_finish() {
        let failed = Unfinished {
            step: Some(UpdateStep::ReadHome),
            failure: Some("The disk is gone".into()),
        };

        let rows = step_rows(&up_to_date(), None, Some(&failed));

        assert_eq!(
            headline(&up_to_date(), None, Some(&failed)),
            "The update did not finish"
        );
        assert_eq!(rows[0].state, StepState::Failed);
        assert_eq!(rows[0].detail, "did not finish");
        assert_eq!(rows[1].detail, "none waiting, 16 December");
    }

    #[test]
    fn missing_models_show_as_a_step_until_they_are_downloaded() {
        let standing = LibraryStanding {
            models_ready: false,
            ..up_to_date()
        };

        let rows = step_rows(&standing, None, None);

        assert_eq!(rows[1].name, "Get the listening models");
        assert_eq!(rows[1].detail, "about 1.5 GB to download, once");
    }

    #[test]
    fn a_failed_model_download_shows_which_step_did_not_finish() {
        let failed = Unfinished {
            step: Some(UpdateStep::GetModels),
            failure: Some("No internet connection".into()),
        };

        let rows = step_rows(&up_to_date(), None, Some(&failed));

        assert_eq!(rows[1].name, "Get the listening models");
        assert_eq!(rows[1].state, StepState::Failed);
    }

    #[test]
    fn a_library_without_a_home_still_has_its_other_steps() {
        let standing = LibraryStanding {
            home: None,
            home_read_on: None,
            ..up_to_date()
        };

        let rows = step_rows(&standing, None, None);

        assert_eq!(rows[0].detail, "none chosen");
        assert_eq!(rows[1].detail, "none waiting, 16 December");
        assert_eq!(headline(&standing, None, None), "Everything is up to date");
    }
}
