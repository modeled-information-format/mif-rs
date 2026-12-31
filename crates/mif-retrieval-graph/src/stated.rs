//! Whether documents state the figures and dates of a draft answer: the rules
//! of the plugin's `ClaimChecker.line`, on sentences and the documents that the
//! answer cites.

use std::collections::BTreeSet;
use std::sync::{LazyLock, OnceLock};

use mif_retrieval_core::Instant;
use serde::Serialize;

use crate::claims::{content_stems, figures, prose};
use crate::pattern::Pattern;
use crate::worded::{PART, SCALE, figures_in_words, numbers, without_numbers};

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

static RELATIVE_DAY: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(
        r"(?i)\b(?:today|tomorrow|yesterday|tonight|monday|tuesday|wednesday|thursday|friday|saturday|sunday|next week|this week|last week|end of (?:the )?(?:day|week|month))\b",
    )
});
static THOUSANDS: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"(\d),(?=\d{3})"));
static YEAR: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^(?:19|20)\d{2}$"));
/// Dates and clock times, so that "30" is not read out of "2026-10-30".
static DATES: LazyLock<Vec<Pattern>> = LazyLock::new(|| {
    let patterns = [
        r"\b\d{4}-\d{2}-\d{2}(?:T[\d:.]+(?:Z|[+\-]\d{2}:?\d{2})?)?",
        r"\b\d{1,2}:\d{2}(?::\d{2})?\b",
    ];
    patterns.map(Pattern::new).into()
});
/// What makes another number of digits before it: "45 million", "10 and a half".
static GOES_ON: LazyLock<String> = LazyLock::new(|| {
    format!(r"[\s\-]+(?i:(?:{SCALE})\b|and\s+(?:an?|one|two|three)\s+(?:half|{PART})\b)")
});
/// Where a sentence ends: at its closing punctuation before a space, unless
/// what follows goes on in lower case.
static SENTENCE_END: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r#"[.!?]["')\]]*\s+(?!\p{Ll})"#));

/// What a claim or a passage is about, and what it has of numbers in words.
#[derive(Debug, Clone)]
struct Read {
    /// Its words, but for its numbers.
    about: BTreeSet<String>,
    /// Its words of numbers.
    numbers: BTreeSet<String>,
    /// Whether some of them can be a figure.
    has_figure: bool,
}

impl Read {
    fn of(text: &str) -> Self {
        Self {
            about: content_stems(&without_numbers(text)),
            numbers: numbers(text),
            has_figure: !figures_in_words(text).is_empty(),
        }
    }

    /// Whether this passage has a word of `claim`; a claim without words can be
    /// of anything.
    fn shares(&self, claim: &Self) -> bool {
        (claim.about.is_empty() && claim.numbers.is_empty())
            || !self.about.is_disjoint(&claim.about)
    }

    /// Whether this passage may be about the same thing as `claim`, though no
    /// word says so: one of the two has none but numbers, as a row of a table
    /// can, or they share one, which can be a name, as in "Team Seven".
    fn may_share(&self, claim: &Self) -> bool {
        let has_numbers = self.has_figure || !self.numbers.is_empty();
        claim.about.is_empty()
            || (has_numbers && self.about.is_empty())
            || !self.numbers.is_disjoint(&claim.numbers)
    }
}

/// Whether documents state a figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stated {
    No,
    /// A number in words can be the figure, or nothing says what the figure is of.
    CannotTell,
    Yes,
}

impl From<bool> for Stated {
    fn from(stated: bool) -> Self {
        if stated { Self::Yes } else { Self::No }
    }
}

/// What a document states.
#[derive(Debug, Clone, Default)]
pub struct Evidence {
    /// Its passages: each line, and each field of its metadata. A figure in one
    /// is not read against the words of another.
    passages: Vec<String>,
    /// The same passages, read when a figure is first looked for in words.
    read: OnceLock<Vec<Read>>,
    /// The date it is about.
    when: Option<Instant>,
}

impl Evidence {
    /// What the lines of `texts` state, in a document that is about `when`.
    pub fn new<'t>(texts: impl IntoIterator<Item = &'t str>, when: Option<Instant>) -> Self {
        let lines = texts.into_iter().flat_map(|text| text.split('\n'));
        Self {
            passages: lines
                .map(|line| THOUSANDS.replace(line, "$1").into_owned())
                .collect(),
            read: OnceLock::new(),
            when,
        }
    }

    /// Whether a passage that shares a word with the claim's `words` states
    /// the number `figure`. A date states its year, and no other figure.
    pub(crate) fn states_figure(&self, figure: &str, words: &BTreeSet<String>) -> bool {
        self.in_digits(figure, "")
            .any(|(_, passage)| words.is_empty() || !content_stems(passage).is_disjoint(words))
    }

    /// The passages that have the number `figure` in digits, with their places,
    /// where the expression `other` does not follow.
    fn in_digits(&self, figure: &str, other: &str) -> impl Iterator<Item = (usize, &String)> {
        let number = Pattern::new(&format!(
            r"(?:^|[^\d.:]){}(?![\d:]|\.\d{other})",
            figure.replace('.', r"\.")
        ));
        let year = YEAR.is_match(figure);
        let passages = self.passages.iter().enumerate();
        passages.filter(move |(_, passage)| {
            let mut text = (*passage).clone();
            for dates in DATES.iter().filter(|_| !year) {
                text = dates.replace(&text, " ").into_owned();
            }
            number.is_match(&text)
        })
    }

    /// Whether a passage about the same thing as `claim` states the number
    /// `figure` in digits. A number in words can be any figure, and "45 million"
    /// is not 45.
    fn states_number(&self, figure: &str, claim: &Read) -> Stated {
        let read = |passage: &String| Read::of(passage);
        let passages = self
            .read
            .get_or_init(|| self.passages.iter().map(read).collect());
        let other = format!("|{}", *GOES_ON);
        let places = |other| self.in_digits(figure, other).map(|(at, _)| at);
        let (all, plain): (BTreeSet<usize>, BTreeSet<usize>) =
            (places("").collect(), places(&other).collect());
        let stated = passages.iter().enumerate().map(|(at, passage)| {
            if plain.contains(&at) && passage.shares(claim) {
                Stated::Yes
            } else if (all.contains(&at) || passage.has_figure)
                && (passage.shares(claim) || passage.may_share(claim))
            {
                Stated::CannotTell
            } else {
                Stated::No
            }
        });
        stated.max().unwrap_or(Stated::No)
    }

    /// Whether the document states the ISO date `date`: as it is, in words, or
    /// as a day such as "Thursday" within two weeks of the date it is about.
    pub(crate) fn states_date(&self, date: &str) -> bool {
        let when = self.when.map(|when| when.to_string());
        if when.is_some_and(|when| when.starts_with(date))
            || self.passages.iter().any(|passage| passage.contains(date))
        {
            return true;
        }
        let Some((month, day)) = month_and_day(date) else {
            return false;
        };
        let month = format!("(?:{month}|{})", &month[..3]);
        let in_words = Pattern::new(&format!(
            r"(?i)\b(?:{day}(?:st|nd|rd|th)?\s+(?:of\s+)?{month}\b|{month}\.?\s+{day}(?:st|nd|rd|th)?\b)"
        ));
        if self.passages.iter().any(|p| in_words.is_match(p)) {
            return true;
        }
        let near = self
            .when
            .zip(Instant::parse(date).ok())
            .is_some_and(|(when, date)| {
                let start = Instant::parse(&when.to_string()[..10]).unwrap_or(when);
                (date.0 - start.0).num_days().abs() <= 14
            });
        near && self.passages.iter().any(|p| RELATIVE_DAY.is_match(p))
    }
}

/// The name of the month and the number of the day in an ISO date.
fn month_and_day(date: &str) -> Option<(&'static str, u32)> {
    let mut parts = date.split('-').skip(1);
    let month: usize = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    Some((MONTHS.get(month.checked_sub(1)?)?, day))
}

/// A sentence of a draft answer, held to the documents it cites.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckedSentence {
    /// The sentence.
    pub text: String,
    /// Whether it got a verdict. It gets none without a figure or a date, or
    /// when none is known to be missing but one is `unclear`.
    pub checked: bool,
    /// Whether the documents state all its figures and dates; none without a
    /// verdict.
    pub supported: Option<bool>,
    /// Which documents state one of them, by their place in the list.
    #[serde(skip)]
    pub stated_by: Vec<usize>,
    /// The figures of which it cannot be told whether a document states them, as
    /// they are written. Written even when empty.
    pub unclear: Vec<String>,
    /// The figures and dates that no document states. Written even when
    /// empty, so a reader gets one shape.
    pub missing: Vec<String>,
}

/// Holds each sentence of `answer` to what the documents it cites state.
pub fn check_answer(answer: &str, cited: &[Evidence]) -> Vec<CheckedSentence> {
    sentences(answer)
        .into_iter()
        .map(|text| check(text, cited))
        .collect()
}

fn check(text: &str, cited: &[Evidence]) -> CheckedSentence {
    let found = figures(text);
    let own = prose(text);
    let claim = Read::of(&own);
    let mut stated_by = BTreeSet::new();
    let mut missing = Vec::new();
    let mut unclear: Vec<String> = Vec::new();
    let mut is_stated = false;
    let mut hold = |figure: &str, states: &dyn Fn(&Evidence) -> Stated| {
        let stated: Vec<Stated> = cited.iter().map(states).collect();
        let best = stated.iter().max().copied().unwrap_or(Stated::No);
        match best {
            Stated::Yes => is_stated = true,
            Stated::No if !missing.iter().any(|held| held == figure) => {
                missing.push(figure.to_string());
            },
            Stated::CannotTell if !unclear.iter().any(|held| held == figure) => {
                unclear.push(figure.to_string());
            },
            Stated::No | Stated::CannotTell => {},
        }
        let places = stated.iter().enumerate();
        stated_by.extend(places.filter(|(_, s)| **s == Stated::Yes).map(|(at, _)| at));
    };
    let digits = THOUSANDS.replace(&own, "$1");
    for figure in &found.figures {
        let number = figure.replace('.', r"\.");
        let larger = Pattern::new(&format!(r"(?:^|[^\d.]){number}{}", *GOES_ON));
        if larger.is_match(&digits) {
            hold(figure, &|_| Stated::CannotTell);
        } else {
            hold(figure, &|e| e.states_number(figure, &claim));
        }
    }
    for date in &found.dates {
        hold(date, &|e| e.states_date(date).into());
    }
    for words in figures_in_words(&own) {
        if !unclear.iter().any(|held| held == words) {
            unclear.push(words.to_string());
        }
    }
    let supported = if !missing.is_empty() {
        Some(false)
    } else if is_stated && unclear.is_empty() {
        Some(true)
    } else {
        None
    };
    CheckedSentence {
        text: text.to_string(),
        checked: supported.is_some(),
        supported,
        stated_by: stated_by.into_iter().collect(),
        unclear,
        missing,
    }
}

/// The sentences of `text`. A line break ends one too.
fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for line in text.lines() {
        let mut start = 0;
        let ends = SENTENCE_END
            .all(line)
            .filter_map(|end| Some(end.get(0)?.end()));
        for end in ends.chain([line.len()]) {
            found.extend(line.get(start..end));
            start = end;
        }
    }
    let found = found.into_iter().map(str::trim);
    found.filter(|sentence| !sentence.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOAD_TEST: &str = "# Load test\n\nRun on Thursday, and again on 4 May.\n\
        Throughput reached 45 requests per second.\nIt ran on 1,200 widgets at 10:30.\n\
        Kept from 2026-10-30 to the end of 2027.";

    fn evidence(text: &str) -> Evidence {
        Evidence::new([text], Instant::parse("2026-05-04T09:00:00Z").ok())
    }

    fn missing(answer: &str) -> Vec<String> {
        let checked = check_answer(answer, &[evidence(LOAD_TEST)]);
        checked.into_iter().flat_map(|s| s.missing).collect()
    }

    #[test]
    fn every_pattern_can_be_read() {
        assert!(RELATIVE_DAY.is_readable() && THOUSANDS.is_readable() && YEAR.is_readable());
        assert!(SENTENCE_END.is_readable() && DATES.iter().all(Pattern::is_readable));
    }

    #[test]
    fn a_figure_stands_in_a_passage_about_the_same_thing() {
        assert!(missing("Throughput was 45 requests.").is_empty());
        assert!(missing("It used 1,200 widgets.").is_empty());
        // Stated, but of requests.
        assert_eq!(missing("The team has 45 chairs."), ["45"]);
        assert_eq!(missing("Throughput was 60 requests, then 60."), ["60"]);
        // Neither the minutes nor the day of a date are figures.
        assert_eq!(missing("It ran on 30 widgets."), ["30"]);
        assert!(missing("Kept until 2027.").is_empty());
        assert_eq!(missing("Throughput was 4.5 requests."), ["4.5"]);
    }

    #[test]
    fn a_date_is_stated_as_it_is_in_words_or_near_the_documents_own() {
        for stated in ["2026-10-30", "2026-05-04", "2026-05-07"] {
            assert!(
                missing(&format!("Done on {stated}.")).is_empty(),
                "{stated}"
            );
        }
        assert_eq!(missing("Done on 2026-06-30."), ["2026-06-30"]);
        let plain = [evidence("Tested 4th of May and Jun. 2.")];
        let held = |date: &str| check_answer(date, &plain)[0].supported == Some(true);
        assert!(held("2025-05-04") && held("2025-06-02") && !held("2025-06-03"));
    }

    /// The plugin's tests of the claim check in `tests/claims.test.ts`, with the
    /// lines of its report as sentences of an answer.
    #[test]
    fn the_plugins_report_is_held_to_its_sources() {
        let load_test = "# Load test\n\nThroughput reached 45 requests per second on 3 March 2026.\n\
            The budget is 900 dollars.";
        let standup = "# Standup\n\nWe ship the gateway on Thursday.";
        let day = |text: &str| Instant::parse(text).ok();
        let cited = [
            Evidence::new([load_test], day("2026-01-01")),
            Evidence::new([standup], day("2026-05-04")),
        ];
        let answer = "Throughput is 45 requests per second ([[load-test]]).\n\
            Throughput is 60 requests per second ([[load-test]]).\n\
            Latency is 900 ms ([Load test](../sources/load-test.md)).\n\
            The test ran on 2026-03-03 and again on 2026-03-09 ([[load-test]]).\n\
            Shipping is set for 2026-05-07 ([[2026-05-04 standup]]).";
        let missing = |answer: &str, cited: &[Evidence]| -> Vec<Vec<String>> {
            let checked = check_answer(answer, cited).into_iter();
            checked.map(|s| s.missing).collect()
        };
        // 900 is stated, but of the budget.
        let expected: [&[&str]; 5] = [&[], &["60"], &["900"], &["2026-03-09"], &[]];
        assert_eq!(missing(answer, &cited), expected);

        let bench = "Throughput measured 45.7 requests per second at 09:12 on 2026-10-30.\n\
            The throughput target for 2027 holds.";
        let answer = "Throughput is 45 requests per second ([[bench]]).\n\
            Throughput took 12 ms ([[bench]]).\nThroughput was 30 ([[bench]]).\n\
            Throughput in 2026 and 2027 ([[bench]]).";
        let expected: [&[&str]; 4] = [&["45"], &["12"], &["30"], &[]];
        let bench = Evidence::new([bench], day("2026-01-01"));
        assert_eq!(missing(answer, &[bench]), expected);
    }

    #[test]
    fn each_sentence_is_checked_alone_and_names_what_states_it() {
        let other = evidence("The limit is 40 requests.");
        let answer = "Throughput was 45 requests. Approx. half of it, e.g. from 2 teams, counts!\n\
            The limit is 40 requests, and 99% passed.";
        let checked = check_answer(answer, &[evidence(LOAD_TEST), other]);
        let rows: Vec<_> = checked
            .iter()
            .map(|s| (s.checked, s.supported, s.stated_by.clone()))
            .collect();
        assert_eq!(
            rows,
            [
                (true, Some(true), vec![0]),
                (false, None, vec![]),
                (true, Some(false), vec![1])
            ]
        );
        assert_eq!(checked[2].missing, ["99"]);
        let nowhere = check("Throughput was 45 requests.", &[]);
        assert_eq!(nowhere.supported, Some(false));
    }

    fn held(answer: &str, page: &str) -> CheckedSentence {
        check(answer, &[evidence(page)])
    }

    /// Each of these got a wrong verdict when words were read as numbers.
    #[test]
    fn a_number_in_words_gives_no_verdict() {
        for (answer, page) in [
            ("Ada is 34 years old.", "Ada is thirty-four years old."),
            ("Ada is thirty-four years old.", "Ada is 34 years old."),
            (
                "Ada is fifty-one years old.",
                "Ada is thirty-four years old.",
            ),
            ("Errors rose 1%.", "Errors rose one percent."),
            ("Errors rose 0.5%.", "Errors rose half a percent."),
            (
                "Errors rose 2% to 5%.",
                "Errors rose by two to five percent.",
            ),
            ("Errors rose 5%.", "Errors rose zero point five percent."),
            ("Load rose 2x.", "Load rose to twice as much."),
            (
                "The team wrote 21 reports.",
                "The team wrote twenty one-page reports.",
            ),
            (
                "The team held 25 talks.",
                "The team held twenty five minute talks.",
            ),
            ("The team has 45 ships.", "The team has two hundred ships."),
            (
                "The servers have 45,000,000 users.",
                "The servers have 45 million users.",
            ),
            (
                "The servers have 45 users.",
                "The servers have 45 million users.",
            ),
            (
                "The boat is 10 metres long.",
                "The boat is 10 and a half metres long.",
            ),
            (
                "The boat is 10 metres long.",
                "The boat is ten and a third metres long.",
            ),
            (
                "Latency is 15 seconds.",
                "Latency is fifteen hundredths of a second.",
            ),
            (
                "40 bugs were fixed.",
                "In this version forty bugs were fixed.",
            ),
            (
                "The sessions ran 30 minutes.",
                "In phase two, thirty-minute sessions ran.",
            ),
            (
                "The boat is 10 and a quarter long.",
                "The boat is 10 and a quarter long.",
            ),
            (
                "The boat is 10 and a half metres.",
                "The boat is 10.5 metres.",
            ),
            (
                "The servers have 45 million users.",
                "The servers have 45,000,000 users.",
            ),
            ("Latency is 0.5 seconds.", "Latency is point five seconds."),
            ("Latency is 0.5 seconds.", "| zero point five |"),
            ("33% of users left.", "| one third |"),
            ("Load rose 10x.", "Load rose tenfold."),
            ("Costs fell 50%.", "Costs halved."),
            ("Errors rose 1%.", "Errors rose by a percent."),
            (
                "The harbor plan is in fig. twelve.",
                "The harbor plan is a drawing.",
            ),
        ] {
            let checked = held(answer, page);
            let given = (checked.supported, checked.checked);
            assert_eq!(given, (None, false), "{answer}");
            assert!(checked.missing.is_empty(), "{answer}");
            assert!(!checked.unclear.is_empty(), "{answer}");
        }
    }

    #[test]
    fn a_shared_number_in_words_says_not_what_a_figure_is_of() {
        for (answer, page) in [
            ("Team Seven scored 45.", "| Seven | 45 |"),
            ("Team Twelve scored 45.", "| Twelve | 45 |"),
            (
                "Three rooms have 45 chairs.",
                "Three teams sent 45 requests.",
            ),
            ("Seven had 45.", "Throughput reached 45 requests."),
        ] {
            assert_eq!(held(answer, page).supported, None, "{answer}");
        }
    }

    #[test]
    fn words_that_are_no_figure_leave_the_verdict() {
        for (answer, page, supported) in [
            ("Errors rose 1%.", "One of the errors was fixed.", false),
            (
                "One room has 45 chairs.",
                "One of the teams sent 45 requests.",
                false,
            ),
            (
                "The servers handled 900 requests.",
                "At one point the servers failed.",
                false,
            ),
            (
                "The room has 34 chairs.",
                "Ada is thirty-four years old.",
                false,
            ),
            ("5% of users left.", "1.5% of users left.", false),
            ("It has 45 one-pagers.", "It has 45 one-pagers.", true),
            (
                "At one point, load reached 45.",
                "At one point, load reached 45.",
                true,
            ),
        ] {
            assert_eq!(held(answer, page).supported, Some(supported), "{answer}");
        }
        // Digits settle it, wherever the document has them.
        let page = "The team wrote twenty one-page reports.\nThe reports are 20 in all.";
        let checked = held("The team wrote 20 reports.", page);
        assert_eq!(checked.supported, Some(true));
    }

    #[test]
    fn a_missing_figure_counts_beside_an_unclear_one() {
        let answer = "The team wrote 45 reports of a hundred pages, and a hundred notes.";
        let checked = held(answer, "The team wrote 20 reports.");
        assert_eq!(checked.supported, Some(false));
        assert_eq!(checked.missing, ["45"]);
        assert_eq!(checked.unclear, ["hundred"]);
    }
}
