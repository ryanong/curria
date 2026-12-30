//! The offers to write BPMs to Music, as Settings words them.

use curria::song_tempo::BpmKind;

use super::counts::songs;

/// One kind of BPM the user can choose to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BpmOfferLine {
    pub kind: BpmKind,
    pub action: &'static str,
    pub words: String,
}

/// The kinds that have songs to give a BPM, sure ones first.
pub fn bpm_offer_lines(sure: usize, estimated: usize) -> Vec<BpmOfferLine> {
    let sure_line = BpmOfferLine {
        kind: BpmKind::Sure,
        action: "Write sure BPMs to Music…",
        words: format!(
            "{} get a BPM once you approve them in Sources.",
            songs(sure)
        ),
    };
    let estimated_line = BpmOfferLine {
        kind: BpmKind::Estimated,
        action: "Write estimated BPMs to Music…",
        words: format!(
            "{} get an estimate once you approve them. Music shows it as an ordinary BPM.",
            songs(estimated)
        ),
    };
    [(sure, sure_line), (estimated, estimated_line)]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(_, line)| line)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sure_and_estimated_bpms_are_offered_apart_with_their_counts() {
        let lines = bpm_offer_lines(322, 331);

        assert_eq!(
            lines
                .iter()
                .map(|line| (line.kind, line.words.as_str()))
                .collect::<Vec<_>>(),
            [
                (
                    BpmKind::Sure,
                    "322 songs get a BPM once you approve them in Sources."
                ),
                (
                    BpmKind::Estimated,
                    "331 songs get an estimate once you approve them. Music shows it as an \
                     ordinary BPM."
                ),
            ]
        );
    }

    #[test]
    fn a_kind_with_no_songs_is_not_offered() {
        let kinds: Vec<_> = bpm_offer_lines(0, 5)
            .into_iter()
            .map(|line| line.kind)
            .collect();

        assert_eq!(kinds, [BpmKind::Estimated]);
    }
}
