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
static FILE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(FILE_NAME));
/// What makes a compound of the word before it, as in "one-page".
static COMPOUND: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^[\-\x{2010}\x{2011}]\p{L}"));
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

impl Worded {
    /// Whether it is asserted, by the rule for digits: one of ten or more, or
    /// one with a unit.
    pub const fn is_asserted(&self) -> bool {
        self.value >= 10 || self.unit
    }
}

/// Words of numbers that can be read in more than one way, or that are a number
/// above ninety-nine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unclear {
    /// Where they are.
    place: Range<usize>,
    /// In lower case.
    words: Vec<String>,
}

impl Unclear {
    /// Whether they may be the number `figure`: one of the words, two of them
    /// together, a year, or anything when they have a word such as "hundred".
    pub fn may_be(&self, figure: &str) -> bool {
        let is_open = |word: &String| is_scale(word) || matches!(word.as_str(), "dozen" | "point");
        if self.words.iter().any(is_open) {
            return true;
        }
        let Ok(figure) = figure.parse::<u32>() else {
            return false;
        };
        // Each stretch of the words that is one number, with where it is.
        let mut read = Vec::new();
        for start in 0..self.words.len() {
            for end in start + 1..=self.words.len() {
                let words = self.words.get(start..end).unwrap_or_default();
                read.extend(value(words).map(|value| (start, end, value)));
            }
        }
        let is_year = |(_, end, century): &(usize, usize, u32)| {
            let mut rest = read.iter().filter(|(start, _, _)| start == end);
            rest.any(|(_, _, years)| *years >= 10 && century * 100 + years == figure)
        };
        read.iter().any(|(_, _, value)| *value == figure) || read.iter().any(is_year)
    }
}

/// The numbers that a text has in words.
#[derive(Debug, Clone, Default)]
pub struct Numbers {
    /// Those from 1 to 99 that can be read in one way.
    pub clear: Vec<Worded>,
    /// The others.
    pub unclear: Vec<Unclear>,
}

impl Numbers {
    /// The numbers of `text`. An ordinal, a clock time, the name of a file, and
    /// a number that only says where something is, as in "pages ten and twelve",
    /// are none.
    pub fn of(text: &str) -> Self {
        let files = FILE.all(text).filter_map(|found| found.get(0));
        let files: Vec<Range<usize>> = files.map(|file| file.range()).collect();
        // The end of the last number that says where something is.
        let mut located: Option<usize> = None;
        let mut numbers = Self::default();
        for run in RUN.all(text).filter_map(|found| found.get(0)) {
            let before = text.get(..run.start()).unwrap_or_default();
            let after = text.get(run.end()..).unwrap_or_default();
            let between = located.and_then(|end| text.get(end..run.start()));
            let goes_on = between.is_some_and(|between| JOINED.is_match(between));
            if LOCATOR.is_match(before) || (goes_on && !OF.is_match(after)) {
                located = Some(run.end());
                continue;
            }
            let in_file = files.iter().any(|file| file.contains(&run.start()));
            if !in_file && !CLOCK.is_match(after) {
                numbers.read(run.as_str(), run.start(), after);
            }
        }
        numbers
    }

    /// Reads the words `run`, which begin at `start` and have `after` behind them.
    fn read(&mut self, run: &str, start: usize, after: &str) {
        let ordinal = ORDINAL.all(run).find_map(|found| found.get(0));
        let skipped = ordinal.map_or(0, |found| found.end());
        let place = start + skipped..start + run.len();
        let run = run.get(skipped..).unwrap_or_default().to_lowercase();
        let words = run.split(|c: char| !c.is_alphabetic());
        let words = words.filter(|word| !word.is_empty()).map(str::to_string);
        let words: Vec<String> = words.collect();
        let unit = UNIT.is_match(after);
        let is_apart = run.contains(char::is_whitespace);
        // "Twenty one-page reports" are twenty, or a report of 21 pages is.
        let is_split = is_apart && !unit && COMPOUND.is_match(after);
        if let Some(value) = value(&words).filter(|_| !is_split) {
            self.clear.push(Worded { value, place, unit });
        } else if !is_none(&words, unit, is_apart) {
            self.unclear.push(Unclear { place, words });
        }
    }

    /// `text`, whose numbers these are, without their words.
    pub fn without(&self, text: &str) -> String {
        let clear = self.clear.iter().map(|number| &number.place);
        let mut places: Vec<_> = clear.chain(self.unclear.iter().map(|u| &u.place)).collect();
        places.sort_by_key(|place| place.start);
        let mut rest = String::with_capacity(text.len());
        let mut from = 0;
        for place in places {
            rest.extend(text.get(from..place.start));
            rest.push(' ');
            from = place.end;
        }
        rest.extend(text.get(from..));
        rest
    }
}

/// Whether `words` state no number: ordinals, as in "thirty-fourth", "point"
/// alone, and numbers below ten beside an ordinal, as in "one third".
fn is_none(words: &[String], unit: bool, is_apart: bool) -> bool {
    let is_ordinal = |word: &String| {
        ORDINALS.split('|').any(|ordinal| ordinal == word)
            || matches!(word.as_str(), "hundredth" | "thousandth")
    };
    let is_low = |word: &String| is_ordinal(word) || single(word).is_some_and(|value| value < 10);
    match words {
        [word] => is_ordinal(word) || word == "point",
        [_, last] if !is_apart && is_ordinal(last) => true,
        _ => !unit && words.iter().all(is_low),
    }
}

fn is_scale(word: &str) -> bool {
    SCALES.split('|').any(|scale| scale == word)
}

/// The number that `words` are, when they are one from 1 to 99.
fn value(words: &[String]) -> Option<u32> {
    match words {
        [word] => single(word),
        [first, second] => {
            let tens = single(first).filter(|tens| *tens >= 20)?;
            Some(tens + single(second).filter(|ones| *ones < 10)?)
        },
        _ => None,
    }
}

fn single(word: &str) -> Option<u32> {
    let small = position(&UP_TO_NINETEEN, word).map(|at| at + 1);
    small.or_else(|| position(&TENS, word).map(|at| (at + 2) * 10))
}

fn position(words: &[&str], word: &str) -> Option<u32> {
    let at = words.iter().position(|known| *known == word)?;
    u32::try_from(at).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The clear numbers of `text`, and how many of its numbers are unclear.
    fn read(text: &str) -> (Vec<u32>, usize) {
        let numbers = Numbers::of(text);
        let clear = numbers.clear.iter().map(|number| number.value);
        (clear.collect(), numbers.unclear.len())
    }

    #[test]
    fn every_pattern_can_be_read() {
        let all = [
            &RUN, &UNIT, &CLOCK, &LOCATOR, &ORDINAL, &FILE, &COMPOUND, &JOINED, &OF,
        ];
        assert!(all.iter().all(|pattern| pattern.is_readable()));
    }

    #[test]
    fn numbers_from_one_to_ninety_nine_are_read() {
        for (text, expected) in [
            (
                "Thirty-four, thirty four, or a thirty-day trial",
                &[34, 34, 30][..],
            ),
            ("between ten and twenty, or ninety-nine", &[10, 20, 99]),
            ("nineteen lamps and one boat", &[19, 1]),
            ("in ten seconds", &[10]),
            // Hyphens that do not end a line, as typeset text has them.
            ("thirty\u{2011}four or fifty\u{2010}one", &[34, 51]),
            ("the first fifty-one customers", &[51]),
            ("After step three and twelve boats", &[12]),
            ("a thirty-four-year lease", &[34]),
            ("a twenty five-percent rise", &[25]),
        ] {
            assert_eq!(read(text), (expected.to_vec(), 0), "{text}");
        }
    }

    #[test]
    fn what_states_no_number_is_none() {
        for text in [
            "the thirty-fourth",
            "the first, at this point, and one third",
            "at ten o'clock",
            "see page ten and step eleven",
            "see pages ten and twelve, or lines twenty to thirty",
            "read twelve-factor.md",
            "tenants, someone, and the twenties",
        ] {
            let (clear, unclear) = read(text);
            assert!(clear.iter().all(|value| *value < 10), "{text}: {clear:?}");
            assert_eq!(unclear, 0, "{text}");
        }
    }

    #[test]
    fn a_number_that_can_be_read_in_two_ways_is_unclear() {
        for (text, may_be, is_not) in [
            ("twenty one-page reports", &["20", "21", "1"][..], "30"),
            ("fifteen thirty-minute talks", &["15", "30"], "45"),
            ("ten first-place medals", &["10"], "11"),
            ("a thirty second pause", &["30"], "34"),
            ("in nineteen ninety-five", &["1995", "95"], "1996"),
        ] {
            assert_eq!(read(text), (vec![], 1), "{text}");
            let found = &Numbers::of(text).unclear[0];
            assert!(may_be.iter().all(|figure| found.may_be(figure)), "{text}");
            assert!(!found.may_be(is_not) && !found.may_be("4.5"), "{text}");
        }
        for text in [
            "thirty-four thousand",
            "one hundred and twenty-page",
            "a hundred",
            "ten million-dollar homes",
            "ten point five",
            "two dozen",
        ] {
            assert_eq!(read(text), (vec![], 1), "{text}");
            assert!(Numbers::of(text).unclear[0].may_be("10.5"), "{text}");
        }
    }

    #[test]
    fn a_number_below_ten_is_asserted_with_a_unit() {
        let text = "Nine percent of two teams, and twelve others, a five-percent rise.";
        let mut found = Numbers::of(text).clear;
        found.retain(Worded::is_asserted);
        let found: Vec<u32> = found.iter().map(|number| number.value).collect();
        assert_eq!(found, [9, 12, 5]);
        let text = "It has thirty-four lamps and a hundred boats";
        assert_eq!(
            Numbers::of(text).without(text),
            "It has   lamps and a   boats"
        );
    }
}
