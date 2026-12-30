//! Instants: points in time in UTC (design decision D18).

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::CoreError;

/// A point in time, in Coordinated Universal Time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Instant(pub DateTime<Utc>);

/// Date-time forms with a numeric offset but no seconds, which RFC 3339
/// requires and ISO 8601 does not.
const OFFSET_FORMATS: &[&str] = &["%Y-%m-%dT%H:%M%:z", "%Y-%m-%d %H:%M%:z"];

/// Date-time forms without an offset, tried in order.
const NAIVE_FORMATS: &[&str] = &[
    "%Y-%m-%dT%H:%M:%S%.f",
    "%Y-%m-%dT%H:%M",
    "%Y-%m-%d %H:%M:%S%.f",
    "%Y-%m-%d %H:%M",
];

impl Instant {
    /// Parses an ISO 8601 date or date-time.
    ///
    /// A date-time with an offset or `Z` is converted to UTC. A date-time
    /// without one is read as UTC, not as local time, as in an argument that a
    /// person types (D18); a document that has one in a MIF field is not valid
    /// and does not get here. A date alone is the start of that day in UTC.
    ///
    /// ```
    /// use mif_retrieval_core::Instant;
    ///
    /// let z = Instant::parse("2026-03-01T12:00:00Z").unwrap();
    /// assert_eq!(Instant::parse("2026-03-01T12:00:00").unwrap(), z);
    /// assert_eq!(Instant::parse("2026-03-01T14:00:00+02:00").unwrap(), z);
    /// assert_eq!(Instant::parse("2026-03-01").unwrap().to_string(), "2026-03-01T00:00:00Z");
    /// assert!(Instant::parse("March 2026").is_err());
    /// ```
    pub fn parse(raw: &str) -> Result<Self, CoreError> {
        let s = raw.trim();
        if !starts_with_full_date(s) {
            return Err(CoreError::InvalidInstant(raw.to_string()));
        }
        if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
            return Ok(Self(dt.with_timezone(&Utc)));
        }
        if let Some(dt) = OFFSET_FORMATS
            .iter()
            .find_map(|f| DateTime::parse_from_str(s, f).ok())
        {
            return Ok(Self(dt.with_timezone(&Utc)));
        }
        if let Some(head) = s.strip_suffix('Z').or_else(|| s.strip_suffix('z'))
            && let Some(naive) = parse_naive(head)
        {
            return Ok(Self(naive.and_utc()));
        }
        if let Some(naive) = parse_naive(s) {
            return Ok(Self(naive.and_utc()));
        }
        if let Ok(date) = NaiveDate::parse_from_str(s, "%Y-%m-%d")
            && let Some(start) = date.and_hms_opt(0, 0, 0)
        {
            return Ok(Self(start.and_utc()));
        }
        Err(CoreError::InvalidInstant(raw.to_string()))
    }

    /// The current instant.
    pub fn now() -> Self {
        Self(Utc::now())
    }
}

/// How old an index is, for whoever reads an answer from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct IndexAge {
    /// When the index was built. A document that was added, changed, or removed
    /// since is not in it as it is now.
    pub built_at: Instant,
    /// How many whole seconds ago that was; 0 when it is still to come.
    pub age_seconds: u64,
}

impl IndexAge {
    /// The age at `now` of an index that was built at `built_at`.
    ///
    /// ```
    /// use mif_retrieval_core::{IndexAge, Instant};
    ///
    /// let built = Instant::parse("2026-03-01").unwrap();
    /// let now = Instant::parse("2026-03-02").unwrap();
    /// assert_eq!(IndexAge::at(built, now).age_seconds, 86_400);
    /// assert_eq!(IndexAge::at(now, built).age_seconds, 0);
    /// ```
    #[must_use]
    pub fn at(built_at: Instant, now: Instant) -> Self {
        let seconds = (now.0 - built_at.0).num_seconds();
        Self {
            built_at,
            age_seconds: u64::try_from(seconds).unwrap_or(0),
        }
    }
}

/// Whether `s` starts with `YYYY-MM-DD`. chrono's `%Y` also accepts shorter
/// years, which would read `26-12-31` as the year 26.
fn starts_with_full_date(s: &str) -> bool {
    s.len() >= 10
        && s.bytes().take(10).enumerate().all(|(k, b)| {
            if matches!(k, 4 | 7) {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

fn parse_naive(s: &str) -> Option<NaiveDateTime> {
    NAIVE_FORMATS
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(s, f).ok())
}

impl fmt::Display for Instant {
    /// RFC 3339 in UTC with `Z`, with fractional seconds only when present.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.to_rfc3339_opts(SecondsFormat::AutoSi, true))
    }
}

impl FromStr for Instant {
    type Err = CoreError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl TryFrom<String> for Instant {
    type Error = CoreError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::parse(&s)
    }
}

impl From<Instant> for String {
    fn from(i: Instant) -> Self {
        i.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms() {
        let want = "2026-03-01T12:00:00Z";
        for s in [
            "2026-03-01T12:00:00Z",
            "2026-03-01T12:00Z",
            "2026-03-01T14:00+02:00",
            "2026-03-01 14:00+02:00",
            "2026-03-01T12:00",
            "2026-03-01 12:00:00",
            "2026-03-01T12:00:00.000Z",
            " 2026-03-01T07:00:00-05:00 ",
        ] {
            assert_eq!(Instant::parse(s).unwrap().to_string(), want, "{s}");
        }
        assert_eq!(
            Instant::parse("2026-03-01T12:00:00.250Z")
                .unwrap()
                .to_string(),
            "2026-03-01T12:00:00.250Z"
        );
    }

    /// Commands read an argument through `FromStr`, and tools through serde.
    #[test]
    fn an_argument_without_a_time_zone_is_in_utc() {
        let want = Instant::parse("2026-07-02T10:30:00Z").unwrap();
        for typed in ["2026-07-02T10:30:00", "2026-07-02T10:30"] {
            assert_eq!(typed.parse::<Instant>().unwrap(), want);
            let json = format!("\"{typed}\"");
            assert_eq!(serde_json::from_str::<Instant>(&json).unwrap(), want);
        }
    }

    #[test]
    fn rejects() {
        for s in [
            "",
            "2026",
            "2026-13-01",
            "yesterday",
            "2026-02-30",
            "26-12-31",
            "26-12-31T00:00",
            "2026-3-1",
        ] {
            assert!(Instant::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn orders_and_serializes() {
        let a = Instant::parse("2026-01-01").unwrap();
        let b = Instant::parse("2026-01-01T00:00:01Z").unwrap();
        assert!(a < b);
        let json = serde_json::to_string(&a).unwrap();
        assert_eq!(json, "\"2026-01-01T00:00:00Z\"");
        assert_eq!(serde_json::from_str::<Instant>(&json).unwrap(), a);
    }
}
