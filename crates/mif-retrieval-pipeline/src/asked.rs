//! Which of the documents found a question asks for, as far as its names and
//! its words say (design, "Linked documents first").

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use mif_retrieval_core::{DocId, Instant, Principal};
use mif_retrieval_store::{Index, Meanings, StoreError, kept};

use crate::links::{Word, cosine, words};
use crate::support::stems_and_of;
use crate::{Candidate, Link};

/// How close in meaning a question must be to a relationship type to be about
/// it, when it does not say the type's own words.
const CLOSE: f32 = 0.3;
/// How much less close than the closest another type may be and still count.
const ALIKE: f32 = 0.02;
/// The type that says only that there is a relationship.
const GENERAL: &str = "relates-to";

/// The words of a question that say no relationship: "can you tell me what it is".
const SAYS_NOTHING: [&str; 50] = [
    "a",
    "about",
    "all",
    "and",
    "any",
    "are",
    "be",
    "can",
    "could",
    "describe",
    "did",
    "do",
    "does",
    "everything",
    "explain",
    "find",
    "for",
    "give",
    "had",
    "has",
    "have",
    "how",
    "i",
    "in",
    "is",
    "it",
    "its",
    "know",
    "list",
    "me",
    "of",
    "on",
    "or",
    "our",
    "please",
    "s",
    "show",
    "tell",
    "that",
    "the",
    "there",
    "this",
    "to",
    "us",
    "was",
    "we",
    "what",
    "which",
    "who",
    "you",
];

/// What a question names, and what it says of it.
pub struct Asked {
    /// The documents that each name in it may mean.
    named: Vec<BTreeSet<DocId>>,
    /// The question with "it" for each name, and without the kind asked for.
    rest: String,
    /// The documents of the kind that it asks for.
    of_kind: BTreeSet<DocId>,
}

impl Asked {
    /// What the question `text` says, with `links` at `places`; none when it
    /// names no document. `kinds` has the entity types of the documents.
    pub fn read(
        text: &str,
        links: &[Link],
        places: &[Range<usize>],
        kinds: BTreeMap<DocId, String>,
    ) -> Option<Self> {
        let mut named: BTreeMap<&str, BTreeSet<DocId>> = BTreeMap::new();
        for link in links {
            if let (Some(mention), Some(doc)) = (&link.mention, &link.document) {
                named.entry(mention).or_default().insert(doc.clone());
            }
        }
        // Two names of one document are one.
        let named: BTreeSet<_> = named.into_values().collect();
        let all: BTreeSet<String> = kinds.values().cloned().collect();
        let (kind, asked) = asked_kinds(text, places, all.into_iter().collect())
            .map_or_else(Default::default, |(place, kinds)| (Some(place), kinds));
        let mut cuts: Vec<(&Range<usize>, &str)> = places.iter().map(|p| (p, "it")).collect();
        cuts.extend(kind.iter().map(|place| (place, "")));
        cuts.sort_by_key(|(place, _)| Reverse(place.start));
        let mut rest = text.to_string();
        for (place, by) in cuts {
            rest.replace_range(place.clone(), by);
        }
        let of_kind = kinds.into_iter().filter(|(_, kind)| asked.contains(kind));
        (!named.is_empty()).then(|| Self {
            named: named.into_iter().collect(),
            rest,
            of_kind: of_kind.map(|(doc, _)| doc).collect(),
        })
    }

    /// What the question says of what it names; none when it says nothing that
    /// could be a relationship.
    pub fn says(&self) -> Option<&str> {
        let said = words(&self.rest);
        let all_small = said.iter().all(|word| is_in(&SAYS_NOTHING, word));
        (!all_small).then_some(self.rest.as_str())
    }

    /// Which documents come first, by the relationships that hold at `at`.
    /// `vector` is that of what [`Self::says`] gives, and empty for none.
    pub fn order(
        &self,
        vector: &[f32],
        index: &Index,
        at: Option<Instant>,
        who: &Principal,
    ) -> Result<Order, StoreError> {
        let merged = index.merged(who)?;
        let meanings = index.meanings()?;
        let said = stems_and_of(&self.rest);
        let mut linked: BTreeMap<DocId, usize> = BTreeMap::new();
        let mut of_kind: BTreeMap<DocId, usize> = BTreeMap::new();
        for named in &self.named {
            // What was merged into a document is that document.
            let same = merged.keys().filter_map(|urn| {
                let into = DocId::parse(kept(&merged, urn)).ok()?;
                let doc = DocId::parse(urn).ok()?;
                named.contains(&into).then_some(doc)
            });
            let all: BTreeSet<DocId> = same.chain(named.iter().cloned()).collect();
            let mut ways = index.linked(&all, at, who)?;
            let any: BTreeSet<DocId> = ways.values().flatten().cloned().collect();
            for doc in any.intersection(&self.of_kind) {
                *of_kind.entry(doc.clone()).or_default() += 1;
            }
            // One that leads to nothing of the kind is not the one that is meant.
            if !any.is_disjoint(&self.of_kind) {
                ways.retain(|_, docs| !docs.is_disjoint(&self.of_kind));
            }
            let meant = meant(&said, vector, ways.keys().map(|(name, _)| name), &meanings);
            let stated = ways.iter().filter(|((name, _), _)| meant.contains(name));
            let stated: BTreeSet<&DocId> = stated.flat_map(|(_, docs)| docs).collect();
            for doc in stated {
                *linked.entry(doc.clone()).or_default() += 1;
            }
        }
        let mut order: BTreeMap<DocId, (usize, usize)> = BTreeMap::new();
        for (doc, names) in linked {
            order.entry(doc).or_default().0 = names;
        }
        for (doc, names) in of_kind {
            order.entry(doc).or_default().1 = names;
        }
        if order.is_empty() {
            return Ok(Order::default());
        }
        // A name that may mean several documents says of none that it is meant.
        for named in self.named.iter().filter(|named| named.len() == 1) {
            order.extend(named.iter().map(|doc| (doc.clone(), (usize::MAX, 0))));
        }
        Ok(Order(order))
    }
}

/// Those of `types` that a question is about: the ones whose own words are in
/// `said`, or else the ones that are closest to its `vector`, if close enough.
fn meant<'t>(
    said: &[String],
    vector: &[f32],
    types: impl Iterator<Item = &'t String>,
    meanings: &Meanings,
) -> BTreeSet<&'t String> {
    let types: BTreeSet<&String> = types.collect();
    let is_said = |name: &str| {
        let stems = stems_and_of(name.rsplit(':').next().unwrap_or(name));
        !stems.is_empty() && said.windows(stems.len()).any(|part| part == stems)
    };
    let own: BTreeSet<&String> = types.iter().copied().filter(|name| is_said(name)).collect();
    if !own.is_empty() {
        return own;
    }
    let close = |name: &String| {
        let each = meanings.get(name)?.values();
        let each = each.map(|text| cosine(vector, text));
        each.max_by(f32::total_cmp)
    };
    let close: Vec<(&String, f32)> = types
        .into_iter()
        .filter(|name| *name != GENERAL)
        .filter_map(|name| Some((name, close(name)?)))
        .collect();
    let most = close.iter().map(|(_, close)| *close).max_by(f32::total_cmp);
    let least = most.filter(|most| *most >= CLOSE).map(|most| most - ALIKE);
    let near = close
        .into_iter()
        .filter(|(_, close)| least.is_some_and(|least| *close >= least));
    near.map(|(name, _)| name).collect()
}

/// How many names each document is related to as the question says, and to how
/// many in any way if it is of the kind asked for; the most for one that is named
/// itself.
#[derive(Default)]
pub struct Order(pub BTreeMap<DocId, (usize, usize)>);

impl Order {
    /// Puts the documents that are named first, and then those that are related
    /// as the question says to what is named, with the most names first, and then
    /// those of the kind that are related to it in any way. Otherwise they keep
    /// their order.
    pub fn apply(&self, documents: &mut [Candidate]) {
        documents.sort_by_key(|found| Reverse(self.0.get(&found.doc).copied().unwrap_or_default()));
    }

    /// Whether it puts `doc` before those that it says nothing about.
    pub fn prefers(&self, doc: &DocId) -> bool {
        self.0.get(doc).is_some_and(|names| *names > (0, 0))
    }
}

/// The words after which a question says the kind that it asks for.
const ASKING: [&str; 16] = [
    "which", "what", "whose", "list", "show", "name", "find", "give", "looking", "many", "there",
    "any", "all", "every", "each", "most",
];
/// The words that may be between those and the kind.
const BETWEEN: [&str; 34] = [
    "a",
    "an",
    "the",
    "of",
    "for",
    "me",
    "us",
    "our",
    "is",
    "are",
    "was",
    "were",
    "other",
    "these",
    "those",
    "one",
    "two",
    "kind",
    "kinds",
    "type",
    "types",
    "single",
    "specific",
    "different",
    "larger",
    "broader",
    "bigger",
    "smaller",
    "main",
    "new",
    "old",
    "current",
    "existing",
    "parent",
];

/// Those of `kinds` that `text` asks for: "which systems", "is there a policy".
/// It may say the whole name of a kind or the last words of it, as "capability"
/// may be a `business-capability`. The noun right before a name belongs to it:
/// "what is the policy A".
fn asked_kinds(
    text: &str,
    places: &[Range<usize>],
    kinds: Vec<String>,
) -> Option<(Range<usize>, BTreeSet<String>)> {
    let said = words(text);
    let is_name = |at: usize| {
        let start = said.get(at).map(|word| word.place.start);
        start.is_some_and(|start| places.iter().any(|place| place.contains(&start)))
    };
    let is_asked = |at: usize| {
        // "A's policy" is the policy of A.
        let is_possessive = |n: usize| said.get(n).is_some_and(|word| word.text == "s");
        let mut owner = false;
        let mut before = said[..at].iter().enumerate().rev();
        let nearest = before.find(|(n, word)| {
            owner = is_name(*n) && (owner || is_possessive(n + 1));
            !(owner || is_possessive(*n) || (!is_name(*n) && is_in(&BETWEEN, word)))
        });
        nearest.is_some_and(|(n, word)| !is_name(n) && is_in(&ASKING, word))
    };
    let names: Vec<(Vec<String>, String)> = kinds
        .into_iter()
        .map(|kind| {
            let name = words(kind.rsplit(':').next().unwrap_or(&kind)).into_iter();
            (name.map(|word| word.text).collect(), kind)
        })
        .collect();
    // How many words of the kind's name there are at a place.
    let length = |at: usize, name: &[String]| {
        (1..=name.len()).rev().find(|count| {
            let here = said.get(at..at + count).unwrap_or_default();
            let last = &name[name.len() - count..];
            here.len() == *count
                && here.iter().zip(last).all(|(a, b)| is_same(&a.text, b))
                && !(at..=at + count).any(is_name)
        })
    };
    let at_place = |at: usize| {
        let found = names.iter().filter_map(|(name, kind)| {
            let count = length(at, name)?;
            Some((count, kind))
        });
        let found: Vec<(usize, &String)> = found.collect();
        let most = found.iter().map(|(count, _)| *count).max()?;
        let longest = found.into_iter().filter(|(count, _)| *count == most);
        let place = said[at].place.start..said[at + most - 1].place.end;
        Some((place, longest.map(|(_, kind)| kind.clone()).collect()))
    };
    let mut asked = (0..said.len()).filter(|at| is_asked(*at));
    asked.find_map(at_place)
}

fn is_in(words: &[&str], word: &Word) -> bool {
    words.contains(&word.text.as_str())
}

/// Whether two nouns are the same, or one is the plural of the other.
fn is_same(a: &str, b: &str) -> bool {
    a == b || is_plural(a, b) || is_plural(b, a)
}

/// Whether `many` is the plural of `one`, by its ending.
fn is_plural(many: &str, one: &str) -> bool {
    let ends = |from: &str, into: &str| {
        let rest = one.strip_suffix(from);
        rest.is_some_and(|rest| many.strip_prefix(rest) == Some(into))
    };
    ends("", "s") || ends("", "es") || ends("y", "ies") || ends("is", "es")
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [&str; 7] = [
        "business-capability",
        "capability-assessment",
        "ea:policy",
        "system",
        "process",
        "api-gateway",
        "status",
    ];

    fn kinds(text: &str, name: &str) -> Vec<String> {
        let place = text.find(name).map(|at| at..at + name.len());
        let places: Vec<Range<usize>> = place.into_iter().collect();
        let all = KINDS.map(str::to_string).to_vec();
        let asked = asked_kinds(text, &places, all);
        asked.map_or_else(Vec::new, |(_, kinds)| kinds.into_iter().collect())
    }

    #[test]
    fn the_kind_is_what_the_question_asks_for() {
        for (text, expected) in [
            ("Which policy is A1 under?", "ea:policy"),
            ("What policies and systems has A1?", "ea:policy"),
            ("Which capability needs A1?", "business-capability"),
            (
                "Which business capabilities need A1?",
                "business-capability",
            ),
            (
                "Which capability assessment has A1?",
                "capability-assessment",
            ),
            ("Which processes use A1?", "process"),
            ("Which of the gateways use A1?", "api-gateway"),
            ("What statuses has A1?", "status"),
            ("What larger capability is A1 in?", "business-capability"),
            ("Is there a policy for A1?", "ea:policy"),
            ("How many systems use A1?", "system"),
            ("Which of A1's systems are old?", "system"),
            ("What is A1’s policy?", "ea:policy"),
            ("I'm looking for the system behind A1.", "system"),
            ("A1 is under what policy?", "ea:policy"),
            // Said of the name, and not asked for.
            ("What is the policy A1?", ""),
            ("What does the A1 policy require?", ""),
            ("Which A1 policy is it?", ""),
            // Not asked for.
            ("How does A1 process refunds?", ""),
            ("What does A1 process?", ""),
            ("Which teams process A1?", ""),
            ("Which team processes A1?", ""),
            ("Does A1 need a system?", ""),
            ("Why is a system slow with A1?", ""),
            ("What is A1?", ""),
        ] {
            let found = kinds(text, "A1").join(" ");
            assert_eq!(found, expected, "{text}");
        }
        // Not in a name.
        assert!(kinds("What is the Policy Desk?", "Policy Desk").is_empty());
    }
}
