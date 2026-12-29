//! The part of a section that a result shows: whole lines around the passage
//! that was found (design, "Context assembly").

/// The most characters of a section that is shown whole, and of a block.
pub const WHOLE_CHARS: usize = 2_600;
/// How many times that a result may have before the passage stands for it.
const MOST: usize = 4;
/// The fewest letters and digits by which a line is told from another, and by
/// which a line that the passage has a part of is known.
const TELLING: usize = 12;

/// What the text of a result is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// Its whole section.
    Section,
    /// Whole lines of the section around the passage that was found: its
    /// paragraph, list, or table, or of a long one the lines that the passage
    /// is from, under the head of their table.
    Block,
    /// The passage that was found, which is a part of one very long line.
    Passage,
}

impl Shown {
    /// Its name in an answer.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Section => "section",
            Self::Block => "block",
            Self::Passage => "passage",
        }
    }
}

/// What to show of `section` for the `passage` that was found in it. No line
/// is cut.
#[must_use]
pub fn block(section: &str, passage: &str) -> (String, Shown) {
    let chars = |text: &str| text.chars().count();
    if chars(section) <= WHOLE_CHARS {
        return (section.to_string(), Shown::Section);
    }
    let lines: Vec<&str> = section.split('\n').collect();
    let Some((first, last)) = found(&lines, passage) else {
        return (passage.to_string(), Shown::Passage);
    };
    let blank = |line: usize| lines.get(line).is_none_or(|line| line.trim().is_empty());
    let heading = |line: usize| lines.get(line).is_some_and(|line| line.starts_with('#'));
    let mut start = first;
    while start > 0 && !blank(start - 1) && !heading(start) {
        start -= 1;
    }
    let mut end = last;
    while !blank(end + 1) && !heading(end + 1) {
        end += 1;
    }
    let of = |from: usize, to: usize| lines.get(from..=to).unwrap_or_default().join("\n");
    let whole = of(start, end);
    let text = if chars(&whole) <= WHOLE_CHARS {
        whole
    } else {
        // Of a longer block, the lines of the passage and the head of their table.
        let mut head = first;
        while head > 0 && is_row(lines.get(head - 1)) && is_row(lines.get(first)) {
            head -= 1;
        }
        let head = of(head, (head + 1).min(first.saturating_sub(1)));
        let rows = of(first, last);
        if head.is_empty() || first == 0 || !is_row(lines.get(first - 1)) {
            rows
        } else {
            format!("{head}\n{rows}")
        }
    };
    if chars(&text) > MOST * WHOLE_CHARS {
        return (passage.to_string(), Shown::Passage);
    }
    (text, Shown::Block)
}

fn is_row(line: Option<&&str>) -> bool {
    line.is_some_and(|line| line.trim_start().starts_with('|'))
}

/// The first and the last of the `lines` that `passage` is from: the run of
/// lines that has the most of it. A passage has the words of its lines without
/// the addresses of their links, and may start and end within a line.
fn found(lines: &[&str], passage: &str) -> Option<(usize, usize)> {
    let passage = letters(passage);
    if passage.is_empty() {
        return None;
    }
    let keys: Vec<String> = lines.iter().map(|line| letters(line)).collect();
    // The lines that say something, which are the ones to tell apart.
    let said: Vec<usize> = (0..keys.len())
        .filter(|&line| keys.get(line).is_some_and(|key| !key.is_empty()))
        .collect();
    let key = |place: usize| said.get(place).and_then(|&line| keys.get(line));
    let whole = |place: usize| key(place).is_some_and(|key| passage.contains(key.as_str()));
    let starts = |place: usize| key(place).is_some_and(|key| ends_as_starts(key, &passage));
    let ends = |place: usize| key(place).is_some_and(|key| ends_as_starts(&passage, key));
    let mut from = vec![false; keys.len()];
    for (place, &line) in said.iter().enumerate() {
        let holds = key(place).is_some_and(|key| key.contains(&passage));
        // A line that the passage has a part of is next to one that it has
        // whole, or to its other end.
        let first = starts(place) && (whole(place + 1) || ends(place + 1));
        let last = place > 0 && ends(place) && (whole(place - 1) || starts(place - 1));
        if let Some(from) = from.get_mut(line) {
            *from = whole(place) || holds || first || last;
        }
    }
    let telling = |line: usize| keys.get(line).is_some_and(|key| key.len() >= TELLING);
    let is = |line: usize| from.get(line).copied().unwrap_or_default();
    let mut best: Option<(usize, usize, usize)> = None;
    let mut line = 0;
    while line < lines.len() {
        if !(is(line) && telling(line)) {
            line += 1;
            continue;
        }
        let (first, mut last, mut has) = (line, line, 0);
        // A short line between two of the passage's is one of them.
        while line < lines.len() && (is(line) || !telling(line)) {
            if is(line) {
                has += keys.get(line).map_or(0, String::len);
                last = line;
            }
            line += 1;
        }
        if best.is_none_or(|(most, ..)| has > most) {
            best = Some((has, first, last));
        }
    }
    best.map(|(_, first, last)| (first, last))
}

/// Whether `before` ends with what `after` starts with, in at least
/// [`TELLING`] letters and digits.
fn ends_as_starts(before: &str, after: &str) -> bool {
    let Some((end, _)) = after.char_indices().nth(TELLING) else {
        return false;
    };
    let Some(start) = after.get(..end) else {
        return false;
    };
    let places = before.rmatch_indices(start).map(|(at, _)| at);
    places
        .filter_map(|at| before.get(at..))
        .any(|shared| after.starts_with(shared))
}

/// The letters and digits of `text` in lower case, without the addresses of
/// its links: what is between `](` and `)`, and between `[[` and `|`.
fn letters(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let skipped = rest.strip_prefix("](").and_then(|after| {
            let end = after.find(')')?;
            after.get(end + 1..)
        });
        let skipped = skipped.or_else(|| {
            let after = rest.strip_prefix("[[")?;
            let end = after.find(['|', ']'])?;
            after.get(end..)?.strip_prefix('|')
        });
        if let Some(after) = skipped {
            rest = after;
            continue;
        }
        let mut chars = rest.chars();
        if let Some(c) = chars.next().filter(|c| c.is_alphanumeric()) {
            out.extend(c.to_lowercase());
        }
        rest = chars.as_str();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A section of more than [`WHOLE_CHARS`]: a paragraph, a long table, a
    /// long paragraph, and a very long line.
    fn section() -> String {
        let rows = (1..=60).map(|n| format!("| R{n} | row {n} of the long table has words |"));
        let rows: Vec<String> = rows.collect();
        let long = (1..=90).map(|n| format!("Sentence {n} of a paragraph that goes on."));
        let long: Vec<String> = long.collect();
        let one = (1..=900).map(|n| format!("[[note {n}]]"));
        let one: Vec<String> = one.collect();
        format!(
            "## Heading\n\nA short paragraph with a [link](https://a.test/x) in it.\nIts second \
             line.\n\n| Id | Says |\n|---|---|\n{}\n\n{}\n\n{}\n",
            rows.join("\n"),
            long.join("\n"),
            one.join(", ")
        )
    }

    #[test]
    fn a_short_section_is_whole_and_a_paragraph_is_whole() {
        assert_eq!(
            block("# T\n\nall of it", "of it"),
            ("# T\n\nall of it".into(), Shown::Section)
        );
        let section = section();
        // The passage has the words of the link and not its address.
        let (text, shown) = block(&section, "A short paragraph with a link in it. Its second");
        assert_eq!(shown, Shown::Block);
        assert_eq!(
            text,
            "A short paragraph with a [link](https://a.test/x) in it.\nIts second line."
        );
    }

    #[test]
    fn rows_of_a_long_table_come_under_its_head() {
        let section = section();
        let passage = "the long table has words | | R31 | row 31 of the long table has words | \
                       | R32 | row 32 of the long table";
        let (text, shown) = block(&section, passage);
        assert_eq!(shown, Shown::Block);
        let lines: Vec<&str> = text.split('\n').collect();
        assert_eq!(lines[..2], ["| Id | Says |", "|---|---|"]);
        assert_eq!(lines[2], "| R30 | row 30 of the long table has words |");
        assert_eq!(
            lines.last(),
            Some(&"| R32 | row 32 of the long table has words |")
        );
    }

    #[test]
    fn lines_of_a_long_paragraph_are_whole_and_a_very_long_line_is_not_shown() {
        let section = section();
        let passage = "of a paragraph that goes on. Sentence 41 of a paragraph that goes on. Sentence 42 of \
                       a paragraph";
        let (text, shown) = block(&section, passage);
        assert_eq!(shown, Shown::Block);
        let lines: Vec<&str> = text.split('\n').collect();
        assert_eq!(
            lines.first(),
            Some(&"Sentence 40 of a paragraph that goes on.")
        );
        assert_eq!(
            lines.last(),
            Some(&"Sentence 42 of a paragraph that goes on.")
        );
        let passage = "[[note 400]], [[note 401]], [[note 402]]";
        assert_eq!(block(&section, passage), (passage.into(), Shown::Passage));
        assert_eq!(
            block(&section, "nothing of this is there at all"),
            ("nothing of this is there at all".into(), Shown::Passage)
        );
    }
}
