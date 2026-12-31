//! Numbers in words, such as "thirty-four". The plugin reads none, so its own
//! checks do not use these.

use std::collections::BTreeSet;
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
    LazyLock::new(|| Pattern::new(r"(?i)^[\s\-\x{2010}\x{2011}]*(?:%|per\s?cent(?:age)?\b)"));
static CLOCK: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"(?i)^\s+o['’]clock\b"));
/// What a number after it only points to, as "page" does.
static LOCATOR: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(
        r"(?i)\b(?:lines?|rows?|slides?|pages?|sections?|chapters?|steps?|figures?|tables?|appendix|phases?|versions?|levels?)\s+$",
    )
});

/// The same, when numbers in digits stand between, as in "pages 10 and".
static LOCATED: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(
        r"(?i)\b(?:lines?|rows?|slides?|pages?|sections?|chapters?|steps?|figures?|tables?|appendix|phases?|versions?|levels?)\s+(?:\d[\d.]*\s*(?:to|and|or|,|[\-–/])\s*)+$",
    )
});
/// The most words that are read as one number.
const LONGEST: usize = 10;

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
    pub place: Range<usize>,
    /// What they can be, in digits.
    readings: BTreeSet<String>,
}

impl Unclear {
    fn new(place: Range<usize>, words: &[Word<'_>]) -> Self {
        let words: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
        let starts = 0..words.len();
        let stretches = starts.flat_map(|start| {
            let rest = words.get(start..).unwrap_or_default();
            (1..=rest.len().min(LONGEST)).filter_map(move |length| rest.get(..length))
        });
        let readings = stretches.flat_map(|words| [number(words), year(words)]);
        Self {
            place,
            readings: readings.flatten().collect(),
        }
    }

    /// Whether they can be the number `figure`: all of the words, some of them,
    /// as in "ten million-dollar homes", or a year.
    pub fn may_be(&self, figure: &str) -> bool {
        self.readings.contains(figure)
    }
}

/// A word of a number, in lower case.
struct Word<'t> {
    text: String,
    place: Range<usize>,
    /// What is between it and the word before it.
    gap: &'t str,
}

/// The words of `run`, which begins at `start`.
fn words_of(run: &str, start: usize) -> Vec<Word<'_>> {
    let mut words: Vec<Word<'_>> = Vec::new();
    let mut end = 0;
    for (at, text) in run.split(|c: char| !c.is_alphabetic()).filter_map(|word| {
        let at = word.as_ptr().addr().checked_sub(run.as_ptr().addr())?;
        (!word.is_empty()).then_some((at, word))
    }) {
        words.push(Word {
            text: text.to_lowercase(),
            place: start + at..start + at + text.len(),
            gap: run.get(end..at).unwrap_or_default(),
        });
        end = at + text.len();
    }
    words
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
            let goes_on = goes_on || LOCATED.is_match(before);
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
        let words = words_of(run, start);
        let is_apart = |word: &Word<'_>| word.gap.contains(char::is_whitespace);
        let mut words = words.as_slice();
        // An ordinal before a number, as in "the first fifty", and "point" that is
        // between no two numbers, as in "at one point".
        while let [first, rest @ ..] = words
            && (first.text == "point"
                || (is_ordinal(&first.text) && rest.first().is_some_and(is_apart)))
        {
            words = rest;
        }
        let whole = words.len();
        while let [rest @ .., last] = words
            && last.text == "point"
        {
            words = rest;
        }
        // "Ten-second" is no ordinal, as "thirty-second" can be.
        if let [first, last] = words
            && last.text == "second"
            && single(&first.text).is_some_and(|value| value < 20)
        {
            words = std::slice::from_ref(first);
        }
        let (Some(first), Some(last)) = (words.first(), words.last()) else {
            return;
        };
        let place = first.place.start..last.place.end;
        let after = if words.len() == whole { after } else { "" };
        let unit = UNIT.is_match(after);
        let is_apart = words.iter().skip(1).any(is_apart);
        // "Twenty one-page reports" are twenty, or a report of 21 pages is.
        let is_split = is_apart && !unit && COMPOUND.is_match(after);
        if let Some(value) = value(words).filter(|_| !is_split) {
            self.clear.push(Worded { value, place, unit });
        } else if !is_none(words, unit, is_apart) {
            self.unclear.push(Unclear::new(place, words));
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

fn is_ordinal(word: &str) -> bool {
    ORDINALS.split('|').any(|ordinal| ordinal == word) || matches!(word, "hundredth" | "thousandth")
}

/// Whether `words` state no number: ordinals, as in "thirty-fourth", and numbers
/// below ten beside an ordinal, as in "one third". "Thirty-second" can be a time.
fn is_none(words: &[Word<'_>], unit: bool, is_apart: bool) -> bool {
    let is_low = |word: &Word<'_>| {
        is_ordinal(&word.text) || single(&word.text).is_some_and(|value| value < 10)
    };
    match words {
        [word] => is_ordinal(&word.text),
        [_, last] if !is_apart && is_ordinal(&last.text) => last.text != "second",
        _ => !unit && words.iter().all(is_low),
    }
}

/// The number that `words` are, when they are one from 1 to 99.
fn value(words: &[Word<'_>]) -> Option<u32> {
    match words {
        [word] => single(&word.text),
        [first, second] => {
            let tens = single(&first.text).filter(|tens| *tens >= 20)?;
            Some(tens + single(&second.text).filter(|ones| *ones < 10)?)
        },
        _ => None,
    }
}

/// The number that all of `words` are together, in digits: "one hundred and
/// twenty" is 120, and "four point five" is 4.5.
fn number(words: &[&str]) -> Option<String> {
    let mut parts = words.splitn(2, |word| *word == "point");
    let whole = whole(parts.next()?)?;
    let Some(decimals) = parts.next() else {
        return Some(whole.to_string());
    };
    let digit = |word: &&str| single(word).filter(|digit| *digit < 10);
    let digits: Option<Vec<String>> = decimals
        .iter()
        .map(|word| digit(word).map(|digit| digit.to_string()))
        .collect();
    let digits = digits.filter(|digits| !digits.is_empty())?;
    Some(format!("{whole}.{}", digits.concat()))
}

/// The whole number that `words` are.
fn whole(words: &[&str]) -> Option<u64> {
    let (mut total, mut part, mut scale) = (0_u64, 0_u64, u64::MAX);
    let mut words = words.iter().filter(|word| **word != "and").peekable();
    words.peek()?;
    for word in words {
        if let Some(value) = single(word) {
            let below = if value < 10 { 10 } else { 100 };
            // "Ten five" and "twenty thirty" are no number.
            let fits = part % below == 0 && !(value < 10 && part % 100 == 10);
            part = fits.then(|| part + u64::from(value))?;
            continue;
        }
        let (times, is_part) = match *word {
            "dozen" => (12, true),
            "hundred" => (100, true),
            "thousand" => (1_000, false),
            "million" => (1_000_000, false),
            "billion" => (1_000_000_000, false),
            "trillion" => (1_000_000_000_000, false),
            _ => return None,
        };
        if is_part {
            part = (part < 100).then(|| part.max(1) * times)?;
        } else {
            total = (times < scale).then(|| total + part.max(1) * times)?;
            (part, scale) = (0, times);
        }
    }
    Some(total + part)
}

/// The year that `words` are, as in "nineteen ninety-five".
fn year(words: &[&str]) -> Option<String> {
    let (first, rest) = words.split_first()?;
    let century = single(first).filter(|century| *century >= 10)?;
    let years = whole(rest).filter(|years| (10..100).contains(years))?;
    Some(format!("{century}{years}"))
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
            &RUN, &UNIT, &CLOCK, &LOCATOR, &LOCATED, &FILE, &COMPOUND, &JOINED, &OF,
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
            ("a ten-second pause", &[10]),
            ("ten point-and-click games", &[10]),
            ("at one point, and at the second one", &[1, 1]),
            ("After step 3 and twelve boats", &[12]),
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
            "see pages 10, 11 and twelve of it",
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
            ("a thirty second pause", &["30"], "32"),
            ("a thirty-second timeout", &["30"], "32"),
            ("in nineteen ninety-five", &["1995", "95"], "1996"),
            ("thirty-four thousand", &["34000", "34"], "45"),
            ("one hundred and twenty-page", &["120", "20"], "45"),
            ("two million three hundred thousand", &["2300000"], "2300"),
            ("a hundred", &["100"], "45"),
            ("ten million-dollar homes", &["10", "10000000"], "45"),
            ("ten point five", &["10.5", "10"], "10.6"),
            ("two dozen", &["24"], "45"),
        ] {
            assert_eq!(read(text), (vec![], 1), "{text}");
            let found = &Numbers::of(text).unclear[0];
            assert!(
                may_be.iter().all(|figure| found.may_be(figure)),
                "{text}: {found:?}"
            );
            assert!(!found.may_be(is_not), "{text}: {found:?}");
        }
    }

    /// A long row of such words is read in parts.
    #[test]
    fn many_words_of_numbers_are_read_in_time() {
        let text = "one hundred ".repeat(1_600);
        assert_eq!(read(&text), (vec![], 1));
    }

    #[test]
    fn a_number_below_ten_is_asserted_with_a_unit() {
        let text = "Nine percent of two teams, and twelve others, a five-percent rise, six percentage points.";
        let mut found = Numbers::of(text).clear;
        found.retain(Worded::is_asserted);
        let found: Vec<u32> = found.iter().map(|number| number.value).collect();
        assert_eq!(found, [9, 12, 5, 6]);
        let text = "It has thirty-four lamps and a hundred boats";
        assert_eq!(
            Numbers::of(text).without(text),
            "It has   lamps and a   boats"
        );
    }
}
