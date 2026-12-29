//! Which entities may be one (design, "Entity linking and merge proposals").
//!
//! Nothing here merges two entities. It proposes, and a maintainer decides.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use mif_ontology::{CalibrationConfig, ConfidenceTier, assign_tier};
use mif_retrieval_core::{Alias, AliasKind, Evidence, Instant, Merge, MergeStatus, cmp_utf16};
use mif_retrieval_store::{EntityRow, Index};
use serde::Serialize;

use crate::{IngestError, content_hash};

/// Two entities that are alike, but not enough to propose that they are one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Similar {
    /// The URNs of the two, in order.
    pub entities: [String; 2],
    /// The cosine of their vectors.
    pub cosine: f32,
}

/// What came of comparing entities.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Matches {
    /// Pairs that match well enough to propose, with the kept one first.
    pub proposals: Vec<(String, String, Evidence)>,
    /// Pairs for a maintainer to look at.
    pub similar: Vec<Similar>,
}

/// An entity, from all the documents that name it.
struct Node<'a> {
    urn: &'a str,
    /// The documents that define it.
    definers: BTreeSet<&'a str>,
    vector: Vec<f32>,
    names: BTreeSet<String>,
}

/// Compares the entities of each type with one another.
///
/// `references` has which document refers to which document or entity. Two
/// entities are two when the document that defines one refers to the other.
#[must_use]
pub fn compare(
    rows: &[EntityRow],
    aliases: &[Alias],
    references: &[(String, String)],
    calibration: &CalibrationConfig,
) -> Matches {
    let references: HashSet<(&str, &str)> = references
        .iter()
        .map(|(from, to)| (from.as_str(), to.as_str()))
        .collect();
    // The calibration is of names against entities. No label says how alike
    // two entities are that are one, so the defaults are the least it takes.
    let least = CalibrationConfig::default();
    let calibration = CalibrationConfig {
        tier1_floor: calibration.tier1_floor.max(least.tier1_floor),
        tier1_margin: calibration.tier1_margin.max(least.tier1_margin),
        tier2_floor: calibration.tier2_floor.max(least.tier2_floor),
        ..least
    };
    let mut matches = Matches::default();
    for nodes in by_type(rows, aliases).values() {
        compare_one_type(nodes, &references, &calibration, &mut matches);
    }
    matches
        .proposals
        .sort_by(|a, b| cmp_utf16(&a.0, &b.0).then_with(|| cmp_utf16(&a.1, &b.1)));
    matches.similar.sort_by(|a, b| {
        let by_cosine = b.cosine.total_cmp(&a.cosine);
        by_cosine.then_with(|| a.entities.cmp(&b.entities))
    });
    matches
}

/// The entities of each type, in the order of their URNs.
fn by_type<'a>(rows: &'a [EntityRow], aliases: &[Alias]) -> BTreeMap<&'a str, Vec<Node<'a>>> {
    let mut names: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for alias in aliases {
        if alias.kind != AliasKind::Exemplar {
            let name = alias.alias.trim().to_lowercase();
            names.entry(&alias.target).or_default().insert(name);
        }
    }
    let mut types: BTreeMap<&str, Vec<Node<'_>>> = BTreeMap::new();
    for same in rows.chunk_by(|a, b| a.entity.urn == b.entity.urn) {
        // The first that defines it stands for it, else the first.
        let Some(row) = same
            .iter()
            .find(|r| r.entity.defined)
            .or_else(|| same.first())
        else {
            continue;
        };
        let definers = same.iter().filter(|r| r.entity.defined);
        let urn = row.entity.urn.as_str();
        let kind = row.entity.entity_type.as_deref().unwrap_or_default();
        types.entry(kind).or_default().push(Node {
            urn,
            definers: definers.map(|r| r.source.as_str()).collect(),
            vector: unit(&row.vector),
            names: names.get(urn).cloned().unwrap_or_default(),
        });
    }
    types
}

fn compare_one_type(
    nodes: &[Node<'_>],
    references: &HashSet<(&str, &str)>,
    calibration: &CalibrationConfig,
    matches: &mut Matches,
) {
    // By the two positions, the lower first, so that a pair counts once.
    let mut proposed: BTreeMap<(usize, usize), Evidence> = BTreeMap::new();
    let mut similar: BTreeMap<(usize, usize), f32> = BTreeMap::new();
    for (i, node) in nodes.iter().enumerate() {
        let others = nodes.iter().enumerate().filter(|(j, _)| *j != i);
        let mut ranked: Vec<(f32, usize)> = others
            .map(|(j, other)| (dot(&node.vector, &other.vector), j))
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let second = ranked.get(1).map(|(cosine, _)| *cosine);
        if let Some(&(cosine, j)) = ranked.first() {
            let pair = (i.min(j), i.max(j));
            match assign_tier(0, cosine, second, calibration) {
                ConfidenceTier::AutoClassifyEligible => {
                    let margin = second.map(|second| cosine - second);
                    let evidence = Evidence::Similarity { cosine, margin };
                    proposed.entry(pair).or_insert(evidence);
                },
                ConfidenceTier::FlagForReview => {
                    similar.insert(pair, cosine);
                },
                ConfidenceTier::TriggerExpansion => {},
            }
        }
    }
    let mut called: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, node) in nodes.iter().enumerate() {
        for name in &node.names {
            called.entry(name).or_default().push(i);
        }
    }
    for (name, same) in called {
        // The first stands for all that go by the name.
        for (first, other) in same
            .first()
            .into_iter()
            .flat_map(|i| same[1..].iter().map(move |j| (*i, *j)))
        {
            proposed.insert((first, other), Evidence::Alias(name.to_string()));
        }
    }
    let two = |(i, j): (usize, usize)| {
        let (a, b) = (&nodes[i], &nodes[j]);
        refers(a, b, references) || refers(b, a, references)
    };
    similar.retain(|pair, _| !proposed.contains_key(pair) && !two(*pair));
    proposed.retain(|pair, _| !two(*pair));
    for ((i, j), evidence) in proposed {
        let (kept, merged) = in_order(&nodes[i], &nodes[j]);
        let pair = (kept.to_string(), merged.to_string());
        matches.proposals.push((pair.0, pair.1, evidence));
    }
    matches
        .similar
        .extend(similar.into_iter().map(|((i, j), cosine)| {
            let entities = [nodes[i].urn.to_string(), nodes[j].urn.to_string()];
            Similar { entities, cosine }
        }));
}

/// Whether a document that defines `a` refers to `b`.
fn refers(a: &Node<'_>, b: &Node<'_>, references: &HashSet<(&str, &str)>) -> bool {
    a.definers.iter().any(|from| {
        let mut named = b.definers.iter().chain([&b.urn]);
        named.any(|to| references.contains(&(*from, *to)))
    })
}

/// The URNs of both, with the one that is kept first.
fn in_order<'a>(a: &Node<'a>, b: &Node<'a>) -> (&'a str, &'a str) {
    let defined = |node: &Node<'_>| !node.definers.is_empty();
    let order = defined(b)
        .cmp(&defined(a))
        .then_with(|| cmp_utf16(a.urn, b.urn));
    if order.is_le() {
        (a.urn, b.urn)
    } else {
        (b.urn, a.urn)
    }
}

/// The name of each entity, from the first document that defines it, or else
/// the first that names it.
#[must_use]
pub fn called(rows: &[EntityRow]) -> BTreeMap<String, String> {
    let mut names = BTreeMap::new();
    for defined in [true, false] {
        for EntityRow { entity, .. } in rows.iter().filter(|r| r.entity.defined == defined) {
            names
                .entry(entity.urn.clone())
                .or_insert_with(|| entity.name.clone());
        }
    }
    names
}

/// The merges to record, given those that are: every decided one, and a
/// proposal for each pair of `found` that nobody has decided.
#[must_use]
pub fn proposals(
    found: &[(String, String, Evidence)],
    recorded: Vec<Merge>,
    now: Instant,
) -> Vec<Merge> {
    let mut merges: BTreeMap<String, Merge> = BTreeMap::new();
    for (kept, merged, evidence) in found {
        let merge_id = merge_id(kept, merged);
        let merge = Merge {
            merge_id: merge_id.clone(),
            kept: kept.clone(),
            merged: merged.clone(),
            evidence: evidence.clone(),
            tier: "auto-classify-eligible".to_string(),
            status: MergeStatus::Proposed,
            proposed_at: now,
            accepted_at: None,
            reversed_at: None,
        };
        merges.insert(merge_id, merge);
    }
    for old in recorded {
        if old.status != MergeStatus::Proposed {
            merges.insert(old.merge_id.clone(), old);
        } else if let Some(merge) = merges.get_mut(&old.merge_id) {
            merge.proposed_at = old.proposed_at;
        }
    }
    merges.into_values().collect()
}

/// What a maintainer decides of a merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// That the two entities are one.
    Accept,
    /// That they are two, whether that was accepted or only proposed.
    Unmerge,
}

/// Records what a maintainer decided of the merge `id`, and returns it.
///
/// # Errors
///
/// Fails when there is no such merge.
pub fn decide(
    index: &mut Index,
    id: &str,
    decision: Decision,
    now: Instant,
) -> Result<Merge, IngestError> {
    let writer = index.writer()?;
    let mut merges = writer.merges()?;
    let merge = merges
        .iter_mut()
        .find(|merge| merge.merge_id == id)
        .ok_or_else(|| IngestError::NoMerge { id: id.to_string() })?;
    match (decision, merge.status) {
        (Decision::Accept, MergeStatus::Accepted) | (Decision::Unmerge, MergeStatus::Reversed) => {
        },
        (Decision::Accept, _) => {
            merge.status = MergeStatus::Accepted;
            merge.accepted_at = Some(now);
            merge.reversed_at = None;
        },
        (Decision::Unmerge, _) => {
            merge.status = MergeStatus::Reversed;
            merge.reversed_at = Some(now);
        },
    }
    let decided = merge.clone();
    writer.put_merges(&merges)?;
    writer.commit()?;
    Ok(decided)
}

/// The identifier of the merge of two entities, whichever is kept.
fn merge_id(a: &str, b: &str) -> String {
    let (first, second) = if a < b { (a, b) } else { (b, a) };
    let mut id = content_hash(&format!("{first}\n{second}"));
    id.truncate(12);
    id
}

fn unit(vector: &[f32]) -> Vec<f32> {
    let length = dot(vector, vector).sqrt();
    let scale = if length > 0.0 { 1.0 / length } else { 0.0 };
    vector.iter().map(|x| x * scale).collect()
}

/// The sum of the products. In groups of eight, which the compiler makes one
/// instruction each: this is the inner loop of comparing all with all.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (groups_a, rest_a) = a.as_chunks::<8>();
    let (groups_b, rest_b) = b.as_chunks::<8>();
    let mut sums = [0.0_f32; 8];
    for (x, y) in groups_a.iter().zip(groups_b) {
        for ((sum, x), y) in sums.iter_mut().zip(x).zip(y) {
            *sum += x * y;
        }
    }
    let rest: f32 = rest_a.iter().zip(rest_b).map(|(x, y)| x * y).sum();
    sums.iter().sum::<f32>() + rest
}

#[cfg(test)]
mod tests {
    use mif_retrieval_core::Entity;

    use super::*;

    fn doc(n: u8) -> String {
        format!("urn:mif:00000000-0000-4000-8000-00000000000{n}")
    }

    fn row(n: u8, urn: &str, kind: &str, defined: bool, vector: [f32; 2]) -> EntityRow {
        EntityRow {
            source: doc(n).parse().unwrap(),
            entity: Entity {
                urn: urn.to_string(),
                entity_type: Some(kind.to_string()),
                name: urn.to_string(),
                defined,
                text: urn.to_string(),
            },
            vector: vector.to_vec(),
        }
    }

    fn alias(alias: &str, target: &str, kind: AliasKind) -> Alias {
        Alias {
            alias: alias.to_string(),
            target: target.to_string(),
            kind,
        }
    }

    fn pairs(matches: &Matches) -> Vec<(&str, &str)> {
        let pairs = matches.proposals.iter();
        pairs.map(|(a, b, _)| (a.as_str(), b.as_str())).collect()
    }

    #[test]
    fn only_a_clear_match_of_one_type_is_proposed() {
        let rows = [
            row(1, "a", "plot", false, [1.0, 0.0]),
            row(2, "b", "plot", true, [1.0, 0.1]),
            row(3, "c", "plot", true, [0.0, 1.0]),
            // As close to both, so it is not clear which one it is.
            row(4, "d", "crew", true, [1.0, 0.0]),
            row(5, "e", "crew", true, [1.0, 0.01]),
            row(6, "f", "crew", true, [1.0, 0.02]),
        ];
        let matches = compare(&rows, &[], &[], &CalibrationConfig::default());
        // The one that a document defines is kept.
        assert_eq!(pairs(&matches), [("b", "a")]);
        let close: Vec<_> = matches.similar.iter().map(|s| &s.entities).collect();
        assert_eq!(close.len(), 2, "{close:?}");
        assert!(close.iter().all(|pair| pair[1] > pair[0] && pair[0] != "a"));
    }

    #[test]
    fn entities_of_which_one_refers_to_the_other_are_two() {
        let rows = [
            row(1, "a", "plot", true, [1.0, 0.0]),
            row(2, "b", "plot", true, [1.0, 0.0]),
        ];
        let config = CalibrationConfig::default();
        assert_eq!(pairs(&compare(&rows, &[], &[], &config)), [("a", "b")]);
        for reference in [(doc(2), doc(1)), (doc(1), "b".to_string())] {
            let matches = compare(&rows, &[], &[reference], &config);
            assert_eq!(matches, Matches::default());
        }
    }

    #[test]
    fn a_shared_name_is_enough_but_a_shared_example_is_not() {
        let rows = [
            row(1, "a", "plot", true, [1.0, 0.0]),
            row(2, "b", "plot", true, [0.0, 1.0]),
            row(3, "c", "crew", true, [0.0, 1.0]),
        ];
        let config = CalibrationConfig::default();
        let named = |kind| {
            let of = |text, target| alias(text, target, kind);
            let aliases = [
                of("Low Field", "a"),
                of("low field ", "b"),
                of("low field", "c"),
            ];
            compare(&rows, &aliases, &[], &config)
        };
        let matches = named(AliasKind::Alias);
        assert_eq!(pairs(&matches), [("a", "b")]);
        let evidence = Evidence::Alias("low field".to_string());
        assert_eq!(matches.proposals[0].2, evidence);
        assert_eq!(named(AliasKind::Exemplar), Matches::default());
    }

    #[test]
    fn a_decision_outlasts_the_match() {
        let found = |pairs: &[(&str, &str)]| -> Vec<(String, String, Evidence)> {
            let evidence = || Evidence::Alias("x".to_string());
            let pair = |(a, b): &(&str, &str)| (a.to_string(), b.to_string(), evidence());
            pairs.iter().map(pair).collect()
        };
        let (first, later) = ("2026-01-01", "2026-02-01");
        let mut merges = proposals(
            &found(&[("a", "b"), ("c", "d"), ("e", "f")]),
            Vec::new(),
            first.parse().unwrap(),
        );
        let accepted = merges.iter_mut().find(|m| m.kept == "a").unwrap();
        accepted.status = MergeStatus::Accepted;
        // Which one is kept may change, and it is still the same merge.
        let again = proposals(&found(&[("d", "c")]), merges, later.parse().unwrap());
        let mut left: Vec<_> = again.iter().map(|m| (m.kept.as_str(), m.status)).collect();
        left.sort_by_key(|(kept, _)| *kept);
        assert_eq!(
            left,
            [("a", MergeStatus::Accepted), ("d", MergeStatus::Proposed)]
        );
        assert!(
            again
                .iter()
                .all(|m| m.proposed_at == first.parse().unwrap())
        );
    }

    #[test]
    fn the_product_is_the_same_in_groups() {
        let numbers: Vec<f32> = (1_u8..=19).map(f32::from).collect();
        assert!((dot(&numbers, &numbers) - 2470.0).abs() < f32::EPSILON);
    }
}
