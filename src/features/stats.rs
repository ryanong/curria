//! Order statistics shared by the estimators and by feature standardization.

use std::ops::{Add, Div, Mul, Sub};

/// The float types the statistics are computed in. Each caller keeps its own
/// precision, so moving a helper here changes no estimator's output.
pub trait Real:
    Copy
    + PartialOrd
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
{
    const ZERO: Self;
    const ONE: Self;
    const TWO: Self;
    fn from_count(n: usize) -> Self;
    fn floor_index(self) -> usize;
    fn total_cmp(&self, other: &Self) -> std::cmp::Ordering;
}

macro_rules! impl_real {
    ($t:ty) => {
        impl Real for $t {
            const ZERO: Self = 0.0;
            const ONE: Self = 1.0;
            const TWO: Self = 2.0;
            fn from_count(n: usize) -> Self {
                n as $t
            }
            fn floor_index(self) -> usize {
                self.floor() as usize
            }
            fn total_cmp(&self, other: &Self) -> std::cmp::Ordering {
                <$t>::total_cmp(self, other)
            }
        }
    };
}

impl_real!(f32);
impl_real!(f64);

/// Median of `values`, sorting them in place. Zero for an empty slice.
pub fn median<T: Real>(values: &mut [T]) -> T {
    if values.is_empty() {
        return T::ZERO;
    }
    values.sort_unstable_by(T::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) / T::TWO
    }
}

/// The `q`-quantile (`q` in `[0, 1]`) of already-sorted values, linearly
/// interpolated between neighbouring samples. Zero for an empty slice.
pub fn quantile<T: Real>(sorted: &[T], q: T) -> T {
    if sorted.is_empty() {
        return T::ZERO;
    }
    let position = q * T::from_count(sorted.len() - 1);
    let low = position.floor_index();
    let high = (low + 1).min(sorted.len() - 1);
    let weight = position - T::from_count(low);
    if low == high || weight == T::ZERO {
        return sorted[low];
    }
    sorted[low] * (T::ONE - weight) + sorted[high] * weight
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_of_odd_and_even_counts() {
        assert_eq!(median(&mut [3.0f64, 1.0, 2.0]), 2.0);
        assert_eq!(median(&mut [4.0f32, 1.0, 3.0, 2.0]), 2.5);
        assert_eq!(median::<f64>(&mut []), 0.0);
    }

    #[test]
    fn quantiles_interpolate_between_samples() {
        let sorted = [0.0f64, 1.0, 2.0, 3.0, 4.0];
        assert_eq!(quantile(&sorted, 0.0), 0.0);
        assert_eq!(quantile(&sorted, 1.0), 4.0);
        assert_eq!(quantile(&sorted, 0.5), 2.0);
        assert!((quantile(&sorted, 0.1) - 0.4).abs() < 1e-12);
        assert_eq!(quantile::<f64>(&[], 0.5), 0.0);
        assert_eq!(quantile(&[7.0f32], 0.9), 7.0);
    }
}
