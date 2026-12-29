//! The design's statistics: bootstrap intervals, one-sided `McNemar` tests, and
//! the Holm-Bonferroni correction. Nothing here depends on a clock or on
//! random state, so the same scores give the same numbers.

use serde::{Deserialize, Serialize};

/// Resamples of one bootstrap.
pub const RESAMPLES: usize = 10_000;

/// A mean with its 95% bootstrap interval.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Interval {
    /// The mean.
    pub mean: f64,
    /// The 2.5th percentile of the resampled means.
    pub low: f64,
    /// The 97.5th percentile of the resampled means.
    pub high: f64,
}

/// `SplitMix64`, seeded the same way for every bootstrap.
struct Mix(u64);

impl Mix {
    const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// An index below `len`, which must not be 0.
    fn below(&mut self, len: usize) -> usize {
        let wide = u128::from(self.next()) * (len as u128);
        usize::try_from(wide >> 64).unwrap_or(0)
    }
}

/// `n` as a float; a gold set is far below the 2^32 items where this saturates.
pub fn count(n: usize) -> f64 {
    u32::try_from(n).map_or_else(|_| f64::from(u32::MAX), f64::from)
}

/// The mean of `values`, 0 when there are none.
pub fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / count(values.len())
}

/// The value at `percent` of the sorted `values`, by nearest rank.
pub fn percentile(values: &mut [f64], percent: usize) -> f64 {
    values.sort_by(f64::total_cmp);
    let rank = (values.len() * percent).div_ceil(100).max(1);
    values.get(rank - 1).copied().unwrap_or(0.0)
}

/// The mean of `values` with its bootstrap interval. Given the differences of
/// two arms on the same questions, this is the paired bootstrap.
pub fn bootstrap(values: &[f64]) -> Interval {
    let center = mean(values);
    if values.is_empty() {
        return Interval {
            mean: center,
            low: center,
            high: center,
        };
    }
    let mut random = Mix(0);
    let mut sample = vec![0.0; values.len()];
    let mut means: Vec<f64> = (0..RESAMPLES)
        .map(|_| {
            for slot in &mut sample {
                *slot = values
                    .get(random.below(values.len()))
                    .copied()
                    .unwrap_or(0.0);
            }
            mean(&sample)
        })
        .collect();
    means.sort_by(f64::total_cmp);
    let at = |index: usize| means.get(index).copied().unwrap_or(center);
    Interval {
        mean: center,
        low: at(RESAMPLES / 40),
        high: at(RESAMPLES - 1 - RESAMPLES / 40),
    }
}

/// The one-sided exact `McNemar` test: how likely at least `wins` of
/// `wins + losses` differing questions are when neither arm is better.
pub fn mcnemar(wins: usize, losses: usize) -> f64 {
    let n = wins + losses;
    // Work in logarithms: 0.5^n underflows for large n.
    let mut log_choose = 0.0_f64;
    let mut total = 0.0;
    let log_half = count(n) * 0.5_f64.ln();
    for k in 0..=n {
        if k > 0 {
            log_choose += count(n - k + 1).ln() - count(k).ln();
        }
        if k >= wins {
            total += (log_choose + log_half).exp();
        }
    }
    total.min(1.0)
}

/// The Holm-Bonferroni adjusted p-values, in the order given.
pub fn holm(p_values: &[f64]) -> Vec<f64> {
    let mut order: Vec<(usize, f64)> = p_values.iter().copied().enumerate().collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut adjusted = vec![0.0; p_values.len()];
    let mut floor = 0.0_f64;
    for (rank, (index, p)) in order.into_iter().enumerate() {
        floor = floor.max((p * count(p_values.len() - rank)).min(1.0));
        if let Some(slot) = adjusted.get_mut(index) {
            *slot = floor;
        }
    }
    adjusted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn mcnemar_is_the_binomial_tail() {
        assert!(close(mcnemar(0, 0), 1.0));
        assert!(close(mcnemar(5, 0), 1.0 / 32.0));
        // P(X >= 8), X ~ B(10, 1/2): (45 + 10 + 1) / 1024.
        assert!(close(mcnemar(8, 2), 56.0 / 1024.0));
        assert!(close(mcnemar(0, 7), 1.0));
        assert!(mcnemar(3000, 2000) < 1e-40);
    }

    #[test]
    fn holm_steps_down_and_never_decreases() {
        let adjusted = holm(&[0.01, 0.04, 0.03, 0.005]);
        for (got, want) in adjusted.iter().zip([0.03, 0.06, 0.06, 0.02]) {
            assert!(close(*got, want), "{adjusted:?}");
        }
        assert_eq!(holm(&[]), Vec::<f64>::new());
    }

    #[test]
    fn the_bootstrap_interval_matches_theory_and_repeats() {
        // 100 fair coin flips: the standard error is 0.05.
        let flips: Vec<f64> = (0..100).map(|n| f64::from(n % 2)).collect();
        let interval = bootstrap(&flips);
        assert!(close(interval.mean, 0.5));
        assert!((interval.low - 0.402).abs() < 0.015, "{interval:?}");
        assert!((interval.high - 0.598).abs() < 0.015, "{interval:?}");
        assert_eq!(interval, bootstrap(&flips));
        let constant = bootstrap(&[1.0; 20]);
        assert!(close(constant.low, 1.0) && close(constant.high, 1.0));
    }
}
