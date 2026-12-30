//! Texts in pages that leave nothing out (design, "Pages of text").

use mif_retrieval_core::DocId;
use sha2::{Digest, Sha256};

use crate::{ToolError, args};

/// How many characters a page has when the call does not say.
const USUAL: usize = 20_000;
/// The most characters of a page.
const MOST: usize = 50_000;

/// Which page a call asks for.
#[derive(Debug, Clone, Copy)]
pub struct Wanted {
    most: usize,
    offset: usize,
}

/// A part of one of the texts.
#[derive(Debug, PartialEq, Eq)]
pub struct Part<'t> {
    /// Which text.
    pub text: usize,
    /// The characters of it that are on the page.
    pub shown: &'t str,
    /// How many characters of the text come before it.
    pub from: usize,
    /// How many characters it has.
    pub chars: usize,
    /// How many characters the text has.
    pub total: usize,
}

/// A page of texts that follow one another.
#[derive(Debug, PartialEq, Eq)]
pub struct Page<'t> {
    pub parts: Vec<Part<'t>>,
    /// How many characters the texts have.
    pub total: usize,
    /// Where the next page starts, when there is one.
    pub next: Option<usize>,
}

impl Wanted {
    /// The page that starts at `offset` and has at most `most` characters.
    pub fn of(most: Option<usize>, offset: usize) -> Result<Self, ToolError> {
        let most = args::within("max_chars", most.unwrap_or(USUAL), 200, MOST)?;
        Ok(Self { most, offset })
    }

    /// The page of `texts`.
    pub fn page<'t>(self, texts: &[&'t str]) -> Result<Page<'t>, ToolError> {
        let lengths: Vec<usize> = texts.iter().map(|text| text.chars().count()).collect();
        let total: usize = lengths.iter().sum();
        if self.offset > 0 && self.offset >= total {
            let reason = format!("`offset` is past the end: the text has {total} characters");
            return Err(ToolError::Argument(reason));
        }
        let mut page = Page {
            parts: Vec::new(),
            total,
            next: None,
        };
        let (mut skip, mut room, mut read) = (self.offset, self.most, self.offset);
        for (text, (whole, &length)) in texts.iter().zip(&lengths).enumerate() {
            if skip > 0 && skip >= length {
                skip -= length;
                continue;
            }
            let from = std::mem::take(&mut skip);
            let rest = whole.get(byte(whole, from)..).unwrap_or_default();
            let part = if length - from <= room {
                rest
            } else if room < self.most && length <= self.most {
                // The next page has room for all of it.
                ""
            } else {
                start(rest, room)
            };
            let chars = part.chars().count();
            if chars > 0 || length == 0 {
                page.parts.push(Part {
                    text,
                    shown: part,
                    from,
                    chars,
                    total: length,
                });
            }
            read += chars;
            room -= chars;
            if chars < length - from {
                page.next = Some(read);
                break;
            }
        }
        Ok(page)
    }
}

/// Where the character number `place` of `text` starts.
fn byte(text: &str, place: usize) -> usize {
    let mut starts = text.char_indices().map(|(at, _)| at);
    starts.nth(place).unwrap_or(text.len())
}

/// The first `room` characters of `text`, to the last line end among them, or
/// else to the last space.
fn start(text: &str, room: usize) -> &str {
    let part = text.get(..byte(text, room)).unwrap_or(text);
    let end = part.rfind('\n').or_else(|| part.rfind(' '));
    end.and_then(|end| part.get(..=end)).unwrap_or(part)
}

/// What stands for the content of documents whose content hashes are `hashes`,
/// each by its document.
pub fn revision<'h>(hashes: impl IntoIterator<Item = (&'h DocId, &'h str)>) -> String {
    revision_of(
        hashes
            .into_iter()
            .flat_map(|(doc, hash)| [doc.as_str(), hash]),
    )
}

/// What stands for the content that `parts` say.
pub fn revision_of<'p>(parts: impl IntoIterator<Item = &'p str>) -> String {
    let mut sum = Sha256::new();
    for part in parts {
        sum.update(part.as_bytes());
        sum.update(b"\n");
    }
    let sum = sum.finalize();
    let start = sum.iter().take(8);
    let start = start.fold(0_u64, |all, byte| (all << 8) | u64::from(*byte));
    format!("{start:016x}")
}

/// Fails when the caller read `before`, and the content is `now` another.
pub fn same(before: Option<&str>, now: &str) -> Result<(), ToolError> {
    match before {
        Some(before) if before != now => Err(ToolError::Changed),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads all of `texts` in pages of `most`, and gives the parts of each.
    fn read(texts: &[&str], most: usize) -> (Vec<String>, usize) {
        let mut all = vec![String::new(); texts.len()];
        let (mut offset, mut pages) = (0, 0);
        loop {
            let page = Wanted { most, offset }.page(texts).unwrap();
            for part in &page.parts {
                assert_eq!(part.from, all[part.text].chars().count());
                assert_eq!(part.total, texts[part.text].chars().count());
                all[part.text].push_str(part.shown);
            }
            assert!(page.parts.iter().map(|part| part.chars).sum::<usize>() <= most);
            pages += 1;
            match page.next {
                Some(next) => {
                    assert!(next > offset, "{next} {offset}");
                    offset = next;
                },
                None => return (all, pages),
            }
        }
    }

    #[test]
    fn the_pages_joined_are_the_whole_text() {
        let texts = [
            "",
            "één regel\nnog een 🌱 regel\n\n",
            "x",
            "woordzonderspaties_en_heel_lang",
            "a b c d e f g h i j k l\nm n",
            "",
        ];
        for most in 1..90 {
            let (all, _) = read(&texts, most);
            assert_eq!(all, texts, "{most}");
        }
        assert_eq!(read(&texts, 1_000).1, 1);
    }

    #[test]
    fn a_page_ends_at_a_line_and_a_text_that_fits_the_next_is_not_split() {
        let part = |texts: &[&str], most| -> Vec<String> {
            let page = Wanted { most, offset: 0 }.page(texts).unwrap();
            page.parts.iter().map(|p| p.shown.to_string()).collect()
        };
        assert_eq!(part(&["one two\nthree four"], 12), ["one two\n"]);
        assert_eq!(part(&["one two three"], 9), ["one two "]);
        assert_eq!(part(&["one\n", "two three\nfour"], 14), ["one\n"]);
    }

    #[test]
    fn an_offset_past_the_end_is_refused() {
        let page = |offset| Wanted { most: 10, offset }.page(&["four"]);
        assert!(page(3).is_ok() && page(4).is_err());
        let empty = Wanted {
            most: 10,
            offset: 0,
        };
        assert_eq!(empty.page(&[""]).unwrap().parts.len(), 1);
    }
}
