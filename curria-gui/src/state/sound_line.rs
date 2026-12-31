//! Every song beside a sound, most alike first, with a line among them: the
//! songs above it have the sound. Only what moves the line is worked out here,
//! so that dragging it never waits for the library.

use curria::{AlikeSong, SoundSongs};

use super::SongOrder;

pub struct SoundLine {
    phrase: String,
    songs: Vec<AlikeSong>,
    order: SongOrder,
    /// Songs switched on before curria has heard them, so not listed.
    unheard_with_sound: usize,
    first_threshold: f32,
    first_above: usize,
    above: usize,
}

/// What a moved line does to the songs that have the sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineChange {
    Unmoved,
    /// Only songs switched by hand lie between the old line and the new.
    SameSongs,
    Adds(usize),
    Loses(usize),
}

impl SoundLine {
    pub fn new(found: SoundSongs) -> Self {
        let first_above = found
            .songs
            .iter()
            .take_while(|song| song.likeness >= found.threshold)
            .count();
        Self {
            phrase: found.phrase,
            order: found.songs.iter().map(|song| song.track_id).collect(),
            songs: found.songs,
            unheard_with_sound: found.unheard_with_sound,
            first_threshold: found.threshold,
            first_above,
            above: first_above,
        }
    }

    pub fn phrase(&self) -> &str {
        &self.phrase
    }

    pub fn songs(&self) -> &[AlikeSong] {
        &self.songs
    }

    pub fn order(&self) -> SongOrder {
        self.order.clone()
    }

    /// How many songs are above the line.
    pub fn above(&self) -> usize {
        self.above
    }

    /// The likeness of the last song above the line. One that is back where it
    /// started keeps its first likeness, which may lie between two songs.
    pub fn threshold(&self) -> f32 {
        if self.above == self.first_above {
            self.first_threshold
        } else {
            self.songs[self.above - 1].likeness
        }
    }

    /// Whether the nth song would have the sound. One switched by hand stays
    /// as it was switched.
    pub fn has_sound(&self, nth: usize) -> bool {
        self.songs[nth].switch.unwrap_or(nth < self.above)
    }

    /// How many songs would have the sound.
    pub fn songs_with_sound(&self) -> usize {
        let heard = (0..self.songs.len()).filter(|&nth| self.has_sound(nth));
        heard.count() + self.unheard_with_sound
    }

    pub fn change(&self) -> LineChange {
        if self.above == self.first_above {
            return LineChange::Unmoved;
        }
        let passed = self.above.min(self.first_above)..self.above.max(self.first_above);
        let changed = self.songs[passed]
            .iter()
            .filter(|song| song.switch.is_none())
            .count();
        match changed {
            0 => LineChange::SameSongs,
            added if self.above > self.first_above => LineChange::Adds(added),
            lost => LineChange::Loses(lost),
        }
    }

    /// Stand below the nth song, counted from 1. Songs exactly as alike as it
    /// come along, as copies of a song are.
    pub fn move_below(&mut self, nth: usize) {
        if self.songs.is_empty() {
            return;
        }
        let nth = nth.clamp(1, self.songs.len());
        let last = self.songs[nth - 1].likeness;
        self.above = nth
            + self.songs[nth..]
                .iter()
                .take_while(|song| song.likeness == last)
                .count();
    }

    pub fn move_down(&mut self) {
        self.move_below(self.above + 1);
    }

    /// Songs exactly as alike as the last one above the line leave with it.
    pub fn move_up(&mut self) {
        let Some(last) = self.above.checked_sub(1).map(|nth| &self.songs[nth]) else {
            return;
        };
        let closer = self
            .songs
            .iter()
            .take_while(|song| song.likeness > last.likeness)
            .count();
        if closer > 0 {
            self.above = closer;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curria::catalog::TrackId;

    /// Songs with these likenesses, the line at `threshold`.
    fn line(threshold: f32, likenesses: &[f32]) -> SoundLine {
        line_with_switches(
            threshold,
            &likenesses
                .iter()
                .map(|&likeness| (likeness, None))
                .collect::<Vec<_>>(),
        )
    }

    fn line_with_switches(threshold: f32, songs: &[(f32, Option<bool>)]) -> SoundLine {
        SoundLine::new(SoundSongs {
            phrase: "singing bowls".into(),
            threshold,
            songs: songs
                .iter()
                .zip(1..)
                .map(|(&(likeness, switch), id)| AlikeSong {
                    track_id: TrackId(id),
                    likeness,
                    switch,
                })
                .collect(),
            unheard_with_sound: 0,
        })
    }

    #[test]
    fn the_line_starts_below_the_songs_alike_enough() {
        let line = line(0.5, &[0.9, 0.5, 0.4]);

        assert_eq!(line.above(), 2);
        assert_eq!(line.songs_with_sound(), 2);
    }

    #[test]
    fn moving_down_puts_one_more_song_above() {
        let mut line = line(0.8, &[0.9, 0.5, 0.4]);

        line.move_down();

        assert_eq!((line.above(), line.threshold()), (2, 0.5));
    }

    #[test]
    fn moving_up_puts_one_song_fewer_above() {
        let mut line = line(0.5, &[0.9, 0.5, 0.4]);

        line.move_up();

        assert_eq!((line.above(), line.threshold()), (1, 0.9));
    }

    #[test]
    fn at_least_one_song_stays_above() {
        let mut line = line(0.9, &[0.9, 0.5]);

        line.move_up();
        assert_eq!(line.above(), 1);

        line.move_below(0);
        assert_eq!(line.above(), 1);
    }

    #[test]
    fn the_line_stops_below_the_last_song() {
        let mut line = line(0.4, &[0.9, 0.4]);

        line.move_down();
        assert_eq!(line.above(), 2);

        line.move_below(12);
        assert_eq!(line.above(), 2);
    }

    #[test]
    fn copies_of_a_song_stay_on_the_same_side() {
        let mut line = line(0.9, &[0.9, 0.5, 0.5, 0.4]);

        line.move_down();
        assert_eq!(line.above(), 3);

        line.move_up();
        assert_eq!(line.above(), 1);

        line.move_below(2);
        assert_eq!(line.above(), 3);
    }

    #[test]
    fn a_line_no_song_reaches_can_only_move_down() {
        let mut line = line(0.95, &[0.9, 0.5]);

        line.move_up();
        assert_eq!((line.above(), line.threshold()), (0, 0.95));

        line.move_down();
        assert_eq!(line.above(), 1);
    }

    #[test]
    fn a_line_back_where_it_started_keeps_its_first_likeness() {
        let mut line = line(0.45, &[0.9, 0.5, 0.4]);

        line.move_down();
        line.move_up();

        assert_eq!(line.threshold(), 0.45);
        assert_eq!(line.change(), LineChange::Unmoved);
    }

    #[test]
    fn songs_switched_by_hand_keep_their_switch_on_either_side() {
        let line = line_with_switches(0.5, &[(0.9, Some(false)), (0.5, None), (0.4, Some(true))]);

        assert_eq!(
            [0, 1, 2].map(|nth| line.has_sound(nth)),
            [false, true, true]
        );
        assert_eq!(line.songs_with_sound(), 2);
    }

    #[test]
    fn a_moved_line_says_how_many_songs_it_adds_or_loses() {
        let mut line = line(0.5, &[0.9, 0.5, 0.4, 0.3]);

        line.move_below(4);
        assert_eq!(line.change(), LineChange::Adds(2));

        line.move_below(1);
        assert_eq!(line.change(), LineChange::Loses(1));
    }

    #[test]
    fn passing_only_switched_songs_changes_none() {
        let mut line = line_with_switches(0.5, &[(0.5, None), (0.4, Some(false))]);

        line.move_down();

        assert_eq!(line.change(), LineChange::SameSongs);
        assert_eq!(line.songs_with_sound(), 1);
    }

    #[test]
    fn songs_switched_on_before_they_are_heard_are_counted() {
        let line = SoundLine::new(SoundSongs {
            phrase: "singing bowls".into(),
            threshold: 0.5,
            songs: vec![AlikeSong {
                track_id: TrackId(1),
                likeness: 0.9,
                switch: None,
            }],
            unheard_with_sound: 2,
        });

        assert_eq!(line.songs_with_sound(), 3);
    }
}
