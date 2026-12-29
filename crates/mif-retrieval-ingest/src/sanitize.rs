//! Removing text that a reader of the document does not see (Requirement
//! 16.1), so that it cannot reach a model through the index.

use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

/// `text` without zero-width characters and Unicode tag characters.
pub fn strip_invisible(text: &str) -> String {
    text.chars().filter(|c| !is_invisible(*c)).collect()
}

const fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{E0000}'..='\u{E007F}'
    )
}

/// `text` without invisible characters and without HTML and Obsidian comments.
///
/// What is a comment is decided as a renderer decides it. Code shows its
/// text, so nothing in it is a comment, except a comment line of a Mermaid
/// diagram. An HTML comment that is never closed hides the rest of the
/// document, so the rest is removed. A removed comment leaves its line breaks,
/// so the lines of the result are the lines of `text`.
pub fn sanitize(text: &str) -> String {
    let mut text = strip_invisible(text);
    // A removed comment can change what the text after it is, such as when it
    // held the start of a code block, so look again until none is left.
    while text.contains('<') || text.contains("%%") {
        let found = comments(&text);
        if found.is_empty() {
            break;
        }
        text = without(&text, &found);
    }
    text
}

/// `text` without `comments`, whose line breaks stay.
fn without(text: &str, comments: &[Range<usize>]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut kept = 0;
    for comment in comments {
        out.push_str(&text[kept..comment.start]);
        out.extend(text[comment.clone()].chars().filter(|c| *c == '\n'));
        kept = comment.end;
    }
    out + &text[kept..]
}

/// The comments of `text`, in order.
fn comments(text: &str) -> Vec<Range<usize>> {
    let layout = Layout::of(text);
    let mut openers = layout.html_openers(text).into_iter().peekable();
    let next_percent = |at: usize| text[at..].find("%%").map(|i| at + i);
    let mut percent = next_percent(0);
    let mut found = Vec::new();
    let mut at = 0;
    loop {
        // A comment that opens inside another is part of it.
        while openers.next_if(|start| *start < at).is_some() {}
        if percent.is_some_and(|start| start < at) {
            percent = next_percent(at);
        }
        match (openers.peek(), percent) {
            (Some(&start), _) if percent.is_none_or(|other| start < other) => {
                at = layout.html_comment_end(text, start);
                found.push(start..at);
            },
            (_, Some(start)) => {
                let end = layout.percent_comment_end(text, start);
                at = end.unwrap_or(start + "%%".len());
                found.extend(end.map(|end| start..end));
            },
            _ => return found,
        }
    }
}

/// Where a Markdown text holds code and raw HTML.
struct Layout {
    code: Vec<Range<usize>>,
    mermaid: Vec<Range<usize>>,
    html: Vec<Range<usize>>,
}

impl Layout {
    fn of(text: &str) -> Self {
        let mut layout = Self {
            code: Vec::new(),
            mermaid: Vec::new(),
            html: Vec::new(),
        };
        for (event, range) in Parser::new_ext(text, Options::ENABLE_TABLES).into_offset_iter() {
            match event {
                Event::Code(_) => layout.code.push(range),
                Event::Start(Tag::CodeBlock(kind)) => {
                    let diagram = is_mermaid(&kind).then(|| range.clone());
                    layout.mermaid.extend(diagram);
                    layout.code.push(range);
                },
                Event::InlineHtml(_) | Event::Start(Tag::HtmlBlock) => layout.html.push(range),
                _ => {},
            }
        }
        layout
    }

    /// Where comments open in raw HTML, and what browsers treat as one: a
    /// declaration, a processing instruction, and a nameless end tag.
    fn html_openers(&self, text: &str) -> Vec<usize> {
        let ranges = self.html.iter();
        ranges.flat_map(|range| html_openers(text, range)).collect()
    }

    /// The end of the comment that opens at `start`; the end of the text when
    /// it is never closed.
    fn html_comment_end(&self, text: &str, start: usize) -> usize {
        let rest = &text[start..];
        for empty in ["<!-->", "<!--->"] {
            if rest.starts_with(empty) {
                return start + empty.len();
            }
        }
        let (open, close) = if rest.starts_with("<!--") {
            ("<!--", "-->")
        } else {
            ("<", ">")
        };
        // The same characters in text or code are shown, and close nothing.
        let inside = start + open.len();
        text[inside..]
            .match_indices(close)
            .map(|(i, _)| inside + i)
            .find(|i| within(&self.html, *i))
            .map_or(text.len(), |i| i + close.len())
    }

    /// The end of the Obsidian or Mermaid comment that opens at `start`.
    fn percent_comment_end(&self, text: &str, start: usize) -> Option<usize> {
        if !within(&self.code, start) {
            let inside = start + "%%".len();
            return text[inside..].find("%%").map(|i| inside + i + "%%".len());
        }
        let line = text[..start].rfind('\n').map_or(0, |i| i + 1);
        // A block in a quotation has the quotation's marks before it.
        let leads = text[line..start]
            .chars()
            .all(|c| c.is_whitespace() || c == '>');
        (leads && within(&self.mermaid, start)).then(|| {
            text[start..]
                .find('\n')
                .map_or(text.len(), |length| start + length)
        })
    }
}

/// Where comments open in the raw HTML at `range`. A `<!--` in an attribute is
/// part of its value.
fn html_openers(text: &str, range: &Range<usize>) -> Vec<usize> {
    let mut openers = Vec::new();
    let mut at = range.start;
    while let Some(i) = text[at..range.end].find('<') {
        let start = at + i;
        let rest = &text[start..range.end];
        let length = if rest.starts_with("<!--") {
            rest.find("-->").map(|end| end + "-->".len())
        } else {
            rest.find('>').map(|end| end + 1)
        };
        let mut next = rest[1..].chars();
        let (first, second) = (next.next(), next.next());
        at = start
            + match (first, second) {
                (Some('!' | '?'), _) => {
                    openers.push(start);
                    length.unwrap_or(rest.len())
                },
                (Some('/'), Some(c)) if !c.is_ascii_alphabetic() => {
                    // `</>` is nothing at all.
                    openers.extend((c != '>').then_some(start));
                    length.unwrap_or(rest.len())
                },
                (Some(c), _) if c.is_ascii_alphabetic() || c == '/' => tag_length(rest),
                _ => 1,
            };
    }
    openers
}

/// Where in a tag a character is, as the HTML standard reads one.
#[derive(Clone, Copy)]
enum InTag {
    Name,
    BetweenAttributes,
    AttributeName,
    AfterAttributeName,
    BeforeValue,
    Unquoted,
    Quoted(char),
}

/// The length of the tag that `html` starts with.
fn tag_length(html: &str) -> usize {
    let mut place = InTag::Name;
    for (i, c) in html.char_indices().skip("</".len()) {
        if c == '>' && !matches!(place, InTag::Quoted(_)) {
            return i + 1;
        }
        place = place.after(c);
    }
    html.len()
}

impl InTag {
    /// The place after `c`, which does not end the tag.
    const fn after(self, c: char) -> Self {
        let space = c.is_ascii_whitespace();
        match self {
            Self::Quoted(quote) if c as u32 == quote as u32 => Self::BetweenAttributes,
            Self::BeforeValue if matches!(c, '"' | '\'') => Self::Quoted(c),
            Self::BeforeValue if !space => Self::Unquoted,
            Self::Quoted(_) | Self::BeforeValue => self,
            Self::Unquoted if !space => self,
            Self::Unquoted => Self::BetweenAttributes,
            _ if c == '/' => Self::BetweenAttributes,
            Self::Name if !space => self,
            Self::AttributeName | Self::AfterAttributeName if c == '=' => Self::BeforeValue,
            Self::AttributeName | Self::AfterAttributeName if space => Self::AfterAttributeName,
            Self::Name | Self::BetweenAttributes if space => Self::BetweenAttributes,
            _ => Self::AttributeName,
        }
    }
}

fn is_mermaid(kind: &CodeBlockKind<'_>) -> bool {
    match kind {
        CodeBlockKind::Fenced(info) => info
            .split_whitespace()
            .next()
            .is_some_and(|language| language.eq_ignore_ascii_case("mermaid")),
        CodeBlockKind::Indented => false,
    }
}

/// Whether `at` lies in one of `ranges`, which are in order and disjoint.
fn within(ranges: &[Range<usize>], at: usize) -> bool {
    let i = ranges.partition_point(|range| range.end <= at);
    ranges.get(i).is_some_and(|range| range.contains(&at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_what_a_reader_does_not_see() {
        for (text, clean) in [
            ("a <!-- x --> b", "a  b"),
            ("a %% x %% b", "a  b"),
            ("a <!-- x\ny --> b", "a \n b"),
            ("%%\nx\n\ny\n%%\nb", "\n\n\n\n\nb"),
            ("a\n\n<!-- x\n\nnever closed", "a\n\n\n\n"),
            ("<div>\n<!-- x\n\nb --> c", "<div>\n\n\n"),
            ("<!--> a", " a"),
            ("wa\u{200b}ter\u{200d}\u{2060}\u{feff}", "water"),
            ("a\u{e0041}\u{e007f}b", "ab"),
            // Invisible characters cannot split a marker.
            ("<!\u{200b}-- x --> a", " a"),
            ("%\u{e0020}% x %% a", " a"),
            // A removed comment changes what the rest of the text is.
            ("%%\n```\n%%\n\n<!-- x -->\nb", "\n\n\n\n\nb"),
            ("<p '><!-- x -->\n</p>", "<p '>\n</p>"),
            ("<p a=b=\"><!-- x --></p>", "<p a=b=\"></p>"),
            ("<p =\"><!-- x --></p>", "<p =\"></p>"),
            // A browser hides these as it does a comment.
            ("a <?x y?> b", "a  b"),
            ("a <!X y> b", "a  b"),
            ("<div>\n</ x>\n</div>", "<div>\n\n</div>"),
            // A comment may hold a fence.
            ("%%\n```\nx\n```\n%%\nb", "\n\n\n\n\nb"),
        ] {
            assert_eq!(sanitize(text), clean, "{text:?}");
        }
    }

    #[test]
    fn keeps_what_a_reader_sees() {
        for text in [
            "`<!-- shown -->` and `%% shown %%`",
            "```html\n<!-- shown -->\n```\n",
            "~~~\n%% shown %%\n~~~\n",
            "    <!-- shown, as indented code -->\n",
            "1 %% of 2",
            "<a title=\"<!--\">link</a> and more",
            "<div title = '<!--'>\nmore\n</div>\n\nand more",
            "a <!-- never closed, so text",
            "```python\n%%time\nx\n```\nshown\n```python\n%%time\n```\n",
        ] {
            assert_eq!(sanitize(text), text);
        }
    }

    #[test]
    fn many_comments_take_little_time() {
        let start = std::time::Instant::now();
        for text in [
            "<div>\n<!-- x\n\n",
            "<?x ",
            "a %% b ",
            "a <!-- x --> ",
            "<a b='",
        ] {
            sanitize(&text.repeat(50_000));
        }
        assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
    }

    #[test]
    fn mermaid_comment_lines_go_and_the_diagram_stays() {
        let text = "```mermaid\nflowchart LR\n  %% hidden\n  a --> b\n  %% /hidden\n```\nshown\n\n\
                    > ```mermaid\n> %% hidden\n> c --> d\n> ```\n";
        let clean = "```mermaid\nflowchart LR\n  \n  a --> b\n  \n```\nshown\n\n\
                     > ```mermaid\n> \n> c --> d\n> ```\n";
        assert_eq!(sanitize(text), clean);
        // An arrow does not close a comment, and so does not reveal its end.
        let open = "- <!-- hidden\n\n```mermaid\na --> b\n```\nhidden\n";
        assert!(!sanitize(open).contains("hidden"), "{}", sanitize(open));
    }
}
