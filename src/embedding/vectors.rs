//! Comparing and averaging embedding vectors.

/// Scale a vector to unit L2 norm (no-op for the zero vector).
pub(super) fn l2_normalize(mut v: Vec<f32>) -> Vec<f32> {
    let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in &mut v {
            *x /= norm;
        }
    }
    v
}

/// Compute cosine similarity between two embedding vectors.
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len(), "Embedding dimensions must match");

    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if norm_a > 0.0 && norm_b > 0.0 {
        dot / (norm_a * norm_b)
    } else {
        0.0
    }
}

/// L2-normalized mean of a set of chunk embeddings.
///
/// This is the derived track-level vector: the classifier and mean-pool search
/// read it exactly as they read the old single stored vector.
pub fn mean_embedding(embeddings: &[Vec<f32>]) -> Vec<f32> {
    if embeddings.is_empty() {
        return Vec::new();
    }
    l2_normalize(centroid(embeddings))
}

/// Arithmetic mean of a set of equal-length vectors, left unnormalized.
/// Empty for an empty set.
pub fn centroid(embeddings: &[Vec<f32>]) -> Vec<f32> {
    let Some(first) = embeddings.first() else {
        return Vec::new();
    };
    let mut mean = vec![0.0f32; first.len()];
    for emb in embeddings {
        for (m, e) in mean.iter_mut().zip(emb.iter()) {
            *m += e;
        }
    }
    let n = embeddings.len() as f32;
    for m in &mut mean {
        *m /= n;
    }
    mean
}

/// Mean pairwise cosine similarity between a track's own chunk embeddings.
///
/// A high score means the track holds one character throughout; a low score
/// means it travels, and that its mean vector is a poor summary of it.
/// Undefined (`None`) for fewer than two chunks.
pub fn homogeneity(embeddings: &[Vec<f32>]) -> Option<f32> {
    if embeddings.len() < 2 {
        return None;
    }

    let mut total = 0.0f32;
    let mut pairs = 0usize;
    for i in 0..embeddings.len() {
        for j in (i + 1)..embeddings.len() {
            total += cosine_similarity(&embeddings[i], &embeddings[j]);
            pairs += 1;
        }
    }

    Some(total / pairs as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homogeneity_is_undefined_below_two_chunks() {
        assert_eq!(homogeneity(&[]), None);
        assert_eq!(homogeneity(&[vec![1.0, 0.0]]), None);
    }

    #[test]
    fn homogeneity_averages_all_pairs() {
        // Three mutually orthogonal chunks: every pair scores 0.
        let chunks = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![0.0, 0.0, 1.0],
        ];
        assert!(homogeneity(&chunks).unwrap().abs() < 1e-6);

        // Identical chunks score 1.
        let same = vec![vec![0.6, 0.8], vec![0.6, 0.8], vec![0.6, 0.8]];
        assert!((homogeneity(&same).unwrap() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn mean_embedding_is_unit_length() {
        let chunks = vec![vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0]];
        let mean = mean_embedding(&chunks);
        let norm: f32 = mean.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-6);
    }
}
