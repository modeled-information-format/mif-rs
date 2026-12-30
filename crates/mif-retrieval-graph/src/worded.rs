//! Numbers in words, such as "thirty-four". The plugin reads none, so its own
//! checks do not use these.

use std::ops::Range;
use std::sync::LazyLock;

use crate::claims::FILE_NAME;
use crate::pattern::Pattern;

const UP_TO_NINETEEN: [&str; 19] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 8] = [
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const SCALES: &str = "hundred|thousand|million|billion|trillion";
/// What makes another number of the words beside it.
const OTHERS: &str = "dozen|point|hundredth|thousandth";
const ORDINALS: &str =
    "first|second|third|fourth|fifth|sixth|seventh|eighth|ninth|tenth|eleventh|twelfth";

/// Words of numbers that belong together, with "and" only after a scale, so
/// that "ten and twenty" are two numbers.
static RUN: LazyLock<Pattern> = LazyLock::new(|| {
    let (small, tens) = (UP_TO_NINETEEN.join("|"), TENS.join("|"));
    let word = format!("(?:{small}|{tens}|{SCALES}|{OTHERS}|{ORDINALS})");
    let part = format!(r"(?:(?:{SCALES})\s+and\s+{word}|{word})");
    Pattern::new(&format!(
        r"(?i)\b{part}(?:[\s\-\u{{2010}}\u{{2011}}]+{part})*\b"
    ))
});
/// An ordinal that only comes before a number, as in "the first fifty".
static ORDINAL: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(&format!(r"(?i)^(?:{ORDINALS})\s+(?=\p{{L}})")));
/// The time that ends "a thirty second pause". After "the" it is an ordinal.
static SECOND: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"(?i)[\s\-\x{2010}\x{2011}]+second$"));
static ONE_OF: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"(?i)\b(?:an?|each|every)\s+$"));
static FILE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(FILE_NAME));
/// What makes a compound of the word before it, as in "one-page".
static COMPOUND: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^[\-\x{2010}\x{2011}]\p{L}"));
/// Words that are one number: one above ninety-nine, or a year such as
/// "nineteen ninety-five".
static LARGER: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(&format!(
        r"(?i)\b(?:{SCALES}|point)\b|^(?:\p{{L}}+teen|twenty)\s+(?:ten|eleven|twelve|\p{{L}}+(?:teen|ty))\b"
    ))
});
/// What joins the numbers after a locator, as in "pages ten and twelve".
static JOINED: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"(?i)^\s*(?:to|and|or|,|[\-–/])\s*$"));
/// What a number is of, so that it does not belong to the locator before it, as
/// in "step three and twelve boats".
static OF: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"(?i)^\s+(?!(?:of|in|on|and|or|to)\b)\p{L}"));
static UNIT: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"(?i)^[\s\-\x{2010}\x{2011}]*(?:%|per\s?cent\b)"));
static CLOCK: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"(?i)^\s+o['’]clock\b"));
/// What a number after it only points to, as "page" does.
static LOCATOR: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(
        r"(?i)\b(?:lines?|rows?|slides?|pages?|sections?|chapters?|steps?|figures?|tables?|appendix|phases?|versions?|levels?)\s+$",
    )
});

/// A number from 1 to 99 that is written in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worded {
    /// The number.
    pub value: u32,
    /// Where its words are.
    pub place: Range<usize>,
    /// Whether it is a percentage.
    unit: bool,
}

/// The numbers from 1 to 99 that `text` has in words. A larger number, an
/// ordinal, a clock time, the name of a file, and a number that only says where
/// something is, as in "pages ten and twelve", are none.
pub fn worded(text: &str) -> Vec<Worded> {
    let files = FILE.all(text).filter_map(|found| found.get(0));
    let files: Vec<Range<usize>> = files.map(|file| file.range()).collect();
    // The end of the last number that says where something is.
    let mut located: Option<usize> = None;
    let mut numbers = Vec::new();
    let runs = RUN.all(text).filter_map(|found| found.get(0));
    for run in runs.flat_map(|run| apart(text, run.range())) {
        let before = text.get(..run.start).unwrap_or_default();
        let after = text.get(run.end..).unwrap_or_default();
        let between = located.and_then(|end| text.get(end..run.start));
        let goes_on = between.is_some_and(|between| JOINED.is_match(between));
        if LOCATOR.is_match(before) || (goes_on && !OF.is_match(after)) {
            located = Some(run.end);
            continue;
        }
        let in_file = files.iter().any(|file| file.contains(&run.start));
        if in_file || CLOCK.is_match(after) {
            continue;
        }
        let words = text.get(run.clone()).unwrap_or_default();
        let place = number_in(run, words, before);
        let words = text.get(place.clone()).unwrap_or_default();
        numbers.extend(value(words).map(|value| Worded {
            value,
            place,
            unit: UNIT.is_match(after),
        }));
    }
    numbers
}

/// The places of the numbers in the words at `run`. The last of them belongs to
/// the compound that it begins, so that "twenty one-page reports" are twenty,
/// unless the words are one number above ninety-nine or a year.
fn apart(text: &str, run: Range<usize>) -> Vec<Range<usize>> {
    let after = text.get(run.end..).unwrap_or_default();
    let words = text.get(run.clone()).unwrap_or_default();
    let last = words.rfind(char::is_whitespace);
    let last = last.filter(|_| !LARGER.is_match(words));
    match last.filter(|_| COMPOUND.is_match(after) && !UNIT.is_match(after)) {
        Some(at) => {
            let first = words.get(..at).unwrap_or_default().trim_end().len();
            let space = words.get(at..).unwrap_or_default();
            let next = at + space.len() - space.trim_start().len();
            vec![run.start..run.start + first, run.start + next..run.end]
        },
        None => vec![run],
    }
}

/// Where the number is in the words `run` at `place`, which can have an ordinal
/// before it or the unit "second" after it.
fn number_in(place: Range<usize>, run: &str, before: &str) -> Range<usize> {
    let ordinal = ORDINAL.all(run).find_map(|found| found.get(0));
    let start = ordinal.map_or(0, |found| found.end());
    let second = SECOND.all(run).find_map(|found| found.get(0));
    let second = second.filter(|_| ONE_OF.is_match(before));
    let end = second.map_or(run.len(), |found| found.start());
    place.start + start..place.start + end
}

/// The numbers in words that `text` asserts, by the rule for digits: those of
/// ten or more, and those with a unit.
pub fn asserted(text: &str) -> Vec<Worded> {
    let mut numbers = worded(text);
    numbers.retain(|number| number.value >= 10 || number.unit);
    numbers
}

/// `text` without the words of `numbers`, which are in the order of their places.
pub fn without(text: &str, numbers: &[Worded]) -> String {
    let mut rest = String::with_capacity(text.len());
    let mut from = 0;
    for number in numbers {
        rest.extend(text.get(from..number.place.start));
        rest.push(' ');
        from = number.place.end;
    }
    rest.extend(text.get(from..));
    rest
}

fn value(run: &str) -> Option<u32> {
    let run = run.to_lowercase();
    let mut words = run.split(|c: char| !c.is_alphabetic());
    let words: Vec<&str> = words.by_ref().filter(|word| !word.is_empty()).collect();
    let small = |word: &str| position(&UP_TO_NINETEEN, word).map(|at| at + 1);
    let tens = |word: &str| position(&TENS, word).map(|at| (at + 2) * 10);
    match words.as_slice() {
        [word] => small(word).or_else(|| tens(word)),
        [first, second] => Some(tens(first)? + small(second).filter(|ones| *ones < 10)?),
        _ => None,
    }
}

fn position(words: &[&str], word: &str) -> Option<u32> {
    let at = words.iter().position(|known| *known == word)?;
    u32::try_from(at).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(text: &str) -> Vec<u32> {
        worded(text).iter().map(|number| number.value).collect()
    }

    #[test]
    fn every_pattern_can_be_read() {
        let all = [
            &RUN, &UNIT, &CLOCK, &LOCATOR, &ORDINAL, &SECOND, &ONE_OF, &FILE, &COMPOUND, &LARGER,
            &JOINED, &OF,
        ];
        assert!(all.iter().all(|pattern| pattern.is_readable()));
    }

    #[test]
    fn numbers_from_one_to_ninety_nine_are_read() {
        assert_eq!(
            values("Thirty-four, thirty four, or a thirty-day trial"),
            [34, 34, 30]
        );
        assert_eq!(
            values("between ten and twenty, or ninety-nine"),
            [10, 20, 99]
        );
        assert_eq!(values("nineteen lamps and one boat"), [19, 1]);
        assert_eq!(values("in ten seconds"), [10]);
        // Hyphens that do not end a line, as generated and typeset text has them.
        assert_eq!(values("thirty\u{2011}four or fifty\u{2010}one"), [34, 51]);
        assert_eq!(values("the first fifty-one customers"), [51]);
        assert_eq!(
            values("a thirty second pause, a forty-second wait"),
            [30, 40]
        );
        assert_eq!(values("After step three and twelve boats"), [12]);
        // The last word belongs to the compound that it begins.
        assert_eq!(values("twenty one-page reports"), [20, 1]);
        assert_eq!(values("thirty two-person teams"), [30, 2]);
        assert_eq!(values("ten first-place medals"), [10]);
        assert_eq!(values("ten thirty-minute talks"), [10, 30]);
        assert_eq!(values("a thirty-four-year lease"), [34]);
    }

    #[test]
    fn a_part_of_another_number_is_none() {
        for text in [
            "thirty thousand",
            "thirty-four thousand",
            "one hundred and thirty-four",
            "a hundred and ten",
            "ten point five",
            "the thirty-fourth",
            "two dozen",
            "in nineteen ninety-five",
            "at ten o'clock",
            "see page ten and step eleven",
            "see pages ten and twelve, or lines twenty to thirty",
            "the thirty second floor",
            "the first",
            "read twelve-factor.md",
            "a one hundred and twenty-page report",
            "a one hundred ninety-nine-year lease",
            "a ten thousand-page archive",
            "a nineteen ninety-five-style page",
            "tenants, someone, and the twenties",
        ] {
            let found = values(text);
            assert!(found.is_empty(), "{text}: {found:?}");
        }
    }

    #[test]
    fn a_number_below_ten_is_asserted_with_a_unit() {
        let found = asserted("Nine percent of two teams, and twelve others, a five-percent rise.");
        let found: Vec<u32> = found.iter().map(|number| number.value).collect();
        assert_eq!(found, [9, 12, 5]);
        let text = "It has thirty-four lamps and ten boats";
        assert_eq!(without(text, &worded(text)), "It has   lamps and   boats");
    }
}
