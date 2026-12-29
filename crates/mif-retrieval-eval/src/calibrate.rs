//! How sure entity linking must be, from links that the owner accepted.
//!
//! The grid sweep is that of `mif-rh`'s `stamped-quantile-v1` method, with the
//! changes that the design gives under "Calibration".

use mif_ontology::CalibrationConfig;

use crate::{EvalError, count};

/// The method's name in the calibration.
const METHOD: &str = "accepted-links-v1";

/// How many of the links at tier 1 must be right.
const TARGET_PRECISION: f64 = 0.95;

/// How many of the mentions at tier 2 must have the right entity among their
/// candidates.
const TIER_2_TARGET: f64 = 0.5;

/// How many of the most similar entities count as candidates.
pub const CANDIDATES: usize = 5;

/// One accepted link, and what similarity makes of its mention.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkSample {
    /// The cosine of the mention and the most similar entity.
    pub score: f32,
    /// How far the second is behind, if there is one.
    pub margin: Option<f32>,
    /// Whether the most similar entity is the right one.
    pub correct: bool,
    /// Whether the right one is among the `CANDIDATES` most similar.
    pub found: bool,
}

impl LinkSample {
    /// The sample of a mention whose link leads to `target`, from the cosine
    /// of every entity.
    #[must_use]
    pub fn new(target: &str, mut cosines: Vec<(f32, &str)>) -> Option<Self> {
        cosines.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
        let (score, first) = *cosines.first()?;
        Some(Self {
            score,
            margin: cosines.get(1).map(|(second, _)| score - second),
            correct: first == target,
            found: cosines.iter().take(CANDIDATES).any(|(_, e)| *e == target),
        })
    }

    /// Whether it is at tier 1. One without a rival passes every margin.
    fn passes(&self, floor: f32, margin: f32) -> bool {
        self.score >= floor && self.margin.is_none_or(|m| m >= margin)
    }
}

/// The calibration of the embedding model `model` from `samples`, made `at`.
///
/// Tier 1 gets the floor and margin that let the most links through with
/// `TARGET_PRECISION` of them right; of those, the highest floor and then the
/// highest margin, which cost nothing. Tier 2 gets the lowest floor, up to that
/// of tier 1, where `TIER_2_TARGET` of what it adds to tier 1 find the right
/// entity.
///
/// # Errors
///
/// Fails when there is no sample, or no floor and margin reach the target.
pub fn sweep(
    samples: &[LinkSample],
    model: &str,
    at: &str,
) -> Result<CalibrationConfig, EvalError> {
    let mut best: Option<(usize, u8, u8)> = None;
    for (floor, margin) in (0..=95_u8).flat_map(|f| (0..=20_u8).map(move |m| (f, m))) {
        let Some(accepted) = accepted(samples, hundredths(floor), hundredths(margin)) else {
            continue;
        };
        best = best.max(Some((accepted, floor, margin)));
    }
    let Some((_, floor, margin)) = best else {
        return Err(EvalError::Config(format!(
            "no floor and margin make {TARGET_PRECISION} of {} accepted links right",
            samples.len()
        )));
    };
    let tier_1 = |s: &LinkSample| s.passes(hundredths(floor), hundredths(margin));
    let added: Vec<&LinkSample> = samples.iter().filter(|s| !tier_1(s)).collect();
    let enough = |floor: &u8| {
        let above = added.iter().filter(|s| s.score >= hundredths(*floor));
        let (found, all) = above.fold((0, 0), |(found, all), s| {
            (found + usize::from(s.found), all + 1)
        });
        all > 0 && count(found) / count(all) >= TIER_2_TARGET
    };
    Ok(CalibrationConfig {
        embedding_model: model.to_string(),
        tier1_floor: hundredths(floor),
        tier1_margin: hundredths(margin),
        tier2_floor: hundredths((0..=floor).find(enough).unwrap_or(floor)),
        calibrated: true,
        calibrated_at: Some(at.to_string()),
        sample_size: u64::try_from(samples.len()).ok(),
        method: Some(METHOD.to_string()),
        ..CalibrationConfig::default()
    })
}

/// How many samples pass, when enough of them are right.
fn accepted(samples: &[LinkSample], floor: f32, margin: f32) -> Option<usize> {
    // One without a rival passes every margin, as it does when linking.
    let passes = |s: &&LinkSample| s.score >= floor && s.margin.is_none_or(|m| m >= margin);
    let (right, all) = samples
        .iter()
        .filter(passes)
        .fold((0, 0), |(right, all), s| {
            (right + usize::from(s.correct), all + 1)
        });
    (all > 0 && count(right) / count(all) >= TARGET_PRECISION).then_some(all)
}

fn hundredths(n: u8) -> f32 {
    f32::from(n) / 100.0
}

#[cfg(test)]
mod tests {
    use mif_ontology::{ConfidenceTier, assign_tier};

    use super::*;

    fn sample(score: f32, margin: Option<f32>, correct: bool, found: bool) -> LinkSample {
        LinkSample {
            score,
            margin,
            correct,
            found,
        }
    }

    #[test]
    fn most_links_pass_with_enough_of_them_right() {
        let samples = [
            sample(0.95, Some(0.30), true, true),
            sample(0.90, Some(0.10), true, true),
            sample(0.88, None, true, true),
            sample(0.70, Some(0.02), false, true),
            sample(0.60, Some(0.02), false, true),
            sample(0.55, Some(0.01), false, false),
            sample(0.30, Some(0.01), false, false),
            sample(0.20, Some(0.01), false, false),
        ];
        let made = sweep(&samples, "a/b", "2026-12-17T00:00:00Z").unwrap();
        made.validate().unwrap();
        assert!(made.governs("a/b") && !made.governs("a/c"));
        assert_eq!(made.sample_size, Some(8));
        assert_eq!(made.method.as_deref(), Some(METHOD));
        // As high as the three that are right allow.
        let same = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(same(made.tier1_floor, 0.88) && same(made.tier1_margin, 0.10));
        // Of what is below tier 1, two of the four from 0.30 up find theirs,
        // which is enough, and two of all five are not.
        assert!(same(made.tier2_floor, 0.21), "{}", made.tier2_floor);
        let tier = |s: &LinkSample| assign_tier(0, s.score, s.margin.map(|m| s.score - m), &made);
        let at = |t| samples.iter().filter(|s| tier(s) == t).count();
        assert_eq!(at(ConfidenceTier::AutoClassifyEligible), 3);
        assert_eq!(at(ConfidenceTier::FlagForReview), 4);
    }

    #[test]
    fn links_that_are_never_right_calibrate_nothing() {
        for samples in [&[][..], &[sample(0.9, None, false, true)]] {
            assert!(sweep(samples, "a/b", "now").is_err());
        }
    }

    #[test]
    fn a_sample_knows_its_rival_and_whether_the_right_one_is_near() {
        let cosines = vec![(0.5, "b"), (0.75, "a"), (0.25, "c")];
        let made = LinkSample::new("b", cosines.clone()).unwrap();
        assert_eq!(made, sample(0.75, Some(0.25), false, true));
        assert!(LinkSample::new("a", cosines).unwrap().correct);
        assert_eq!(LinkSample::new("a", Vec::new()), None);
    }
}
