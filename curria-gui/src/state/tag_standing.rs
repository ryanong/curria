//! How well curria knows a tag, in plain words, and what to do next for it.

use curria::modeling::readiness::{ReadinessVerdict, Trend};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TagStatus {
    JustStarted,
    StillLearning,
    Reliable,
}

impl TagStatus {
    pub fn words(self) -> &'static str {
        match self {
            Self::JustStarted => "Just started",
            Self::StillLearning => "Still learning",
            Self::Reliable => "Reliable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextStep {
    /// Find more songs by describing the tag.
    KeepTeaching,
    AnswerSongs,
    ListenToNewFinds,
}

impl NextStep {
    pub fn words(self) -> &'static str {
        match self {
            Self::KeepTeaching => "Keep teaching",
            Self::AnswerSongs => "Answer 10 songs",
            Self::ListenToNewFinds => "Listen to new finds",
        }
    }
}

/// What the readiness checks found for one tag.
#[derive(Debug, Clone, Copy)]
pub struct Evidence<'a> {
    pub verdict: Option<&'a ReadinessVerdict>,
    /// From the last full check that measured the tag.
    pub trend: Option<Trend>,
    pub examples_needed: usize,
}

/// How many songs the user gave a tag.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SongCount {
    pub clear: usize,
    pub partly: usize,
    /// Songs the user said do not have the tag.
    pub no: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagStanding {
    pub tag: String,
    pub songs: SongCount,
    pub status: TagStatus,
    pub explanation: String,
    pub next_step: NextStep,
}

impl TagStanding {
    pub fn of(tag: &str, songs: SongCount, evidence: Evidence) -> Self {
        let (status, explanation, next_step) = judge(tag, songs, evidence);
        Self {
            tag: tag.to_string(),
            songs,
            status,
            explanation,
            next_step,
        }
    }
}

fn judge(tag: &str, songs: SongCount, evidence: Evidence) -> (TagStatus, String, NextStep) {
    let needed = evidence.examples_needed;
    if songs.clear < needed {
        return (
            TagStatus::JustStarted,
            format!("Curria can check itself on this tag from about {needed} songs."),
            NextStep::KeepTeaching,
        );
    }
    // A check made with too few songs says nothing about the tag.
    let Some(verdict) = evidence
        .verdict
        .filter(|verdict| verdict.n_examples >= needed)
    else {
        return (
            TagStatus::StillLearning,
            "Curria has enough songs to check itself on this tag, but has not done so yet.".into(),
            NextStep::AnswerSongs,
        );
    };
    let results = test_results(tag, verdict);
    if verdict.ready {
        return (TagStatus::Reliable, results, NextStep::ListenToNewFinds);
    }
    if evidence.trend == Some(Trend::Plateaued) {
        return (
            TagStatus::StillLearning,
            format!("{results} More songs are not expected to help."),
            NextStep::ListenToNewFinds,
        );
    }
    (
        TagStatus::StillLearning,
        format!("{results} It would learn most from your answers on 10 songs."),
        NextStep::AnswerSongs,
    )
}

fn test_results(tag: &str, verdict: &ReadinessVerdict) -> String {
    format!(
        "In testing it found {:.0}% of your {tag} songs, and {:.0}% of its picks were right.",
        verdict.recall * 100.0,
        verdict.precision * 100.0
    )
}

#[cfg(test)]
mod tests {
    use curria::modeling::readiness::Separability;

    use super::*;

    const NEEDED: usize = 50;

    fn verdict(ready: bool, recall: f64, precision: f64) -> ReadinessVerdict {
        ReadinessVerdict {
            label: "STACATO".into(),
            ready,
            failed_criteria: Vec::new(),
            n_examples: 130,
            n_labeled: 900,
            prevalence_baseline: 0.1,
            recall,
            precision,
            separability: Separability {
                loo_agreement: 0.5,
                centroid_margin: 0.5,
            },
            threshold: 0.5,
            trend: None,
            sufficient_count: None,
        }
    }

    fn standing(
        songs: usize,
        verdict: Option<&ReadinessVerdict>,
        trend: Option<Trend>,
    ) -> TagStanding {
        let songs = SongCount {
            clear: songs,
            ..SongCount::default()
        };
        let evidence = Evidence {
            verdict,
            trend,
            examples_needed: NEEDED,
        };
        TagStanding::of("STACATO", songs, evidence)
    }

    #[test]
    fn a_tag_with_too_few_songs_has_just_started_and_claims_no_accuracy() {
        let measured = verdict(false, 0.86, 0.86);

        let standing = standing(49, Some(&measured), None);

        assert_eq!(standing.status, TagStatus::JustStarted);
        assert_eq!(
            standing.explanation,
            "Curria can check itself on this tag from about 50 songs."
        );
        assert_eq!(standing.next_step, NextStep::KeepTeaching);
    }

    #[test]
    fn a_tag_that_is_not_ready_is_still_learning() {
        let measured = verdict(false, 0.39, 0.70);

        let standing = standing(81, Some(&measured), Some(Trend::StillClimbing));

        assert_eq!(standing.status, TagStatus::StillLearning);
        assert_eq!(
            standing.explanation,
            "In testing it found 39% of your STACATO songs, and 70% of its picks were right. \
             It would learn most from your answers on 10 songs."
        );
        assert_eq!(standing.next_step, NextStep::AnswerSongs);
    }

    #[test]
    fn a_plateaued_tag_says_more_songs_are_not_expected_to_help() {
        let measured = verdict(false, 0.39, 0.70);

        let standing = standing(81, Some(&measured), Some(Trend::Plateaued));

        assert_eq!(standing.status, TagStatus::StillLearning);
        assert!(
            standing
                .explanation
                .ends_with("More songs are not expected to help.")
        );
        assert_eq!(standing.next_step, NextStep::ListenToNewFinds);
    }

    #[test]
    fn a_tag_that_passed_its_check_is_reliable_with_its_results() {
        let measured = verdict(true, 0.86, 0.86);

        let standing = standing(130, Some(&measured), None);

        assert_eq!(standing.status, TagStatus::Reliable);
        assert_eq!(
            standing.explanation,
            "In testing it found 86% of your STACATO songs, and 86% of its picks were right."
        );
    }

    #[test]
    fn a_tag_never_measured_claims_no_accuracy() {
        let standing = standing(50, None, None);

        assert_eq!(standing.status, TagStatus::StillLearning);
        assert_eq!(
            standing.explanation,
            "Curria has enough songs to check itself on this tag, but has not done so yet."
        );
    }
}
