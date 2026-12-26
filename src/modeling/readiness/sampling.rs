//! Reproducible random draws.

/// A deterministic xorshift64, so learning-curve resamples are reproducible
/// without pulling in a `rand` dependency for one shuffle.
struct XorShift64(u64);

impl XorShift64 {
    fn new(seed: u64) -> Self {
        // A zero seed degenerates (xorshift of 0 is 0); mix it away.
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

/// `k` distinct indices drawn from `0..total`, deterministically from `seed`.
pub(super) fn sample_without_replacement(seed: u64, total: usize, k: usize) -> Vec<usize> {
    let k = k.min(total);
    let mut rng = XorShift64::new(seed);
    let mut indices: Vec<usize> = (0..total).collect();
    for i in 0..k {
        let j = i + (rng.next_u64() as usize % (total - i));
        indices.swap(i, j);
    }
    indices.truncate(k);
    indices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_is_distinct_and_deterministic() {
        let a = sample_without_replacement(42, 10, 4);
        let b = sample_without_replacement(42, 10, 4);
        assert_eq!(a, b, "same seed must reproduce the same draw");
        assert_eq!(a.len(), 4);
        let mut sorted = a.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 4, "draw must not repeat an index");

        let other = sample_without_replacement(43, 10, 4);
        assert_ne!(a, other, "different seeds should usually differ");
    }
}
