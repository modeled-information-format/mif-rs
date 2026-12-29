//! Assigning gold items to the tuning and held-out splits.

use std::collections::BTreeMap;

use crate::gold::{GoldItem, Split, Template, digest};

/// The share of each template held out, in percent.
const HELD_OUT_PERCENT: usize = 30;

/// Assigns each item's split from its split key.
///
/// Within each template, keys in the order of their SHA-256 go to the held-out
/// split until it holds 30% of the template's items. A key keeps the split an
/// earlier template gave it, so items with one edge-type sequence share a
/// split across the whole set (Requirement 13.6), not only within a template.
/// Templates go in the order of [`Template::ALL`]. Because a key moves as a
/// whole, a template can hold out more or less than 30%.
pub fn assign_splits(items: &mut [GoldItem]) {
    let mut assigned: BTreeMap<String, Split> = BTreeMap::new();
    for template in Template::ALL {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for item in items.iter().filter(|i| i.template == template) {
            *counts.entry(item.split_key.clone()).or_default() += 1;
        }
        let total: usize = counts.values().sum();
        let mut held: usize = counts
            .iter()
            .filter(|(key, _)| assigned.get(*key) == Some(&Split::HeldOut))
            .map(|(_, n)| n)
            .sum();
        let mut open: Vec<(String, usize)> = counts
            .into_iter()
            .filter(|(key, _)| !assigned.contains_key(key))
            .collect();
        open.sort_by_cached_key(|(key, _)| digest(key, 64));
        for (key, n) in open {
            let split = if held * 100 < total * HELD_OUT_PERCENT {
                held += n;
                Split::HeldOut
            } else {
                Split::Tuning
            };
            assigned.insert(key, split);
        }
    }
    for item in items {
        if let Some(split) = assigned.get(&item.split_key) {
            item.split = *split;
        }
    }
}
