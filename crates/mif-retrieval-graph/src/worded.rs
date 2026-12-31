//! Numbers in words, such as "thirty-four". The plugin reads none, so its own
//! checks do not use these.
//!
//! Only a plain number from 1 to 99 is read. There are too many ways to write
//! others to work them all out, and a wrong reading gives a wrong verdict: so all
//! other words of numbers are unclear, and nothing is said of them.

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
const OTHERS: &str = "zero|nought|half|quarter|dozen|point|hundredth|thousandth";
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
/// What makes more of the number before it, as in "ten and a half".
static MORE: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"(?i)^\s+and\s+(?:a|one|three)[\s\-]+(?:half|quarters?)\b"));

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
    /// Where the words of all others are: what can be read in more than one way,
    /// and what is not a whole number from 1 to 99.
    pub unclear: Vec<Range<usize>>,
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
                numbers.read(run.as_str(), run.start(), before, after);
            }
        }
        numbers
    }

    /// Reads the words `run`, which begin at `start`, between `before` and `after`.
    fn read(&mut self, run: &str, start: usize, before: &str, after: &str) {
        let words = words_of(run, start);
        let is_apart = |word: &Word<'_>| word.gap.contains(char::is_whitespace);
        // An ordinal before a number, as in "the first fifty".
        let words = match words.as_slice() {
            [first, rest @ ..] if is_ordinal(&first.text) && rest.first().is_some_and(is_apart) => {
                rest
            },
            words => words,
        };
        let (Some(first), Some(last)) = (words.first(), words.last()) else {
            return;
        };
        let place = first.place.start..last.place.end;
        let unit = UNIT.is_match(after);
        let is_apart = words.iter().skip(1).any(is_apart);
        // "Twenty one-page reports" are twenty, or a report of 21 pages is.
        let is_split = is_apart && !unit && COMPOUND.is_match(after);
        let is_open = MORE.is_match(after);
        let is_located = LOCATED.is_match(before);
        let clear = value(words).map(|value| Worded {
            value,
            place: place.clone(),
            unit,
        });
        match clear.filter(|number| !(is_split || is_open || is_located && number.is_asserted())) {
            Some(number) => self.clear.push(number),
            _ if is_none(words, unit, is_apart) && !is_open => {},
            _ => self.unclear.push(place),
        }
    }

    /// `text`, whose numbers these are, without their words.
    pub fn without(&self, text: &str) -> String {
        let clear = self.clear.iter().map(|number| &number.place);
        let mut places: Vec<_> = clear.chain(&self.unclear).collect();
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

/// Whether `words` state no number: ordinals, as in "thirty-fourth", numbers
/// below ten beside one, as in "one third", "half" alone, and "point" as in "at
/// one point". "Thirty-second" can be a time.
fn is_none(words: &[Word<'_>], unit: bool, is_apart: bool) -> bool {
    let is_low = |word: &Word<'_>| {
        is_ordinal(&word.text) || single(&word.text).is_some_and(|value| value < 10)
    };
    match words {
        [word] => {
            is_ordinal(&word.text) || matches!(word.text.as_str(), "point" | "half" | "quarter")
        },
        [first, last] if last.text == "point" => is_low(first),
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
            &RUN, &UNIT, &CLOCK, &LOCATOR, &LOCATED, &FILE, &COMPOUND, &JOINED, &OF, &MORE,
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
            ("at one point, and at the second one", &[1]),
            ("in version 2, one server", &[1]),
            ("half of the thirty lamps", &[30]),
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
    fn all_other_words_of_numbers_are_unclear() {
        for text in [
            "twenty one-page reports",
            "twenty one-point wins",
            "fifteen thirty-minute talks",
            "ten first-place medals",
            "a thirty second pause",
            "a thirty-second timeout",
            "in nineteen ninety-five",
            "thirty-four thousand",
            "one hundred and twenty-page",
            "a hundred",
            "45 million",
            "half a million",
            "ten million-dollar homes",
            "ten point five",
            "zero point five percent",
            "ten point-and-click games",
            "ten and a half",
            "two dozen",
            "pages 10 and twelve",
            "in version 2, twelve of the servers",
        ] {
            assert_eq!(read(text), (vec![], 1), "{text}");
        }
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
