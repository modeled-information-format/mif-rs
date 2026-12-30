//! The `date-time` format as these validators assert it.
//!
//! JSON Schema's `date-time` is an RFC 3339 date-time. Two wider forms are
//! accepted here, each for a stated reason:
//!
//! - a date alone (`2026-07-03`), because documents written before the format
//!   was asserted carry one in `created` and `modified`, and a date with no
//!   time is still a point a reader can place;
//! - a space between the date and the time (`2026-07-03 10:30:00Z`), which
//!   RFC 3339 section 5.6 allows and the MIF repository's own checks
//!   (`ajv-formats`) accept.
//!
//! A value that is no date at all (`yesterday`) is refused.

/// Whether `value` is a date-time, or a date alone.
///
/// This is what `date-time` means to the validators of this crate. Another
/// check gives its own validator this function, so that both accept the same.
///
/// # Examples
///
/// ```
/// assert!(mif_schema::is_date_time("2026-07-03T10:30:00Z"));
/// assert!(mif_schema::is_date_time("2026-07-03"));
/// assert!(!mif_schema::is_date_time("yesterday"));
/// ```
#[must_use]
pub fn is_date_time(value: &str) -> bool {
    let bytes = value.as_bytes();
    let Some(date) = bytes.get(..10) else {
        return false;
    };
    if !is_date(date) {
        return false;
    }
    match bytes.get(10..) {
        Some([]) => true,
        Some([b'T' | b't' | b' ', time @ ..]) => is_time_with_offset(time),
        _ => false,
    }
}

/// The number that `digits` spells, if every byte is an ASCII digit.
fn number(digits: &[u8]) -> Option<u32> {
    digits.iter().try_fold(0_u32, |total, byte| {
        byte.is_ascii_digit()
            .then(|| total * 10 + u32::from(byte - b'0'))
    })
}

/// Whether `date` is `YYYY-MM-DD` and names a day that exists.
fn is_date(date: &[u8]) -> bool {
    let [y0, y1, y2, y3, b'-', m0, m1, b'-', d0, d1] = date else {
        return false;
    };
    let (Some(year), Some(month), Some(day)) = (
        number(&[*y0, *y1, *y2, *y3]),
        number(&[*m0, *m1]),
        number(&[*d0, *d1]),
    ) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// Whether `time` is `HH:MM:SS`, an optional fraction, and an offset (`Z` or
/// `+HH:MM` or `-HH:MM`). A second of `60` is a leap second.
fn is_time_with_offset(time: &[u8]) -> bool {
    let Some(([h0, h1, b':', m0, m1, b':', s0, s1], rest)) = time.split_first_chunk::<8>() else {
        return false;
    };
    let in_range = |digits: [u8; 2], most: u32| number(&digits).is_some_and(|n| n <= most);
    if !(in_range([*h0, *h1], 23) && in_range([*m0, *m1], 59) && in_range([*s0, *s1], 60)) {
        return false;
    }
    let offset = match rest {
        [b'.', fraction @ ..] => {
            let digits = fraction.iter().take_while(|b| b.is_ascii_digit()).count();
            if digits == 0 {
                return false;
            }
            &fraction[digits..]
        },
        other => other,
    };
    match offset {
        [b'Z' | b'z'] => true,
        [b'+' | b'-', h0, h1, b':', m0, m1] => in_range([*h0, *h1], 23) && in_range([*m0, *m1], 59),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::is_date_time;

    #[test]
    fn a_date_time_with_its_offset_is_one() {
        for value in [
            "2026-07-02T10:30:00Z",
            "2026-07-02t10:30:00z",
            "2026-07-02 10:30:00Z",
            "2026-07-02T10:30:00.123+05:30",
            "2026-07-02T10:30:00-08:00",
            "2016-12-31T23:59:60Z",
            "2024-02-29T00:00:00Z",
        ] {
            assert!(is_date_time(value), "{value}");
        }
    }

    #[test]
    fn a_date_alone_is_accepted() {
        assert!(is_date_time("2026-07-03"));
        assert!(is_date_time("2024-02-29"));
    }

    #[test]
    fn what_is_no_date_is_refused() {
        for value in [
            "yesterday",
            "",
            "2026",
            "2026-7-3",
            "2026-13-01",
            "2026-02-29",
            "2026-04-31",
            "2026-07-02T",
            "2026-07-02T10:30:00",
            "2026-07-02T10:30Z",
            "2026-07-02T24:00:00Z",
            "2026-07-02T10:60:00Z",
            "2026-07-02T10:30:00.Z",
            "2026-07-02T10:30:00+0530",
            "2026-07-02T10:30:00Z trailing",
            "2026-07-02X10:30:00Z",
            "\u{661}\u{662}\u{663}\u{664}-07-02",
        ] {
            assert!(!is_date_time(value), "{value}");
        }
    }
}
