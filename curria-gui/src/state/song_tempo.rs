//! Setting a song's tempo, and what that changes in the window.

use curria::catalog::TrackId;
use curria::song_tempo::CHOOSABLE_BPM;

use super::LibraryState;
use crate::workers::QueryCommand;

impl LibraryState {
    /// Set the song's tempo to the BPM typed, or say why it cannot be.
    pub fn set_tempo(&mut self, song: TrackId, typed: &str) -> Result<(), String> {
        let bpm = typed
            .trim()
            .parse()
            .ok()
            .filter(|bpm| CHOOSABLE_BPM.contains(bpm))
            .ok_or_else(|| {
                let (lowest, highest) = (CHOOSABLE_BPM.start(), CHOOSABLE_BPM.end());
                format!("A tempo is from {lowest} to {highest} BPM.")
            })?;
        self.send_tempo(song, Some(bpm));
        Ok(())
    }

    /// Take back the tempo the user set.
    pub fn use_original_tempo(&mut self, song: TrackId) {
        self.send_tempo(song, None);
    }

    fn send_tempo(&mut self, song: TrackId, bpm: Option<u32>) {
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::ChooseTempo { request, song, bpm });
    }

    /// The song's BPM and intensity are read again, and what follows from
    /// them: its fit beside a set, and a BPM waiting for approval.
    pub(super) fn tempo_chosen(&mut self) {
        self.refresh_tracks();
        self.refresh_selected_details();
        self.set.ranking_is_outdated();
        self.refresh_sources();
    }
}

#[cfg(test)]
mod tests {
    use curria::IntensityCurve;
    use curria::catalog::TrackId;
    use curria::features::INTENSITY_PARTS;
    use curria::song_tempo::{ShownBpm, TempoSources};

    use crate::state::Area;
    use crate::state::test_tracks::{listed, report_ranking};
    use crate::state::tests::{answer_ranking, state, state_with_set, with_tracks};
    use crate::workers::{Event, RequestId};

    fn song_at(id: i64, bpm: u32, intensity: f32) -> curria::ListedTrack {
        let mut song = listed(id, &[]);
        song.tempo = ShownBpm::of(TempoSources {
            chosen: Some(bpm),
            ..Default::default()
        });
        song.intensity = Some(IntensityCurve::new([intensity; INTENSITY_PARTS]));
        song
    }

    fn bpm_and_intensity(song: &curria::ListedTrack) -> (f64, f32) {
        (song.tempo.bpm().unwrap(), song.intensity.unwrap().overall())
    }

    #[test]
    fn a_number_out_of_range_is_refused_with_the_range() {
        let mut state = state();

        for typed in ["7", "301", ""] {
            assert_eq!(
                state.set_tempo(TrackId(1), typed),
                Err("A tempo is from 30 to 300 BPM.".to_string())
            );
        }
    }

    #[test]
    fn the_list_and_the_details_show_the_new_bpm_and_intensity() {
        let mut state = state();
        with_tracks(&mut state, vec![song_at(1, 142, 60.0)]);
        state.open_area(Area::Library);
        state.select_song(TrackId(1));

        with_tracks(&mut state, vec![song_at(1, 71, 40.0)]);

        assert_eq!(bpm_and_intensity(&state.shown_tracks()[0]), (71.0, 40.0));
        assert_eq!(
            bpm_and_intensity(state.selected_song().unwrap()),
            (71.0, 40.0)
        );
    }

    #[test]
    fn the_hits_of_an_open_search_show_the_new_bpm_and_intensity() {
        let mut state = state();
        with_tracks(&mut state, vec![song_at(1, 142, 60.0)]);
        state.search.awaiting(RequestId(9), "drums".into());
        let report = report_ranking(state.tracks(), &[1]);
        state.apply(Event::SearchResults {
            request: RequestId(9),
            report,
        });

        with_tracks(&mut state, vec![song_at(1, 71, 40.0)]);

        assert_eq!(bpm_and_intensity(&state.shown_tracks()[0]), (71.0, 40.0));
    }

    #[test]
    fn a_new_tempo_ranks_the_suggestions_again_and_keeps_the_old_ones_meanwhile() {
        let mut state = state_with_set();
        answer_ranking(&mut state, &[(4, 90), (3, 60)]);
        assert!(state.set.ranking_asked.is_none());

        state.apply(Event::TempoChosen {
            request: RequestId(9),
        });

        assert!(state.set.ranking_asked.is_some());
        assert_eq!(state.suggestion_fit(TrackId(3)), Some(60));
    }

    #[test]
    fn suggestions_ranked_again_are_not_asked_for_once_more() {
        let mut state = state_with_set();
        answer_ranking(&mut state, &[(4, 90)]);
        state.apply(Event::TempoChosen {
            request: RequestId(9),
        });

        answer_ranking(&mut state, &[(4, 50)]);

        assert!(state.set.ranking_asked.is_none());
        assert_eq!(state.suggestion_fit(TrackId(4)), Some(50));
    }
}
