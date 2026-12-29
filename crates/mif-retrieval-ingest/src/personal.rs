//! Finding personal data in a document (Requirement 16.2).

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde::Serialize;

/// The kinds of personal data that are looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FindingKind {
    /// An email address.
    Email,
    /// A North American or international telephone number.
    Telephone,
    /// A United States Social Security number.
    SocialSecurityNumber,
    /// A payment card number that passes the Luhn check.
    PaymentCard,
}

impl FindingKind {
    /// What stands in for the text in a message.
    const fn mask(self) -> &'static str {
        match self {
            Self::Email => "[email]",
            Self::Telephone => "[telephone]",
            Self::SocialSecurityNumber => "[social-security-number]",
            Self::PaymentCard => "[payment-card]",
        }
    }
}

impl fmt::Display for FindingKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.mask().trim_matches(['[', ']']))
    }
}

/// Personal data found in a document. It does not hold the text itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Finding {
    /// The line of the file, from 1. Data that only the decoded value of a
    /// frontmatter string holds is given line 1, where the frontmatter starts.
    pub line: usize,
    /// What was found.
    pub kind: FindingKind,
}

/// A pattern, and what its match must meet besides.
type Detector = (FindingKind, LazyLock<Option<Regex>>, fn(&str) -> bool);

/// The detectors. Text that one has matched is not given to the next, so a
/// card number is not reported again as a telephone number.
static DETECTORS: [Detector; 5] = [
    (
        FindingKind::PaymentCard,
        LazyLock::new(|| {
            // Unbroken, or in the groups that cards are printed with.
            Regex::new(
                r"[0-9]{13,19}|[0-9]{4}(?: [0-9]{4}){3}(?: [0-9]{1,3})?|[0-9]{4}(?:-[0-9]{4}){3}(?:-[0-9]{1,3})?|[0-9]{4} [0-9]{6} [0-9]{4,5}|[0-9]{4}-[0-9]{6}-[0-9]{4,5}",
            )
            .ok()
        }),
        passes_luhn,
    ),
    (
        FindingKind::SocialSecurityNumber,
        LazyLock::new(|| Regex::new(r"[0-9]{3}-[0-9]{2}-[0-9]{4}").ok()),
        is_social_security_number,
    ),
    (
        FindingKind::Telephone,
        LazyLock::new(|| Regex::new(r"\+[1-9][0-9]{0,14}(?:[ .-]?\(?[0-9]{1,4}\)?){0,7}").ok()),
        |text| (8..=15).contains(&digits(text).count()),
    ),
    (
        FindingKind::Telephone,
        LazyLock::new(|| {
            Regex::new(
                r"(?:1[ .-])?(?:\([2-9][0-9]{2}\) ?|[2-9][0-9]{2}[ .-])[0-9]{3}[ .-][0-9]{4}",
            )
            .ok()
        }),
        |_| true,
    ),
    (
        FindingKind::Email,
        LazyLock::new(|| {
            Regex::new(
                r"[A-Za-z0-9._%+-]{1,64}@[A-Za-z0-9-]{1,63}(?:\.[A-Za-z0-9-]{1,63}){0,8}\.[A-Za-z]{2,63}",
            )
            .ok()
        }),
        is_email,
    ),
];

/// The personal data in `text`, in line order.
///
/// Ten digits with no separator are not taken for a telephone number, because
/// identifiers and timestamps look the same.
pub fn scan_personal_data(text: &str) -> Vec<Finding> {
    let (mut line, mut seen) = (1, 0);
    locate(text)
        .into_iter()
        .map(|(range, kind)| {
            line += text[seen..range.start].matches('\n').count();
            seen = range.start;
            Finding { line, kind }
        })
        .collect()
}

/// `message` with any personal data in it replaced by its kind.
///
/// A message quotes a value with its line breaks and others escaped, and the
/// letter of an escape is not part of the word or number after it.
pub fn mask_personal_data(message: &str) -> String {
    let blank = |m: &Captures<'_>| " ".repeat(m[0].len());
    let plain = ESCAPE.as_ref().map_or_else(
        || message.into(),
        |escape| escape.replace_all(message, blank),
    );
    let mut out = String::with_capacity(message.len());
    let mut kept = 0;
    for (range, kind) in locate(&plain) {
        out.push_str(&message[kept..range.start]);
        out.push_str(kind.mask());
        kept = range.end;
    }
    out + &message[kept..]
}

/// An escape of a JSON or Rust string.
static ESCAPE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#"\\(?:u[0-9A-Fa-f]{4}|u\{[0-9A-Fa-f]{1,6}\}|[a-z0"'/\\])"#).ok());

/// The personal data found so far: from its start, its end and kind.
type Taken = BTreeMap<usize, (usize, FindingKind)>;

/// Where the personal data in `text` is, in order.
fn locate(text: &str) -> Vec<(Range<usize>, FindingKind)> {
    let mut taken = Taken::new();
    for detector in &DETECTORS {
        detect(text, detector, &mut taken);
    }
    let range = |(start, (end, kind))| (start..end, kind);
    taken.into_iter().map(range).collect()
}

/// Adds to `taken` the matches of `detector` that stand alone, that it
/// accepts, and that take nothing already taken.
fn detect(text: &str, (kind, pattern, accepts): &Detector, taken: &mut Taken) {
    let Some(pattern) = LazyLock::force(pattern) else {
        return;
    };
    let mut at = 0;
    while let Some(m) = pattern.find_at(text, at) {
        // Every match starts with an ASCII character.
        at = m.start() + 1;
        let good = |range: &Range<usize>| {
            let before = taken.range(..range.end).next_back();
            before.is_none_or(|(_, (end, _))| *end <= range.start)
                && stands_alone(text, range)
                && accepts(&text[range.clone()])
        };
        if let Some(range) = longest(text, pattern, m.range(), good) {
            at = range.end;
            taken.insert(range.start, (range.end, *kind));
        }
    }
}

/// How much of the match to take: all of it, or, when that is not `good`, the
/// longest beginning of it that is. A card number may be followed by its
/// expiry date, which reads as more of the number.
fn longest(
    text: &str,
    pattern: &Regex,
    mut range: Range<usize>,
    good: impl Fn(&Range<usize>) -> bool,
) -> Option<Range<usize>> {
    let start = range.start;
    while !good(&range) {
        // What begins badly is no better for being shorter.
        if !begins_alone(text, start) {
            return None;
        }
        range = pattern.find_at(&text[..range.end - 1], start)?.range();
        if range.start != start {
            return None;
        }
    }
    Some(range)
}

/// Whether the match is not part of a longer word, number, or identifier.
/// Underscores around it are emphasis unless a word is beyond them.
fn stands_alone(text: &str, range: &Range<usize>) -> bool {
    let mut after = text[range.end..].trim_start_matches('_').chars();
    let (next, second) = (after.next(), after.next());
    let joined = next.is_some_and(is_joint) && second.is_some_and(char::is_alphanumeric);
    begins_alone(text, range.start) && !next.is_some_and(char::is_alphanumeric) && !joined
}

/// Whether what begins at `start` does not continue a word or number.
fn begins_alone(text: &str, start: usize) -> bool {
    let mut before = text[..start].trim_end_matches('_').chars().rev();
    let (next, second) = (before.next(), before.next());
    let joined = next.is_some_and(is_joint) && second.is_some_and(char::is_alphanumeric);
    !next.is_some_and(char::is_alphanumeric) && !joined
}

const fn is_joint(c: char) -> bool {
    matches!(c, '-' | '.' | '+')
}

fn digits(text: &str) -> impl DoubleEndedIterator<Item = u32> {
    text.chars().filter_map(|c| c.to_digit(10))
}

/// The check that payment card numbers meet.
fn passes_luhn(text: &str) -> bool {
    let sum: u32 = digits(text)
        .rev()
        .enumerate()
        .map(|(i, digit)| match (i % 2, digit) {
            (0, _) => digit,
            (_, 0..=4) => digit * 2,
            _ => digit * 2 - 9,
        })
        .sum();
    sum > 0 && sum.is_multiple_of(10)
}

/// Area numbers 000, 666, and 900 to 999 are never issued.
fn is_social_security_number(text: &str) -> bool {
    !text.starts_with("000") && !text.starts_with("666") && !text.starts_with('9')
}

/// Leaves out the `git` user of a repository address, and the names of images
/// for dense screens, such as `logo@2x.png`.
fn is_email(text: &str) -> bool {
    let Some((user, domain)) = text.split_once('@') else {
        return false;
    };
    let density = domain
        .split_once('.')
        .and_then(|(label, _)| label.strip_suffix('x'))
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    user != "git" && !density
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<FindingKind> {
        scan_personal_data(text).iter().map(|f| f.kind).collect()
    }

    #[test]
    fn every_pattern_compiles() {
        assert!(DETECTORS.iter().all(|(_, pattern, _)| pattern.is_some()));
    }

    #[test]
    fn finds_each_kind_once() {
        for (text, kind) in [
            ("write to ana.lee+x@mail.example.org.", FindingKind::Email),
            ("<mailto:ana@example.com>", FindingKind::Email),
            ("call 212-555-0143.", FindingKind::Telephone),
            ("call (212) 555-0143", FindingKind::Telephone),
            // Never issued, but written as a telephone number.
            ("call (555) 010-0142", FindingKind::Telephone),
            ("call 1 212 555 0143", FindingKind::Telephone),
            ("call +1 212 555 0143", FindingKind::Telephone),
            ("[call](tel:+442079460958)", FindingKind::Telephone),
            ("call +44 20 7946 0958,", FindingKind::Telephone),
            ("SSN 123-45-6789", FindingKind::SocialSecurityNumber),
            ("card 4111111111111111", FindingKind::PaymentCard),
            ("card 4111 1111 1111 1111", FindingKind::PaymentCard),
            ("card 4111 1111 1111 1111 12/27", FindingKind::PaymentCard),
            ("card 4111 1111 1111 1111 123", FindingKind::PaymentCard),
            ("call +44 20 7946 0958 24h", FindingKind::Telephone),
            ("_ana@example.com_", FindingKind::Email),
            ("_call 212-555-0143_", FindingKind::Telephone),
            ("__123-45-6789__", FindingKind::SocialSecurityNumber),
            ("phone -212-555-0143", FindingKind::Telephone),
            ("card 4111-1111-1111-1111", FindingKind::PaymentCard),
            ("card 3782 822463 10005", FindingKind::PaymentCard),
        ] {
            assert_eq!(kinds(text), [kind], "{text}");
        }
    }

    #[test]
    fn leaves_other_numbers_and_names_alone() {
        for text in [
            "000-12-3456 666-12-3456 912-34-5678",
            "4111 1111 1111 1112",
            "0000000000000000",
            "id: 12345678-1234-4234-8234-123456789012",
            "created: 2025-02-01T09:00:00+05:30",
            "2025-02-01 to 2025-03-04, 1,234,567,890",
            "build 2125550143 took 1738400400000 ms",
            "git@github.com:org/repo.git and logo@2x.png",
            "version 3.212.555.0143",
            "a-123-45-6789-b",
            "id_123-45-6789 and 123-45-6789_id",
        ] {
            assert_eq!(kinds(text), [], "{text}");
        }
    }

    #[test]
    fn other_scripts_do_not_break_the_scan() {
        let digits = "٤١١١١١١١١١١١١١١١ +٤٤ ٢٠ ٧٩٤٦ ٠٩٥٨ 212-555-٠١٤٣é";
        assert_eq!(kinds(digits), []);
        assert_eq!(
            kinds("é212-555-0143é é 212-555-0143 é"),
            [FindingKind::Telephone]
        );
        assert_eq!(mask_personal_data("é 212-555-0143 é"), "é [telephone] é");
    }

    #[test]
    fn a_number_beside_another_is_found_too() {
        let text = "+33 1 23 45 67 89 4111 1111 1111 1111";
        assert_eq!(
            kinds(text),
            [FindingKind::Telephone, FindingKind::PaymentCard]
        );
        assert_eq!(mask_personal_data(text), "[telephone] [payment-card]");
    }

    #[test]
    fn an_escape_in_a_quoted_value_does_not_hide_what_follows() {
        let text = r#""a\n212-555-0143\t123-45-6789\u{a0}212-555-0144\u00a0ana@example.com""#;
        let masked = r#""a\n[telephone]\t[social-security-number]\u{a0}[telephone]\u00a0[email]""#;
        assert_eq!(mask_personal_data(text), masked);
    }

    #[test]
    fn long_runs_take_little_time() {
        let start = std::time::Instant::now();
        for text in [
            format!("a@b.{}1", "c".repeat(1_000_000)),
            "1".repeat(1_000_000),
            "a@b.cc1 ".repeat(100_000),
            "212-555-0143 ".repeat(100_000),
        ] {
            scan_personal_data(&text);
        }
        assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
    }

    #[test]
    fn reports_the_line_and_never_the_text() {
        let found = scan_personal_data("a\n\nana@example.com\n212-555-0143 and 123-45-6789\n");
        let at: Vec<_> = found.iter().map(|f| (f.line, f.kind)).collect();
        assert_eq!(
            at,
            [
                (3, FindingKind::Email),
                (4, FindingKind::Telephone),
                (4, FindingKind::SocialSecurityNumber),
            ]
        );
    }
}
