//! Which entities a question names (design, "Entity links of a question").

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use mif_ontology::{CalibrationConfig, ConfidenceTier, assign_tier};
use mif_retrieval_core::{Alias, DocId, Principal};
use mif_retrieval_store::{Index, StoreError, kept};

/// An entity that a question names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The words of the question that name it; none when the question as a
    /// whole is like it.
    pub mention: Option<String>,
    /// Its URN, after the merges that were accepted.
    pub entity: String,
    /// The document that it is, when it is one.
    pub document: Option<DocId>,
    /// 1 for a name or for what is surely alike, 2 for what may be.
    pub tier: u8,
}

/// A word of a text, in lower case, with its place.
pub struct Word {
    pub text: String,
    pub place: Range<usize>,
}

/// The words of `text`: its runs of letters and digits.
pub fn words(text: &str) -> Vec<Word> {
    let mut words = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                words.push(Word {
                    text: text[from..at].to_lowercase(),
                    place: from..at,
                });
                start = None;
            },
            _ => {},
        }
    }
    words
}

/// The places in `text` of the names among `names`, each with what it names:
/// from the left, the longest first.
fn mentions<'n>(text: &str, names: &'n [Alias]) -> Vec<(Range<usize>, BTreeSet<&'n str>)> {
    let mut called: HashMap<Vec<String>, BTreeSet<&str>> = HashMap::new();
    for name in names {
        let key: Vec<String> = words(&name.alias).into_iter().map(|w| w.text).collect();
        if !key.is_empty() {
            called.entry(key).or_default().insert(&name.target);
        }
    }
    let longest = called.keys().map(Vec::len).max().unwrap_or(0);
    let said = words(text);
    let keys: Vec<String> = said.iter().map(|word| word.text.clone()).collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < said.len() {
        let most = longest.min(said.len() - at);
        let longest_here = (1..=most).rev().find_map(|count| {
            let targets = called.get(&keys[at..at + count])?;
            Some((count, targets.clone()))
        });
        let Some((count, targets)) = longest_here else {
            at += 1;
            continue;
        };
        let place = said[at].place.start..said[at + count - 1].place.end;
        found.push((place, targets));
        at += count;
    }
    found
}

/// The places in `text` of the names among `names`.
pub fn named(text: &str, names: &[Alias]) -> Vec<Range<usize>> {
    let found = mentions(text, names).into_iter();
    found.map(|(place, _)| place).collect()
}

/// `text` with a comma in the place of each of `places`.
pub fn without(text: &str, places: &[Range<usize>]) -> String {
    let mut rest = text.to_string();
    for place in places.iter().rev() {
        rest.replace_range(place.clone(), ",");
    }
    rest
}

/// What the question `text` names of what `who` may see: by name, or else by
/// how alike its `vector` is to an entity's. The places of the names come too.
pub fn links(
    index: &Index,
    text: &str,
    vector: &[f32],
    who: &Principal,
    calibration: &CalibrationConfig,
) -> Result<(Vec<Link>, Vec<Range<usize>>), StoreError> {
    let names = index.called(who)?;
    let merged = index.merged(who)?;
    let link = |mention: Option<&str>, urn: &str, tier| -> Result<Link, StoreError> {
        let entity = kept(&merged, urn);
        let id = DocId::parse(entity).ok();
        let seen = id.map(|id| index.doc(&id, who)).transpose()?.flatten();
        Ok(Link {
            mention: mention.map(str::to_string),
            entity: entity.to_string(),
            document: seen.map(|doc| doc.id),
            tier,
        })
    };
    let mut links: Vec<Link> = Vec::new();
    let mut places = Vec::new();
    for (place, targets) in mentions(text, &names) {
        for target in targets {
            let found = link(text.get(place.clone()), target, 1)?;
            if !links.contains(&found) {
                links.push(found);
            }
        }
        places.push(place);
    }
    if links.is_empty()
        && let Some((urn, tier)) = nearest(&index.entity_vectors(who)?, vector, calibration)
    {
        links.push(link(None, &urn, tier)?);
    }
    Ok((links, places))
}

/// The entity most like `vector`, when it is alike enough, with its tier.
fn nearest(
    entities: &[(String, Vec<f32>)],
    vector: &[f32],
    calibration: &CalibrationConfig,
) -> Option<(String, u8)> {
    let mut best: Option<(&String, f32)> = None;
    let mut second = None;
    for (urn, other) in entities {
        let cosine = cosine(vector, other);
        match best {
            Some((_, held)) if cosine <= held => {
                second = Some(second.map_or(cosine, |held: f32| held.max(cosine)));
            },
            _ => {
                second = best.map(|(_, held)| held);
                best = Some((urn, cosine));
            },
        }
    }
    let (urn, cosine) = best?;
    let tier = match assign_tier(0, cosine, second, calibration) {
        ConfidenceTier::AutoClassifyEligible => 1,
        ConfidenceTier::FlagForReview => 2,
        ConfidenceTier::TriggerExpansion => return None,
    };
    Some((urn.clone(), tier))
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let sum = |a: &[f32], b: &[f32]| -> f32 { a.iter().zip(b).map(|(x, y)| x * y).sum() };
    let cosine = sum(a, b) / (sum(a, a) * sum(b, b)).sqrt();
    if cosine.is_finite() { cosine } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use mif_retrieval_core::AliasKind;

    use super::*;

    #[test]
    fn the_longest_name_from_the_left_is_the_one_meant() {
        let name = |alias: &str, target: &str| Alias {
            alias: alias.to_string(),
            target: target.to_string(),
            kind: AliasKind::Name,
        };
        let names = [
            name("Pattern 4", "four"),
            name("Pattern 4: Scout-Worker", "scout"),
            name("Worker", "worker"),
            name("worker", "other"),
            name("--", "nothing"),
        ];
        let text = "Does \u{c9}mile's worker use pattern 4 (scout worker), or Pattern 40?";
        let found = mentions(text, &names);
        let found: Vec<_> = found
            .into_iter()
            .map(|(place, targets)| (&text[place], targets.into_iter().collect::<Vec<_>>()))
            .collect();
        assert_eq!(
            found,
            [
                ("worker", vec!["other", "worker"]),
                ("pattern 4 (scout worker", vec!["scout"]),
            ]
        );
    }

    #[test]
    fn what_is_most_alike_links_only_when_it_is_alike_enough() {
        let entities = |other: [f32; 2]| {
            vec![
                ("b".to_string(), other.to_vec()),
                ("a".to_string(), vec![1.0, 0.0]),
            ]
        };
        let calibration = CalibrationConfig::default();
        let tier =
            |other: [f32; 2], asked: [f32; 2]| nearest(&entities(other), &asked, &calibration);
        assert_eq!(tier([0.0, 1.0], [1.0, 0.0]), Some(("a".to_string(), 1)));
        // Two that are as alike leave a doubt.
        assert_eq!(tier([1.0, 0.0], [1.0, 0.0]).map(|found| found.1), Some(2));
        assert_eq!(tier([0.0, -1.0], [0.5, 1.0]), None);
        assert_eq!(nearest(&[], &[1.0], &calibration), None);
    }
}
