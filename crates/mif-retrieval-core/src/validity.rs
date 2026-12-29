//! Validity windows of documents and edges.

use std::sync::LazyLock;
use std::time::Duration;

use chrono::TimeDelta;
use regex::Regex;
use serde_json::Value;

use crate::Instant;

/// A half-open span of time: from `from`, up to but not at `until`. A missing
/// bound is open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Window {
    /// The first instant inside the window.
    pub from: Option<Instant>,
    /// The first instant after the window.
    pub until: Option<Instant>,
}

impl Window {
    /// Whether `at` is inside the window.
    pub fn contains(&self, at: Instant) -> bool {
        self.from.is_none_or(|from| from <= at) && self.until.is_none_or(|until| at < until)
    }

    /// The instants inside both windows.
    #[must_use]
    pub fn intersect(&self, other: &Self) -> Self {
        Self {
            from: self.from.max(other.from),
            until: match (self.until, other.until) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            },
        }
    }

    /// The validity window of a document, from its JSON-LD projection.
    ///
    /// It starts at `temporal.validFrom`. It ends at the earlier of
    /// `temporal.validUntil` and `temporal.recordedAt` (else `created`) plus
    /// `temporal.ttl`. A value that does not parse is ignored.
    ///
    /// ```
    /// use mif_retrieval_core::{Instant, Window};
    ///
    /// let window = Window::of_document(&serde_json::json!({
    ///     "created": "2026-01-01T00:00:00Z",
    ///     "temporal": { "validFrom": "2026-02-01T00:00:00Z", "ttl": "P1Y" },
    /// }));
    /// assert!(!window.contains(Instant::parse("2026-01-15").unwrap()));
    /// assert!(window.contains(Instant::parse("2026-12-31").unwrap()));
    /// assert!(!window.contains(Instant::parse("2027-01-01").unwrap()));
    /// ```
    pub fn of_document(projection: &Value) -> Self {
        let instant = |key: &str| temporal_instant(projection, key);
        let lapses = lapse(projection);
        Self {
            from: instant("validFrom"),
            until: None,
        }
        .intersect(&Self {
            from: None,
            until: instant("validUntil"),
        })
        .intersect(&Self {
            from: None,
            until: lapses,
        })
    }
}

/// When a document's `temporal.ttl` runs out: that long after
/// `temporal.recordedAt`, else after `created`.
pub fn lapse(projection: &Value) -> Option<Instant> {
    let ttl = projection.get("temporal")?.get("ttl")?.as_str()?;
    let recorded = temporal_instant(projection, "recordedAt")
        .or_else(|| Instant::parse(projection.get("created")?.as_str()?).ok())?;
    let lapses = recorded.0.checked_add_signed(parse_duration(ttl)?)?;
    Some(Instant(lapses))
}

fn temporal_instant(projection: &Value, key: &str) -> Option<Instant> {
    Instant::parse(projection.get("temporal")?.get(key)?.as_str()?).ok()
}

static DURATION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let n = r"(\d+(?:\.\d+)?)";
    Regex::new(&format!(
        "^P(?:{n}Y)?(?:{n}M)?(?:{n}W)?(?:{n}D)?(?:T(?:{n}H)?(?:{n}M)?(?:{n}S)?)?$"
    ))
    .ok()
});

/// Parses an ISO 8601 duration with years of 365 days, months of 30 days, and
/// weeks of 7 days, as the plugin's `durationMs` does.
///
/// ```
/// use mif_retrieval_core::parse_duration;
///
/// assert_eq!(parse_duration("P1Y2M").unwrap().num_days(), 425);
/// assert_eq!(parse_duration("P0.5DT6H").unwrap().num_hours(), 18);
/// assert_eq!(parse_duration("P"), None);
/// assert_eq!(parse_duration("90 days"), None);
/// ```
pub fn parse_duration(raw: &str) -> Option<TimeDelta> {
    const SECONDS: [f64; 7] = [
        365.0 * 86_400.0,
        30.0 * 86_400.0,
        7.0 * 86_400.0,
        86_400.0,
        3_600.0,
        60.0,
        1.0,
    ];
    let s = raw.trim();
    if s == "P" || s.ends_with('T') {
        return None;
    }
    let found = DURATION.as_ref()?.captures(s)?;
    let seconds = found
        .iter()
        .skip(1)
        .zip(SECONDS)
        .filter_map(|(part, unit)| Some(part?.as_str().parse::<f64>().ok()? * unit))
        .sum();
    TimeDelta::from_std(Duration::try_from_secs_f64(seconds).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> Instant {
        Instant::parse(s).unwrap()
    }

    #[test]
    fn the_earlier_end_wins() {
        let doc = |until: &str, ttl: &str| {
            Window::of_document(&serde_json::json!({
                "created": "2020-01-01",
                "temporal": {"recordedAt": "2026-01-01", "validUntil": until, "ttl": ttl},
            }))
        };
        assert_eq!(doc("2026-01-05", "P1W").until, Some(at("2026-01-05")));
        assert_eq!(doc("2026-02-01", "P1W").until, Some(at("2026-01-08")));
        assert_eq!(doc("2026-02-01", "soon").until, Some(at("2026-02-01")));
        assert_eq!(doc("2026-02-01", "P1W").from, None);
        assert_eq!(
            Window::of_document(&serde_json::json!({})),
            Window::default()
        );
    }

    #[test]
    fn intersection_keeps_open_bounds() {
        let a = Window {
            from: Some(at("2026-01-01")),
            until: None,
        };
        let b = Window {
            from: None,
            until: Some(at("2026-03-01")),
        };
        let both = a.intersect(&b);
        assert_eq!(
            (both.from, both.until),
            (Some(at("2026-01-01")), Some(at("2026-03-01")))
        );
        assert!(both.contains(at("2026-01-01")));
        assert!(!both.contains(at("2026-03-01")));
    }
}
