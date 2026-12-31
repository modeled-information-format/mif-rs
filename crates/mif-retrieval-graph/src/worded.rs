//! Numbers in words, such as "thirty-four". They are only noticed and never read
//! as a value: there are too many ways to write one, and a wrong reading gives a
//! wrong verdict. The plugin notices none, so its own checks do not use these.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use crate::pattern::Pattern;

/// Numbers that are too small to be a figure without a unit.
const LOW: &str = "zero|nought|one|two|three|four|five|six|seven|eight|nine";
const HIGH: &str = "ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|\
    nineteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|half|halves";
/// What makes another number of the one before it, also of one in digits.
pub const SCALE: &str = "dozens?|hundreds?|thousands?|millions?|billions?|trillions?";
/// Parts, which are ordinals as well: "one third", but "the third".
pub const PART: &str = "(?:quarter|third|fourth|fifth|sixth|seventh|eighth|ninth|tenth|\
    twentieth|hundredth|thousandth)s?";
/// Words that are a number by themselves, as in "the load doubled".
const TIMES: &str = "twice|thrice|(?:doubl|tripl|quadrupl)(?:e[sd]?|ing)|halv(?:ed?|ing)";
/// What stands between the words of one number.
const GAP: &str = r"[\s\-\x{2010}\x{2011}]+";
const UNIT: &str = r"%|per\s?cent(?:age)?\b|times\b|fold\b|x\b";

static NUMBER: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(&format!(r"(?i)\b(?:{LOW}|{HIGH}|{SCALE})\b")));

/// What can be a figure. A low number is one with a part, a decimal, a whole
/// that it is out of, or a unit.
static FIGURE: LazyLock<Pattern> = LazyLock::new(|| {
    let decimal = format!(r"point{GAP}(?:{LOW}|{HIGH}|oh)\b");
    let of_whole = format!(r"\s+(?:in|out\s+of)\s+(?:{LOW})\b");
    let unit = format!(r"[\s\-\x{{2010}}\x{{2011}}]*(?:{UNIT})");
    let part = format!(r"{GAP}(?:and\s+an?\s+)?{PART}\b");
    let low = format!(r"(?:{LOW})(?:{part}|{GAP}{decimal}|{of_whole}|{unit})");
    let high = format!(r"(?:(?:{LOW}){GAP}(?:and\s+an?\s+)?)?(?:{HIGH}|{SCALE})(?:fold)?\b");
    let single = format!(r"an?\s+(?:{PART}\s+of|per\s?cent)\b|(?:{TIMES})\b");
    let first = format!(r"(?:{low}|{high}|{decimal}|{single})");
    let next =
        format!(r"{GAP}(?:and\s+(?:an?\s+)?)?(?:(?:{LOW}|{HIGH}|{SCALE}|{PART}|point)\b|{UNIT})");
    Pattern::new(&format!(r"(?i)\b{first}(?:{next})*"))
});

/// The words in `text` that can be a figure, as they are written.
pub fn figures_in_words(text: &str) -> Vec<&str> {
    let found = FIGURE.all(text).filter_map(|found| found.get(0));
    found.map(|words| words.as_str()).collect()
}

/// The words of numbers in `text`, in lower case, but not "one", which mostly
/// stands for what was named before.
pub fn numbers(text: &str) -> BTreeSet<String> {
    let found = NUMBER.all(text).map(|found| found[0].to_lowercase());
    found.filter(|word| word != "one").collect()
}

/// `text` without its words of numbers, which do not say what it is about.
pub fn without_numbers(text: &str) -> String {
    NUMBER.replace(&FIGURE.replace(text, " "), " ").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_can_be_read() {
        assert!(NUMBER.is_readable() && FIGURE.is_readable());
    }

    #[test]
    fn words_that_can_be_a_figure_are_found_whole() {
        for text in [
            "thirty-four",
            "Thirty\u{2011}four",
            "twenty five",
            "nineteen ninety-five",
            "one hundred and twenty",
            "two million three hundred thousand",
            "ten and a third",
            "one and a half",
            "fifteen hundredths",
            "zero point five percent",
            "five percent",
            "nine percentage",
            "five times",
            "two thirds",
            "one-third",
            "a quarter of",
            "half",
            "twice",
            "two dozens",
            "ten millions",
            "point five",
            "tenfold",
            "hundredfold",
            "double",
            "halved",
            "quadrupled",
            "a percent",
            "one twentieth",
            "one in four",
        ] {
            let around = format!("It is {text}, they say.");
            assert_eq!(figures_in_words(&around), [text]);
        }
    }

    #[test]
    fn other_words_are_no_figures() {
        for text in [
            "one of them",
            "at one point",
            "the third release of the last quarter",
            "seven teams and three rooms",
            "often a tense weight of the content",
            "a second, the twentieth, and 45 of them",
        ] {
            assert_eq!(figures_in_words(text), Vec::<&str>::new(), "{text}");
        }
    }

    #[test]
    fn numbers_do_not_say_what_a_text_is_about() {
        let text = "Seven of Twelve took one half-day.";
        let expected = ["half", "seven", "twelve"].map(str::to_string);
        assert_eq!(numbers(text), BTreeSet::from(expected));
        assert_eq!(without_numbers(text), "  of   took  -day.");
    }

    #[test]
    fn many_words_of_numbers_are_found_in_time() {
        assert_eq!(figures_in_words(&"one hundred ".repeat(1_600)).len(), 1);
    }
}
