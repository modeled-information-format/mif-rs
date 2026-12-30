//! The ordinary words for relationships, as an ontology gives them, compared
//! with those before a name (design, "Ordinary words for a relationship").

use std::collections::BTreeMap;
use std::ops::Range;

use mif_retrieval_store::LinkPhrases;

use crate::links::words;
use crate::support::{SMALL, stem};

/// Words that change nothing, wherever they stand.
const LEFT_OUT: [&str; 5] = ["a", "an", "the", "both", "either"];
/// The forms of the verbs that help others. Each counts as the first of its row.
const HELPERS: [&[&str]; 3] = [
    &["be", "am", "are", "been", "being", "is", "was", "were"],
    &["have", "had", "has", "having"],
    &["do", "did", "does", "doing", "done"],
];
/// Words besides the small ones that are no noun: in "runs under A", "runs" is
/// not said of A.
const NO_NOUN: [&str; 34] = [
    "about", "above", "across", "after", "against", "along", "among", "around", "before", "behind",
    "below", "beneath", "beside", "between", "beyond", "down", "during", "inside", "near", "off",
    "onto", "out", "outside", "over", "since", "through", "toward", "towards", "under", "until",
    "up", "upon", "within", "without",
];
const BE: &str = HELPERS[0][0];

/// Which way a relationship leads, seen from the document that is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    /// It may start at the document or lead to it.
    Either,
    /// It leads to the document.
    To,
    /// It starts at the document.
    From,
}

impl Way {
    /// The way of the inverse of a relationship that leads this way.
    pub const fn reversed(self) -> Self {
        match self {
            Self::Either => Self::Either,
            Self::To => Self::From,
            Self::From => Self::To,
        }
    }
}

/// A word as it is compared.
#[derive(Debug, Clone)]
struct Spoken {
    /// The word without the ending of a verb's form.
    stem: String,
    /// The whole word where its ending may be none: "need" is not "ne".
    whole: Option<String>,
    /// Whether it ends as a past form: "is stored" is not "stores".
    past: bool,
    /// Where it is in its text.
    place: Range<usize>,
}

fn spoken(text: &str) -> Vec<Spoken> {
    let words = words(text).into_iter();
    let words = words.filter(|word| !LEFT_OUT.contains(&word.text.as_str()));
    let each = words.map(|found| {
        let word = found.text;
        let helper = HELPERS.iter().find(|row| row.contains(&word.as_str()));
        let stem = match helper {
            Some(row) => row[0].to_string(),
            None if SMALL.contains(&word.as_str()) => word.clone(),
            None => stem(&word),
        };
        Spoken {
            stem,
            past: word.ends_with("ed") && !word.ends_with("eed"),
            whole: word.ends_with("eed").then_some(word),
            place: found.place,
        }
    });
    each.collect()
}

fn is_same(one: &Spoken, other: &Spoken) -> bool {
    one.stem == other.stem
        || one.whole.as_ref() == Some(&other.stem)
        || other.whole.as_ref() == Some(&one.stem)
}

fn is_helper(word: &Spoken) -> bool {
    HELPERS.iter().any(|row| row[0] == word.stem)
}

fn says_nothing(word: &Spoken) -> bool {
    is_helper(word) || SMALL.contains(&word.stem.as_str())
}

/// One phrase of a relationship type in use.
#[derive(Debug)]
pub struct Phrase<'t> {
    words: Vec<Spoken>,
    /// Whether the words also count without the "is" that they begin with.
    short: bool,
    name: &'t str,
    /// The type that says the same the other way round, if there is one.
    inverse: Option<String>,
    way: Way,
}

impl Phrase<'_> {
    /// How many words it has, not counting the "is" that it may begin with.
    fn len(&self) -> usize {
        let is = self.words.first().is_some_and(|word| word.stem == BE);
        self.words.len() - usize::from(is)
    }
}

/// The phrases of `types` among those that the index `holds`, which has these
/// `inverses` of types.
pub fn phrases<'t>(
    holds: &LinkPhrases,
    types: &[&'t str],
    inverses: &BTreeMap<String, String>,
) -> Vec<Phrase<'t>> {
    let mut all = Vec::new();
    for name in types {
        // An ontology may leave the prefix out that a document writes.
        let short = name.rsplit(':').next().unwrap_or(name);
        let Some((forward, backward)) = holds.get(*name).or_else(|| holds.get(short)) else {
            continue;
        };
        let read = |texts: &[String]| -> Vec<Vec<Spoken>> {
            let texts = texts.iter().map(|text| spoken(text));
            texts.filter(|words| !words.is_empty()).collect()
        };
        let (forward, backward) = (read(forward), read(backward));
        for (way, own, others) in [
            (Way::To, &forward, &backward),
            (Way::From, &backward, &forward),
        ] {
            all.extend(own.iter().map(|words| Phrase {
                words: words.clone(),
                short: stays_clear(words, others),
                name,
                inverse: inverses.get(*name).cloned(),
                way,
            }));
        }
    }
    all
}

/// Whether `words` say as much without the "is" that they begin with: "done
/// by", but not "in", and not "stored in" if the `others`, which read the other
/// way, have "stores in".
fn stays_clear(words: &[Spoken], others: &[Vec<Spoken>]) -> bool {
    let Some((first, rest)) = words.split_first() else {
        return false;
    };
    let is_alike = |other: &Vec<Spoken>| {
        other.len() == rest.len() && other.iter().zip(rest).all(|(a, b)| is_same(a, b))
    };
    let says = rest.iter().any(|word| !SMALL.contains(&word.stem.as_str()));
    first.stem == BE && says && !others.iter().any(is_alike)
}

/// What the phrases before a name say.
#[derive(Debug, Default)]
pub struct Said<'t> {
    /// The relationship types, each with the way it leads.
    pub types: Vec<(&'t str, Way)>,
    /// The inverses of these types.
    pub inverses: Vec<String>,
    /// How many of the words of the phrase say something.
    pub weight: usize,
    /// Where the words of the phrase are.
    pub place: Option<Range<usize>>,
}

/// What the text `before` a name says by one of `phrases`: the longest that it
/// ends with. A noun may stand between: "is owned by the clerk A".
pub fn said<'t>(before: &str, phrases: &[Phrase<'t>]) -> Said<'t> {
    let whole = spoken(before);
    // The "by" of "is stored by" is no noun: without it the words are "stores".
    let noun = whole
        .split_last()
        .filter(|(last, _)| !says_nothing(last) && !NO_NOUN.contains(&last.stem.as_str()))
        .map(|(_, rest)| rest);
    let place = |phrase: &Phrase<'t>| {
        let is_said = |said: &[Spoken]| {
            let short = || ends_with(said, &phrase.words[1..]).filter(|_| phrase.short);
            ends_with(said, &phrase.words).or_else(short)
        };
        is_said(&whole).or_else(|| noun.and_then(is_said))
    };
    let fitting = phrases.iter();
    let fitting: Vec<_> = fitting.filter_map(|p| Some((p, place(p)?))).collect();
    let most = fitting.iter().map(|(phrase, _)| phrase.len()).max();
    let mut found = Said::default();
    for (phrase, place) in fitting {
        if Some(phrase.len()) == most {
            found.types.push((phrase.name, phrase.way));
            found.inverses.extend(phrase.inverse.clone());
            let weight = phrase.words.iter().filter(|word| !says_nothing(word));
            found.place = Some(place);
            found.weight = found.weight.max(weight.count()).max(1);
        }
    }
    found
}

/// The places in `text` of the phrases before the names at `places`.
pub fn phrase_places(
    text: &str,
    places: &[Range<usize>],
    phrases: &[Phrase<'_>],
) -> Vec<Range<usize>> {
    let mut from = 0;
    let mut found = Vec::new();
    for place in places {
        let start = from;
        from = place.end;
        let before = text.get(start..place.start).unwrap_or_default();
        let said = said(before, phrases).place;
        found.extend(said.map(|at| start + at.start..start + at.end));
    }
    found
}

/// Where `phrase` is at the end of `said`, if it is there. "Is stored" is the
/// other way round than "stores", also where no phrase says it.
fn ends_with(said: &[Spoken], phrase: &[Spoken]) -> Option<Range<usize>> {
    let (before, end) = said.split_at_checked(said.len().checked_sub(phrase.len())?)?;
    if !end.iter().zip(phrase).all(|(a, b)| is_same(a, b)) {
        return None;
    }
    let place = end.first()?.place.start..end.last()?.place.end;
    let is_passive = before.last().is_some_and(|word| word.stem == BE)
        && end.first().is_some_and(|word| word.past);
    (!is_passive || phrase.first()?.past).then_some(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holds() -> LinkPhrases {
        let texts = |all: &[&str]| all.iter().map(|text| (*text).to_string()).collect();
        let each = [
            ("stored-in", texts(&["is stored in"]), texts(&["stores"])),
            (
                "tended-by",
                texts(&["is looked after by"]),
                texts(&["looks after", "is the keeper of"]),
            ),
            ("near", texts(&["is next to"]), Vec::new()),
            ("moored-at", texts(&["is moored at"]), texts(&["moors at"])),
            ("feeds", texts(&["feeds"]), Vec::new()),
            ("feeds-first", texts(&["feeds in the morning"]), Vec::new()),
            ("heats", texts(&["warms"]), texts(&["warms"])),
            ("watched-by", texts(&["is kept by"]), Vec::new()),
            ("guarded-by", texts(&["kept by"]), Vec::new()),
        ];
        let each = each.into_iter();
        each.map(|(name, forward, backward)| (name.to_string(), (forward, backward)))
            .collect()
    }

    fn of(before: &str) -> Vec<(&'static str, Way)> {
        const TYPES: [&str; 9] = [
            "stored-in",
            "pond:tended-by",
            "near",
            "moored-at",
            "feeds",
            "feeds-first",
            "heats",
            "watched-by",
            "guarded-by",
        ];
        let holds = holds();
        said(before, &phrases(&holds, &TYPES, &BTreeMap::new())).types
    }

    #[test]
    fn the_words_before_a_name_say_which_way_a_relationship_leads() {
        let tended = "pond:tended-by";
        for (before, expected) in [
            // The same verb, and only "is" and "by" say the direction.
            ("Who looks after ", vec![(tended, Way::From)]),
            ("What is looked after by ", vec![(tended, Way::To)]),
            (
                "Which ponds are looked after by the ",
                vec![(tended, Way::To)],
            ),
            ("Which pond looked after by ", vec![(tended, Way::To)]),
            ("Who has looked after ", vec![(tended, Way::From)]),
            ("Who is looking after ", vec![(tended, Way::From)]),
            (
                "What is looked after by the gardener ",
                vec![(tended, Way::To)],
            ),
            ("Who looks after the pond ", vec![(tended, Way::From)]),
            ("Who is the keeper of ", vec![(tended, Way::From)]),
            ("What stores ", vec![("stored-in", Way::From)]),
            ("What is stored in ", vec![("stored-in", Way::To)]),
            // Nobody listed "is stored by", which is not "stores".
            ("What is stored by ", vec![]),
            ("What is stored ", vec![]),
            // "Is" may be left out only where the other way does not say the rest.
            ("What is moored at ", vec![("moored-at", Way::To)]),
            ("What moors at ", vec![("moored-at", Way::From)]),
            ("What stands next to ", vec![("near", Way::To)]),
            // The longest holds, and the same words both ways say no way.
            ("Who feeds in the morning ", vec![("feeds-first", Way::To)]),
            ("Who feeds ", vec![("feeds", Way::To)]),
            (
                "What warms ",
                vec![("heats", Way::To), ("heats", Way::From)],
            ),
            ("Which ponds feed ", vec![("feeds", Way::To)]),
            // Only a noun may stand between, and "under" is none.
            ("What feeds the duck ", vec![("feeds", Way::To)]),
            ("What feeds under ", vec![]),
            // An "is" that a phrase begins with does not make it longer.
            (
                "What is kept by ",
                vec![("watched-by", Way::To), ("guarded-by", Way::To)],
            ),
            ("What is ", vec![]),
            ("", vec![]),
        ] {
            assert_eq!(of(before), expected, "{before}");
        }
    }
}
