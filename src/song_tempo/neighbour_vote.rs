//! The songs that sound most like a song vote on its tempo with the tempos the
//! user set and their file BPMs. Only listening embeddings say what sounds alike, never personal tags.

use crate::catalog::TrackId;

/// How many of the nearest songs vote. 3 and 9 gave nearly the same results.
const VOTERS: usize = 5;

/// A song that can vote: it sounds like something, and its BPM came from the
/// user, its file or its home rather than from curria.
pub struct Voter {
    pub track_id: TrackId,
    pub embedding: Vec<f32>,
    pub bpm: f64,
    /// The user set the BPM; it says nothing of the file.
    pub is_chosen: bool,
}

/// The tempo the nearest voters agree on, as the median of their BPMs in
/// octaves. `None` when there is nobody to vote.
pub fn neighbour_tempo(song: TrackId, embedding: &[f32], voters: &[Voter]) -> Option<f64> {
    let mut nearest: Vec<(f32, f64)> = voters
        .iter()
        .filter(|voter| voter.track_id != song)
        .map(|voter| (likeness(embedding, &voter.embedding), voter.bpm))
        .collect();
    nearest.sort_by(|a, b| b.0.total_cmp(&a.0));
    nearest.truncate(VOTERS);

    let mut octaves: Vec<f64> = nearest.iter().map(|(_, bpm)| bpm.log2()).collect();
    octaves.sort_by(f64::total_cmp);
    octaves.get(octaves.len() / 2).map(|octave| octave.exp2())
}

/// Cosine likeness. Embeddings are stored at unit length, but the division
/// keeps the answer right if one is not.
fn likeness(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norms = norm(a) * norm(b);
    if norms > 0.0 { dot / norms } else { 0.0 }
}

fn norm(v: &[f32]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voter(id: i64, embedding: [f32; 2], bpm: f64) -> Voter {
        Voter {
            track_id: TrackId(id),
            embedding: embedding.to_vec(),
            bpm,
            is_chosen: false,
        }
    }

    #[test]
    fn the_nearest_five_vote_with_their_median() {
        let voters = vec![
            voter(1, [1.0, 0.0], 80.0),
            voter(2, [1.0, 0.05], 84.0),
            voter(3, [1.0, 0.1], 86.0),
            voter(4, [1.0, 0.15], 88.0),
            voter(5, [1.0, 0.2], 170.0),
            voter(6, [0.0, 1.0], 170.0),
            voter(7, [0.0, 1.0], 170.0),
        ];

        let tempo = neighbour_tempo(TrackId(99), &[1.0, 0.0], &voters).unwrap();

        assert!((tempo - 86.0).abs() < 1e-9, "{tempo}");
    }

    #[test]
    fn a_song_does_not_vote_for_itself() {
        let voters = vec![voter(1, [1.0, 0.0], 170.0), voter(2, [0.9, 0.1], 85.0)];

        let tempo = neighbour_tempo(TrackId(1), &[1.0, 0.0], &voters).unwrap();

        assert!((tempo - 85.0).abs() < 1e-9, "{tempo}");
    }

    #[test]
    fn nobody_to_vote_gives_none() {
        assert_eq!(neighbour_tempo(TrackId(1), &[1.0, 0.0], &[]), None);
    }
}
