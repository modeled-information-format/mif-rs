//! The date expressions a question may hold (design, "Date expressions").

use chrono::{DateTime, Datelike, NaiveDate, TimeDelta, Utc};
use mif_retrieval_core::{Instant, parse_duration};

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

/// The instant that the first date expression in `question` names, for a
/// request made at `now`; none when it has none.
///
/// ```
/// use mif_retrieval_core::Instant;
/// use mif_retrieval_pipeline::date_expression;
///
/// let now = Instant::parse("2026-12-16").unwrap();
/// let found = date_expression("Who owned the roadmap as of March 2026?", now);
/// assert_eq!(found.unwrap().to_string(), "2026-03-01T00:00:00Z");
/// assert_eq!(date_expression("Who owns the roadmap?", now), None);
/// ```
pub fn date_expression(question: &str, now: Instant) -> Option<Instant> {
    let lowercase = question.to_lowercase();
    let words: Vec<&str> = lowercase
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .collect();
    (0..words.len()).find_map(|start| expression(words.get(start..)?, now))
}

/// The instant of the expression that `words` starts with.
fn expression(words: &[&str], now: Instant) -> Option<Instant> {
    match words {
        ["before", rest @ ..] => {
            let Instant(instant) = form(rest, now).or_else(|| year(rest))?;
            Some(Instant(instant.checked_sub_signed(TimeDelta::seconds(1))?))
        },
        ["as", "of", rest @ ..] | ["after" | "on" | "since" | "until" | "in", rest @ ..] => {
            form(rest, now).or_else(|| year(rest))
        },
        _ => form(words, now),
    }
}

/// The instant of the form that `words` starts with, apart from a year, which
/// alone may be any number.
fn form(words: &[&str], now: Instant) -> Option<Instant> {
    let ago = |count: &str, unit: &str| {
        let unit = match unit.strip_suffix('s').unwrap_or(unit) {
            "year" => 'Y',
            "month" => 'M',
            "week" => 'W',
            "day" => 'D',
            _ => return None,
        };
        count.bytes().all(|b| b.is_ascii_digit()).then_some(())?;
        let span = parse_duration(&format!("P{count}{unit}"))?;
        Some(Instant(now.0.checked_sub_signed(span)?))
    };
    match words {
        ["yesterday", ..] => ago("1", "day"),
        ["last", unit @ ("year" | "month" | "week"), ..] => ago("1", unit),
        [count, unit, "ago", ..] => ago(count, unit),
        [word, next, ..] => month_or_quarter(word, next),
        _ => None,
    }
    .or_else(|| {
        let word = words.first()?.to_uppercase();
        // A date alone, or one with a time.
        Instant::parse(&word).ok().or_else(|| {
            let (year, month) = word.split_once('-')?;
            (year.len() == 4 && month.len() == 2).then_some(())?;
            start(number(year)?, number(month)?)
        })
    })
}

/// The start of `march 2026` or `q3 2025`.
fn month_or_quarter(word: &str, year: &str) -> Option<Instant> {
    let year = number(year).filter(|_| year.len() == 4)?;
    let quarter = word
        .strip_prefix('q')
        .and_then(number)
        .filter(|q| (1..=4).contains(q));
    let month = match quarter {
        Some(quarter) => quarter * 3 - 2,
        None => u32::try_from(MONTHS.iter().position(|month| *month == word)?).ok()? + 1,
    };
    start(year, month)
}

/// The start of the year that `words` starts with. Any other number, as in
/// `after 1000 users`, is no year.
fn year(words: &[&str]) -> Option<Instant> {
    let year = number(words.first()?).filter(|year| (1900..2100).contains(year))?;
    start(year, 1)
}

fn number(digits: &str) -> Option<u32> {
    digits.bytes().all(|b| b.is_ascii_digit()).then_some(())?;
    digits.parse().ok()
}

fn start(year: u32, month: u32) -> Option<Instant> {
    let date = NaiveDate::from_ymd_opt(i32::try_from(year).ok()?, month, 1)?;
    let start: DateTime<Utc> = date.and_hms_opt(0, 0, 0)?.and_utc();
    (start.year() >= 1000).then_some(Instant(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_form_has_its_instant() {
        let now = Instant::parse("2026-12-16T10:00:00Z").unwrap();
        for (question, instant) in [
            ("what held on 2026-03-01?", "2026-03-01T00:00:00Z"),
            ("state at 2026-03-01T12:00Z please", "2026-03-01T12:00:00Z"),
            ("at 2026-03-01T14:00:00+02:00", "2026-03-01T12:00:00Z"),
            ("decisions of March 2026.", "2026-03-01T00:00:00Z"),
            ("decisions of 2026-03", "2026-03-01T00:00:00Z"),
            ("what was decided in 2025?", "2025-01-01T00:00:00Z"),
            ("the Q3 2025 plan", "2025-07-01T00:00:00Z"),
            ("As of 2026-01-15, who led it?", "2026-01-15T00:00:00Z"),
            // Whatever follows it.
            (
                "As of 2026-01-15 what was the plan?",
                "2026-01-15T00:00:00Z",
            ),
            ("before 2026-03-01 when was it", "2026-02-28T23:59:59Z"),
            ("those of 2026-03 from the board", "2026-03-01T00:00:00Z"),
            ("on 2026-03-01 2025 was over", "2026-03-01T00:00:00Z"),
            ("as of 2024", "2024-01-01T00:00:00Z"),
            ("before March 2026", "2026-02-28T23:59:59Z"),
            ("before 2025", "2024-12-31T23:59:59Z"),
            ("after Q1 2026", "2026-01-01T00:00:00Z"),
            ("since 2025", "2025-01-01T00:00:00Z"),
            ("until 2026-02-01", "2026-02-01T00:00:00Z"),
            ("the owner 3 months ago", "2026-09-17T10:00:00Z"),
            ("1 week ago", "2026-12-09T10:00:00Z"),
            ("who led it last year", "2025-12-16T10:00:00Z"),
            ("yesterday's state, yesterday", "2026-12-15T10:00:00Z"),
            ("as of 2024 or in 2025", "2024-01-01T00:00:00Z"),
        ] {
            let found = date_expression(question, now).map(|found| found.to_string());
            assert_eq!(found.as_deref(), Some(instant), "{question}");
        }
    }

    #[test]
    fn anything_else_is_no_date() {
        let now = Instant::parse("2026-12-16").unwrap();
        for question in [
            "",
            "the 2025 roadmap",
            "what may change",
            "March",
            "Q5 2025",
            "in 20255",
            "2026-13",
            "the last release",
            "x months ago",
            "99999999999999999999 years ago",
            "a while ago",
            "in 0001",
            "what changed after 1000 users",
            "how it fails in 4096 cases",
        ] {
            assert_eq!(date_expression(question, now), None, "{question}");
        }
    }
}
