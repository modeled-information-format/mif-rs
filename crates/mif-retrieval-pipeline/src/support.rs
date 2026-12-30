//! Whether the relationships that a question states are there (design,
//! "Abstention").

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use mif_retrieval_core::{DocId, Edge, Instant, Window};
use mif_retrieval_store::RankSource;

use crate::Link;
use crate::links::words;
use crate::phrases::{self, Phrase, Way};

/// How many relationships apart two documents may be and still be connected.
const MAX_HOPS: usize = 3;
/// The types by which one thing is the source of another, whether an author
/// writes a relationship or provenance says it.
const SOURCES: [&str; 4] = ["derived-from", "derives", "was-derived-from", "source-of"];
/// Those of them that lead from the source to what came of it.
const FROM_SOURCE: [&str; 2] = ["derives", "source-of"];
/// Words that say nothing of which relationship is meant.
pub const SMALL: [&str; 17] = [
    "a", "an", "and", "at", "both", "by", "for", "from", "in", "into", "of", "on", "or", "the",
    "to", "with", "as",
];
/// Words that would be a type's without their endings: "us" is not "uses".
const NOT_A_VERB: &str = "us";

/// What a question says of a document that it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stated {
    /// The documents that the name may mean.
    documents: BTreeSet<DocId>,
    /// The relationship types that the words before the name may mean, and
    /// which way they lead; none when they mean no type in use.
    types: BTreeSet<(String, Way)>,
}

/// What the question `text` says of each document that it names, in order.
/// `links` are at `places`, `types` are the relationship types in use, and
/// `phrases` the ordinary words for them.
pub fn stated(
    text: &str,
    links: &[Link],
    places: &[Range<usize>],
    types: &[&str],
    phrases: &[Phrase<'_>],
) -> Vec<Stated> {
    // With one of the sources in use, the words of each of them say it.
    let is_source = |name: &&str| SOURCES.contains(name);
    let sources = SOURCES.iter().filter(|_| types.iter().any(is_source));
    let types: BTreeSet<&str> = types.iter().chain(sources).copied().collect();
    let types: Vec<(Vec<String>, &str)> = types
        .iter()
        .map(|name| (stems(name.rsplit(':').next().unwrap_or(name)), *name))
        .filter(|(stems, _)| !stems.is_empty())
        .collect();
    let mut all: Vec<Stated> = Vec::new();
    let mut from = 0;
    for place in places {
        let between = text.get(from..place.start).unwrap_or_default();
        from = place.end;
        let said = stems(between);
        // A noun may stand before the name: "conflicts with the policy A".
        let before = said.split_last().map_or(&[][..], |(_, before)| before);
        let ends = types
            .iter()
            .filter(|(stems, _)| said.ends_with(stems) || before.ends_with(stems));
        // The longest, so that "part of the hub" is not "part of".
        let most = ends.clone().map(|(stems, _)| stems.len()).max();
        let mut worded = phrases::said(between, phrases);
        if most > Some(worded.weight) {
            worded.types.clear();
        }
        // A phrase says the direction, which the same words as a name do not.
        let is_worded = |name: &str| {
            let mut held = worded.types.iter().map(|(held, _)| *held);
            held.any(|held| held == name) || worded.inverses.iter().any(|held| held == name)
        };
        let longest = most.max((!worded.types.is_empty()).then_some(worded.weight));
        let meant = ends.filter(|(stems, name)| Some(stems.len()) == longest && !is_worded(name));
        let mut meant: BTreeSet<(String, Way)> = meant
            .map(|(_, name)| ((*name).to_string(), Way::Either))
            .collect();
        let worded = worded.types.into_iter();
        meant.extend(worded.map(|(name, way)| (name.to_string(), way)));
        let leads = |name: &str, way: Way| {
            if FROM_SOURCE.contains(&name) {
                way.reversed()
            } else {
                way
            }
        };
        let sources = meant
            .iter()
            .filter(|(name, _)| SOURCES.contains(&name.as_str()));
        let sources: Vec<Way> = sources.map(|(name, way)| leads(name, *way)).collect();
        for way in sources {
            meant.extend(SOURCES.map(|name| (name.to_string(), leads(name, way))));
        }
        let alike = words(between)
            .iter()
            .all(|w| ["and", "or"].contains(&w.text.as_str()));
        if let Some(before) = all.last().filter(|_| alike) {
            // "conflicts with A and B" says the same of both.
            meant.clone_from(&before.types);
        }
        let mention = text.get(place.clone());
        let named = links
            .iter()
            .filter(|link| link.mention.as_deref() == mention);
        all.push(Stated {
            documents: named.filter_map(|link| link.document.clone()).collect(),
            types: meant,
        });
    }
    all.retain(|stated| !stated.documents.is_empty());
    all
}

/// The words of `text` that say something, without their endings.
pub fn stems(text: &str) -> Vec<String> {
    let words = words(text).into_iter().map(|word| word.text);
    let words = words.filter(|word| !SMALL.contains(&word.as_str()) && word != NOT_A_VERB);
    words.map(|word| stem(&word)).collect()
}

/// The [`stems`] of `text`, and its "of"s: a "part of" it is not any part.
pub fn stems_and_of(text: &str) -> Vec<String> {
    let all = words(text).into_iter().flat_map(|word| {
        let of = word.text == "of";
        if of {
            vec![word.text]
        } else {
            stems(&word.text)
        }
    });
    all.collect()
}

/// `word` without the ending of a verb's form, so that "serves" and "served"
/// are one.
pub fn stem(word: &str) -> String {
    let endings = ["ing", "ed", "es", "s", "e"].into_iter();
    let cut = endings
        // "address" has no ending, and "addresses" has.
        .filter(|ending| *ending != "s" || !word.ends_with("ss"))
        .filter_map(|ending| word.strip_suffix(ending))
        .find(|rest| rest.chars().count() >= 2);
    let cut = cut.unwrap_or(word);
    cut.strip_suffix('y')
        .map_or_else(|| cut.to_string(), |rest| format!("{rest}i"))
}

/// Whether what `stated` says is there in `source` at `at`: each relationship
/// it states of a document, and for two documents that are named one after
/// the other, a document that has both. Unless a type is stated of each, a
/// relationship between the two will do, and when none is stated of either, a
/// way from one to the other.
pub fn is_there(stated: &[Stated], source: &RankSource, at: Option<Instant>) -> bool {
    let near = Near::new(source, stated, at);
    let each: Vec<BTreeSet<&DocId>> = stated.iter().map(|s| near.of(s)).collect();
    let alone = stated.iter().zip(&each);
    if alone
        .into_iter()
        .any(|(stated, near)| !stated.types.is_empty() && near.is_empty())
    {
        return false;
    }
    let pairs = stated.windows(2).zip(each.windows(2));
    pairs.into_iter().all(|(stated, each)| {
        let ([one, other], [near_one, near_other]) = (stated, each) else {
            return true;
        };
        // "uses A and uses B" asks for one thing that does both, which a
        // relationship between A and B is not.
        let untyped = one.types.is_empty() || other.types.is_empty();
        !near_one.is_disjoint(near_other)
            || (untyped
                && (near_one.iter().any(|doc| other.documents.contains(*doc))
                    || near_other.iter().any(|doc| one.documents.contains(*doc))))
            || (one.types.is_empty() && other.types.is_empty() && near.connects(one, other))
    })
}

/// A relationship of a document: its type, whether it leads to the document or
/// starts there, and the other document.
type OneNear<'s> = (&'s str, Way, &'s DocId);

/// The relationships of each document.
struct Near<'s>(BTreeMap<&'s DocId, Vec<OneNear<'s>>>);

impl<'s> Near<'s> {
    fn new(source: &'s RankSource, stated: &[Stated], at: Option<Instant>) -> Self {
        let holds = |window: &Window| at.is_none_or(|at| window.contains(at));
        let docs = source.docs.iter().filter(|doc| {
            // What is named counts whatever its dates.
            let named = || stated.iter().any(|s| s.documents.contains(&doc.id));
            holds(&doc.window()) || named()
        });
        let docs: BTreeSet<&DocId> = docs.map(|doc| &doc.id).collect();
        let mut near: BTreeMap<&DocId, Vec<OneNear<'_>>> = BTreeMap::new();
        let ends = |edge: &'s Edge| {
            let window = Window {
                from: edge.valid_from,
                until: edge.valid_until,
            };
            let ends = edge.dst.as_ref().map(|dst| (&edge.src, dst));
            ends.filter(|(a, b)| holds(&window) && docs.contains(a) && docs.contains(b))
        };
        for edge in &source.edges {
            if let Some((a, b)) = ends(edge) {
                let edge_type = edge.edge_type.as_str();
                near.entry(a).or_default().push((edge_type, Way::From, b));
                near.entry(b).or_default().push((edge_type, Way::To, a));
            }
        }
        Self(near)
    }

    fn all(&self, doc: &DocId) -> &[OneNear<'s>] {
        self.0.get(doc).map_or(&[], Vec::as_slice)
    }

    /// The documents with a relationship to those of `stated`, of its types
    /// when it states any.
    fn of(&self, stated: &Stated) -> BTreeSet<&'s DocId> {
        let near = stated.documents.iter().flat_map(|doc| self.all(doc));
        let is_meant = |edge_type: &str, leads: Way| {
            let mut types = stated.types.iter();
            types.any(|(name, way)| name == edge_type && (*way == Way::Either || *way == leads))
        };
        near.filter(|(name, leads, _)| stated.types.is_empty() || is_meant(name, *leads))
            .map(|(_, _, doc)| *doc)
            .collect()
    }

    /// Whether a way of at most [`MAX_HOPS`] relationships leads from a document
    /// of `one` to one of `other`.
    fn connects(&self, one: &Stated, other: &Stated) -> bool {
        let mut seen: BTreeSet<&DocId> = one.documents.iter().collect();
        for _ in 0..MAX_HOPS {
            let next = seen.iter().flat_map(|doc| self.all(doc));
            let next: Vec<&DocId> = next.map(|(_, _, doc)| *doc).collect();
            seen.extend(next);
        }
        other.documents.iter().any(|doc| seen.contains(doc))
    }
}

#[cfg(test)]
mod tests {
    use mif_retrieval_store::LinkPhrases;

    use super::*;
    use crate::links::words;

    const TYPES: [&str; 8] = [
        "ferry:led-by",
        "uses",
        "used-by",
        "part-of",
        "part-of-hub",
        "derived-from",
        "supplied-by",
        "source-of",
    ];

    fn id(n: usize) -> DocId {
        DocId::parse(&format!("00000000-0000-4000-8000-{n:012}")).unwrap()
    }

    /// What `text` says of A, B, and C, which are the documents 1, 2, and 3.
    fn said(text: &str) -> Vec<Stated> {
        let names = ["a1", "b1", "c1"];
        let places: Vec<Range<usize>> = words(text)
            .into_iter()
            .filter(|word| names.contains(&word.text.as_str()))
            .map(|word| word.place)
            .collect();
        let links: Vec<Link> = names
            .iter()
            .zip(1..)
            .map(|(name, n)| Link {
                mention: Some((*name).to_string()),
                entity: id(n).to_string(),
                document: Some(id(n)),
                tier: 1,
            })
            .collect();
        let texts = |text: &str| vec![text.to_string()];
        let holds = LinkPhrases::from([
            (
                "derived-from".to_string(),
                (texts("is based on"), texts("is the basis of")),
            ),
            (
                "uses".to_string(),
                (texts("relies on"), texts("is relied on by")),
            ),
        ]);
        let inverses = [("uses", "used-by"), ("used-by", "uses")];
        let inverses = inverses.map(|(a, b)| (a.to_string(), b.to_string())).into();
        let phrases = phrases::phrases(&holds, &TYPES, &inverses);
        stated(text, &links, &places, &TYPES, &phrases)
    }

    #[test]
    fn the_words_before_a_name_say_its_relationship() {
        let types = |text: &str| -> Vec<Vec<String>> {
            let all = said(text).into_iter();
            let names = |stated: Stated| stated.types.into_iter().map(|(name, _)| name).collect();
            all.map(names).collect()
        };
        let both = ["used-by", "uses"];
        assert_eq!(types("What relies on a1 or b1?"), [["uses"], ["uses"]]);
        assert_eq!(types("What is used by a1?"), [both]);
        // "both A and B", and a noun before the name.
        assert_eq!(types("Who uses both a1 and b1?"), [both, both]);
        assert_eq!(types("Who uses the tool a1?"), [both]);
        // Not what is said of another thing.
        assert!(types("Who uses the tool that came with a1?")[0].is_empty());
        assert!(types("What does a1 use?")[0].is_empty());
        // The longest, and any form of a verb.
        assert_eq!(types("What is part of the hub a1?"), [["part-of-hub"]]);
        assert_eq!(types("Who supplies a1?"), [["supplied-by"]]);
        assert_eq!(
            types("What is the source of a1?"),
            [SOURCES
                .map(str::to_string)
                .into_iter()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()]
        );
    }

    /// 4 uses 1 and is led by 2; 5 uses 3, which 4 is derived from.
    fn source() -> RankSource {
        let edges = [
            (4, "uses", 1),
            (4, "ferry:led-by", 2),
            (5, "uses", 3),
            (4, "derived-from", 3),
        ];
        let edge = |(src, edge_type, dst): (usize, &str, usize)| Edge {
            origin_doc: id(src),
            src: id(src),
            dst: Some(id(dst)),
            dst_raw: String::new(),
            edge_type: edge_type.to_string(),
            strength: 1.0,
            origin: mif_retrieval_core::EdgeOrigin::Relationship,
            role: None,
            derived: false,
            ord: 0,
            valid_from: None,
            valid_until: None,
            metadata: serde_json::Value::Null,
        };
        let doc = |n| mif_retrieval_store::GraphDoc {
            id: id(n),
            source: String::new(),
            title: None,
            namespace: None,
            concept_type: None,
            entity_type: None,
            created: None,
            modified: None,
            recorded_at: None,
            valid_from: None,
            valid_until: None,
            lapses_at: None,
        };
        RankSource {
            docs: (1..=6).map(doc).collect(),
            edges: edges.into_iter().map(edge).collect(),
            ..RankSource::default()
        }
    }

    #[test]
    fn what_is_stated_must_be_there() {
        let source = source();
        for (text, expected) in [
            ("What uses a1?", true),
            ("What supplies a1?", false),
            ("What is a1?", true),
            // 4 relies on 1, and not the other way round.
            ("What relies on a1?", true),
            ("What is relied on by a1?", false),
            // The words of the type itself still count both ways.
            ("What is used by a1?", true),
            // 4 came of 3, by whichever type of the source it is written.
            ("What is based on c1?", true),
            ("What is the basis of c1?", false),
            // One document has both.
            ("What uses a1 and is led by b1?", true),
            ("What uses a1 and uses c1?", false),
            // Nothing is said of B, so any relationship counts.
            ("What uses a1 for b1?", true),
            ("How are a1 and c1 connected?", true),
            ("What came of a1, b1 and c1?", true),
        ] {
            assert_eq!(is_there(&said(text), &source, None), expected, "{text}");
        }
        assert!(is_there(&[], &source, None));

        let mut later = source;
        let day = |text: &str| Some(Instant::parse(text).unwrap());
        later.edges[0].valid_from = day("2026-01-01");
        let stated = said("What uses a1?");
        assert!(!is_there(&stated, &later, day("2025-01-01")));
        assert!(is_there(&stated, &later, day("2026-02-01")));
        // What is named counts whatever its dates, and what it leads to not.
        later.docs[0].valid_until = day("2020-01-01");
        assert!(is_there(&stated, &later, day("2026-02-01")));
        later.docs[3].valid_until = day("2020-01-01");
        assert!(!is_there(&stated, &later, day("2026-02-01")));
    }
}
