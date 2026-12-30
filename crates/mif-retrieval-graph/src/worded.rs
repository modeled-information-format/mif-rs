//! Numbers in words, such as "thirty-four". The plugin reads none, so its own
//! checks do not use these.

use std::ops::Range;
use std::sync::LazyLock;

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
const OTHERS: &str = "dozen|point|first|second|third|fourth|fifth|sixth|seventh|eighth|ninth|\
    tenth|eleventh|twelfth|hundredth|thousandth";

/// Words of numbers that belong together, with "and" only after a scale, so
/// that "ten and twenty" are two numbers.
static RUN: LazyLock<Pattern> = LazyLock::new(|| {
    let (small, tens) = (UP_TO_NINETEEN.join("|"), TENS.join("|"));
    let word = format!("(?:{small}|{tens}|{SCALES}|{OTHERS})");
    let part = format!(r"(?:(?:{SCALES})\s+and\s+{word}|{word})");
    Pattern::new(&format!(r"(?i)\b{part}(?:[\s\-]+{part})*\b"))
});
static UNIT: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"(?i)^\s*(?:%|per\s?cent\b)"));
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
/// ordinal, a clock time, and a number that only says where something is, as in
/// "page ten", are none.
pub fn worded(text: &str) -> Vec<Worded> {
    let runs = RUN.all(text).filter_map(|found| found.get(0));
    let numbers = runs.filter_map(|run| {
        let (before, after) = (text.get(..run.start())?, text.get(run.end()..)?);
        if CLOCK.is_match(after) || LOCATOR.is_match(before) {
            return None;
        }
        Some(Worded {
            value: value(run.as_str())?,
            place: run.range(),
            unit: UNIT.is_match(after),
        })
    });
    numbers.collect()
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
        let all = [&RUN, &UNIT, &CLOCK, &LOCATOR];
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
            "tenants, someone, and the twenties",
        ] {
            let found = values(text);
            assert!(found.is_empty(), "{text}: {found:?}");
        }
    }

    #[test]
    fn a_number_below_ten_is_asserted_with_a_unit() {
        let found = asserted("Nine percent of two teams, and twelve others.");
        let found: Vec<u32> = found.iter().map(|number| number.value).collect();
        assert_eq!(found, [9, 12]);
        let text = "It has thirty-four lamps and ten boats";
        assert_eq!(without(text, &worded(text)), "It has   lamps and   boats");
    }
}
