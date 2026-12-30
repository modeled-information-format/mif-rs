//! What a line of a document asserts: its figures, its dates, and its words.
//! Ports of the plugin's `lineFigures`, `contentStems`, and `proseLines`.

use std::collections::{BTreeSet, HashSet};
use std::sync::LazyLock;

use crate::pattern::Pattern;

/// The figures and dates that a line asserts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Figures {
    /// Numbers with a unit, and numbers of two or more digits.
    pub figures: Vec<String>,
    /// ISO 8601 dates.
    pub dates: Vec<String>,
}

/// A line of prose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProseLine<'t> {
    /// Its number, as it was given.
    pub line: usize,
    /// The line.
    pub text: &'t str,
}

/// Words that say nothing of what a line is about.
const STOP: &str = "a an the and or but if of to in on for with by at from as is are was were be \
    been being this that these those it its we our you your they their he she his her i me my not \
    no yes ok okay so then than there here when where who what which why how all any each has have \
    had will would can could should may might must also into over under about after before between \
    per via more most less some such only same other monday tuesday wednesday thursday friday \
    saturday sunday january february march april may june july august september october november \
    december today tomorrow yesterday week month year note notes source sources summary section see";

static STOPPED: LazyLock<HashSet<&str>> = LazyLock::new(|| STOP.split_whitespace().collect());
static WORD: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\p{L}[\p{L}\-]{3,}"));

/// What stands for a link, an address, a comment, or code: no words of the
/// line's own.
static MARKUP: LazyLock<Vec<Pattern>> = LazyLock::new(|| {
    let patterns = [
        r"!?\[\[[^\]]*\]\]",
        r"!?\[[^\]]*\]\([^)]*\)",
        r"https?://\S+",
        r"%%.*?%%",
        r"`[^`]*`",
    ];
    patterns.map(Pattern::new).into()
});

/// The name of a file, which says nothing with its numbers.
pub(crate) const FILE_NAME: &str = r"(?i)[\w/&'\-]+(?:\.[\w&'\-]+)*\.(?:md|markdown|pdf|json|ya?ml|csv|tsv|txt|png|jpe?g|gif|svg|html?|docx?|xlsx?|pptx?)\b";

/// What has digits and is no figure, in the order to take it out, with what
/// to put there: fields, list markers with a leading date, reference labels,
/// UUIDs, the time after a date, clock times, file names, and locators.
static NOT_FIGURES: LazyLock<Vec<(Pattern, &str)>> = LazyLock::new(|| {
    let patterns = [
        (r"(?i)\[[a-z_\-]+::[^\]]*\]", " "),
        (
            r"^\s*(?:[\-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?(?:\d{4}-\d{2}-\d{2}\s)?",
            " ",
        ),
        (r"^\s*\[\d+\]\s+", " "),
        (
            r"(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b",
            " ",
        ),
        (
            r"\b(\d{4}-\d{2}-\d{2})T[\d:.]+(?:Z|[+\-]\d{2}:?\d{2})?",
            "$1",
        ),
        (r"\b\d{1,2}:\d{2}(?::\d{2})?\b", " "),
        (FILE_NAME, " "),
        (r"§\s?\d+(?:\.\d+)*", " "),
        (
            r"(?i)\b(?:lines?|L|rows?|slides?|pages?|p\.|pp\.|sections?|chapters?|steps?|figures?|fig\.|tables?|appendix|phases?|versions?|levels?|v)\s?\d+(?:\.\d+)*(?:\s*[\-–/]\s*\d+(?:\.\d+)*|\s*(?:to|and|or|,)\s*\d+(?:\.\d+)*(?!\d)(?!\s+(?!(?:of|in|on|and|or|to)\b)\p{L}))*",
            " ",
        ),
        (r"\bv?\d+\.\d+\.\d+[\w.+\-]*", " "),
        // Identifiers: parts that start with a capital, joined by hyphens,
        // with a digit in one of them.
        (
            r"\b(?=[A-Za-z0-9\-]*\d)[A-Z][A-Za-z0-9]*(?:-[A-Za-z0-9]+)+\b",
            " ",
        ),
        (r"\b(?:Q[1-4]|P\d+[DWMY])\b", " "),
        // The comma between thousands.
        (r"(\d),(?=\d{3})", "$1"),
    ];
    patterns.map(|(p, to)| (Pattern::new(p), to)).into()
});

static ISO_DATE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\b\d{4}-\d{2}-\d{2}\b"));
static FIGURE: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(
        r"(?:^|[^\w.])\$?(\d+(?:\.\d+)?)(?=\s*(?:%|x\b|×|percent|k\b|K\b|M\b|B\b|bn\b)|(?![\w]))",
    )
});
static UNIT: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^\s*(?:%|x\b|×|percent)"));

pub(crate) static FENCE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^\s*(?:```|~~~)"));
static HEADING: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^(#{1,6})\s"));
static MIRROR: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"^#{1,6}\s+(?:Relationships|Citations)\s*$"));
static NO_PROSE: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"^\s*(?:$|!\[|%%|\|?[\s:|\-]+\|?\s*$)"));

/// `line` without links, addresses, comments, and code.
pub(crate) fn prose(line: &str) -> String {
    let mut text = line.to_string();
    for pattern in MARKUP.iter() {
        text = pattern.replace(&text, " ").into_owned();
    }
    text
}

/// The words of `text` that say what it is about, cut to five letters, so
/// that forms of one word are equal.
pub fn content_stems(text: &str) -> BTreeSet<String> {
    let text = text.to_lowercase();
    let words = WORD.all(&text).map(|found| found[0].to_string());
    let words = words.filter(|word| !STOPPED.contains(word.as_str()));
    words.map(|word| word.chars().take(5).collect()).collect()
}

/// The words of `line` itself, as [`content_stems`] gives them.
pub fn stems(line: &str) -> BTreeSet<String> {
    content_stems(&prose(line))
}

/// The figures and dates that `line` asserts. Identifiers, link text,
/// addresses, code, times, versions, file names, the leading date of a list
/// item, and locators such as "page 3" are none.
pub fn figures(line: &str) -> Figures {
    let mut text = prose(line);
    for (pattern, to) in NOT_FIGURES.iter() {
        text = pattern.replace(&text, to).into_owned();
    }
    let dates = ISO_DATE.all(&text).map(|d| d[0].to_string()).collect();
    let text = ISO_DATE.replace(&text, " ");
    let mut figures = Vec::new();
    for found in FIGURE.all(&text) {
        let rest = found.get(0).and_then(|all| text.get(all.end()..));
        let unit = rest.is_some_and(|rest| UNIT.is_match(rest));
        let number = found.get(1).map_or("", |number| number.as_str());
        if number.len() > 1 || unit {
            figures.push(number.to_string());
        }
    }
    Figures { figures, dates }
}

/// Whether `line` is a Markdown heading.
pub fn is_heading(line: &str) -> bool {
    HEADING.is_match(line)
}

/// The lines of prose among numbered `lines` of a document's body. Headings,
/// embeds, comments, fenced code, table rules, and the sections that mirror
/// the frontmatter (Relationships and Citations) are none.
pub fn prose_lines<'t>(lines: impl IntoIterator<Item = (usize, &'t str)>) -> Vec<ProseLine<'t>> {
    let mut found = Vec::new();
    let mut fenced = false;
    // The level of the heading of the mirror section; 0 outside one.
    let mut mirror = 0;
    for (line, text) in lines {
        if FENCE.is_match(text) {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let heading = HEADING.all(text).next().map(|found| found[1].len());
        if let Some(level) = heading {
            if MIRROR.is_match(text.trim()) {
                mirror = level;
            } else if level <= mirror {
                mirror = 0;
            }
            continue;
        }
        if mirror == 0 && !NO_PROSE.is_match(text) {
            found.push(ProseLine { line, text });
        }
    }
    found
}

/// The lines of prose of `before` that `after` does not have, without the
/// space around them.
pub fn removed_lines(before: &str, after: &str) -> Vec<String> {
    let kept: HashSet<&str> = after.split('\n').map(str::trim).collect();
    let lines = prose_lines(before.split('\n').enumerate());
    let lines = lines.into_iter().map(|line| line.text.trim());
    let removed = lines.filter(|line| !kept.contains(line));
    removed.map(str::to_string).collect()
}

/// The plugin's tests of these in `tests/claims.test.ts`.
#[cfg(test)]
mod tests {
    use super::*;

    fn found(line: &str) -> (Vec<String>, Vec<String>) {
        let found = figures(line);
        (found.figures, found.dates)
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn every_pattern_can_be_read() {
        let one = [
            &WORD, &ISO_DATE, &FIGURE, &UNIT, &FENCE, &HEADING, &MIRROR, &NO_PROSE,
        ];
        assert!(one.iter().all(|pattern| pattern.is_readable()));
        assert!(MARKUP.iter().all(Pattern::is_readable));
        assert!(NOT_FIGURES.iter().all(|(pattern, _)| pattern.is_readable()));
    }

    #[test]
    fn figures_are_numbers_with_a_unit_or_two_digits_and_dates() {
        let line = "Throughput rose 45% to 1,200 requests, a 3x gain, by 2026-03-01.";
        let expected = (strings(&["45", "1200", "3"]), strings(&["2026-03-01"]));
        assert_eq!(found(line), expected);
        let line = "It costs $4.5M and serves 9 teams.";
        assert_eq!(found(line), (strings(&["4.5"]), vec![]));
    }

    #[test]
    fn a_figure_that_only_follows_a_locator_is_kept() {
        assert_eq!(found("After step 3 and 45 widgets failed").0, ["45"]);
        let line = "See lines 12 and 14, pages 30 to 32 of the report, and rows 10-20";
        assert!(found(line).0.is_empty());
    }

    #[test]
    fn identifiers_links_code_times_versions_and_locators_are_no_figures() {
        for line in [
            "See CON-P-92 and EXP-2026-03 in [[Report 2025]].",
            "Read [the 2024 plan](plans/plan-2024.md) at https://example.test/v/2030/page.",
            "Run `sleep 30` as in notes-17.md, at 10:45 or 00:14:32.",
            "Release 2.14.0 (see page 12, lines 40-52, §5.4.1, step 11, Q3, P30D).",
            "- 2026-04-02 Decided to go ahead.",
            "Record 7b3c1e90-5a2f-4c8d-9e10-2f6a4b8c1d3e was kept.",
            "12. A numbered item.",
            "- [23] Kit: [Routing model](routing.md) and the records linked above.",
        ] {
            assert_eq!(figures(line), Figures::default(), "{line}");
        }
        let line = "[7] Pricing page, read 2026-11-03.";
        assert_eq!(found(line), (vec![], strings(&["2026-11-03"])));
        let line = "- [23] Costs rose 40% ([12] in the appendix).";
        assert_eq!(found(line).0, ["40", "12"]);
    }

    #[test]
    fn a_time_after_a_date_goes_and_the_date_stays() {
        let line = "At 2026-03-01T10:45:00Z it was up.";
        assert_eq!(found(line), (vec![], strings(&["2026-03-01"])));
    }

    #[test]
    fn prose_is_without_headings_code_embeds_comments_and_mirrors() {
        let body = "# T\none\n```\n45 in code\n```\n![[img.png]]\n%% hidden %%\n\
            ## Relationships\n\n- relates-to [B](/b.md)\n### Sub\nstill mirror\n## After\ntwo\n\
            | --- | --- |";
        let lines = prose_lines(body.split('\n').enumerate());
        let lines: Vec<_> = lines.iter().map(|l| (l.line, l.text)).collect();
        assert_eq!(lines, [(1, "one"), (13, "two")]);
    }

    #[test]
    fn removed_lines_are_those_an_edit_took_out() {
        let before = "# T\n\nkept\nold one\n\n## Relationships\n\n- relates-to [B](/b.md)\n";
        assert_eq!(removed_lines(before, "# T\n\nkept\nnew one\n"), ["old one"]);
    }
}
