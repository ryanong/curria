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
    median_of_sorted(values)
}

/// Median of already-sorted values. Zero for an empty slice.
pub fn median_of_sorted<T: Real>(sorted: &[T]) -> T {
    if sorted.is_empty() {
        return T::ZERO;
    }
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) / T::TWO
    }
}

/// Calls `each` with every position of `values` and its neighbourhood, sorted:
/// up to `half` values either side, cut short at the ends.
///
/// The window slides instead of being sorted afresh, so each step costs one
/// removal and one insertion. A median filter over a spectrogram spends most of
/// its time here.
pub fn for_each_sorted_window<T: Real>(
    values: &[T],
    half: usize,
    mut each: impl FnMut(usize, &[T]),
) {
    let mut window: Vec<T> = values[..half.min(values.len())].to_vec();
    window.reserve(half + 1);
    window.sort_unstable_by(T::total_cmp);
    for position in 0..values.len() {
        let incoming = values.get(position + half).copied();
        let outgoing = position.checked_sub(half + 1).map(|at| values[at]);
        match (outgoing, incoming) {
            (Some(old), Some(new)) => replace_sorted(&mut window, old, new),
            (Some(old), None) => remove_sorted(&mut window, old),
            (None, Some(new)) => insert_sorted(&mut window, new),
            (None, None) => {}
        }
        each(position, &window);
    }
}

fn position_of<T: Real>(window: &[T], value: T) -> usize {
    window.partition_point(|held| held.total_cmp(&value).is_lt())
}

fn insert_sorted<T: Real>(window: &mut Vec<T>, value: T) {
    window.insert(position_of(window, value), value);
}

fn remove_sorted<T: Real>(window: &mut Vec<T>, value: T) {
    window.remove(position_of(window, value));
}

/// Swaps `old` for `new` and walks `new` to its place, shifting only the
/// values between the two.
fn replace_sorted<T: Real>(window: &mut [T], old: T, new: T) {
    let mut at = position_of(window, old);
    while at > 0 && window[at - 1].total_cmp(&new).is_gt() {
        window[at] = window[at - 1];
        at -= 1;
    }
    while at + 1 < window.len() && window[at + 1].total_cmp(&new).is_lt() {
        window[at] = window[at + 1];
        at += 1;
    }
    window[at] = new;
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
    fn sorted_windows_match_sorting_each_neighbourhood() {
        let values = [5.0f32, 1.0, 4.0, 1.0, -0.0, 0.0, 9.0, 2.0, 2.0, 7.0];
        let half = 2;
        let mut slid = Vec::new();
        for_each_sorted_window(&values, half, |_, window| slid.push(window.to_vec()));

        let sorted_afresh: Vec<Vec<f32>> = (0..values.len())
            .map(|i| {
                let mut w =
                    values[i.saturating_sub(half)..(i + half + 1).min(values.len())].to_vec();
                w.sort_by(f32::total_cmp);
                w
            })
            .collect();
        assert_eq!(format!("{slid:?}"), format!("{sorted_afresh:?}"));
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
