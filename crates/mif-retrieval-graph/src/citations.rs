//! Where a document's citations and its text disagree, and the web addresses
//! that a text links: ports of the plugin's `citationMismatches`, `textUrls`,
//! and `trimUrl`.

use std::sync::LazyLock;

use mif_retrieval_core::{DocId, cmp_utf16};

use crate::checks::{ClaimProblem, ClaimProblemKind};
use crate::claims::FENCE;
use crate::pattern::Pattern;

static URL: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r#"https?://[^\s<>\]"'`]+"#));
static WEB: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"(?i)^https?://"));
static CODE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"`[^`\n]*`"));
static COMMENT: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"%%[\s\S]*?%%"));
/// A heading and its text. The class is what `.` matches in JavaScript on one
/// line.
static HEADING: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"^#{1,6}\s+([^\r\x{2028}\x{2029}]*?)\s*$"));

/// What a sentence may put after an address.
const CLOSING: [char; 9] = ['/', '.', ',', ';', ':', '!', '?', '*', '_'];

/// `url` without what the sentence around it added: closing punctuation, and
/// a ")" that no "(" inside the address opens.
pub(crate) fn trim_url(mut url: &str) -> &str {
    loop {
        let cut = url.trim_end_matches(CLOSING);
        let unopened = cut.matches(')').count() > cut.matches('(').count();
        let next = cut.strip_suffix(')').filter(|_| unopened).unwrap_or(cut);
        if next == url {
            return url;
        }
        url = next;
    }
}

/// The web addresses that `text` links, each once, in their order. Code,
/// fenced or inline, and comments are not the text.
pub(crate) fn text_urls(text: &str) -> Vec<String> {
    let mut fenced = false;
    let lines = text.split('\n').filter(|line| {
        let mark = FENCE.is_match(line);
        if mark {
            fenced = !fenced;
        }
        !mark && !fenced
    });
    let prose = lines.collect::<Vec<_>>().join("\n");
    let prose = CODE.replace(&prose, " ");
    let prose = COMMENT.replace(&prose, " ");
    let mut urls: Vec<String> = Vec::new();
    for found in URL.all(&prose) {
        let url = trim_url(&found[0]);
        if !urls.iter().any(|known| known == url) {
            urls.push(url.to_string());
        }
    }
    urls
}

/// The web addresses among `cited`, the `url` of each citation, each once.
/// Only a web address can be linked: a DOI or a shelf mark is not held to the
/// text.
pub(crate) fn web_addresses(cited: &[String]) -> Vec<&str> {
    let mut urls = Vec::new();
    let web = cited.iter().filter(|url| WEB.is_match(url));
    for url in web.map(|url| trim_url(url)) {
        if !urls.contains(&url) {
            urls.push(url);
        }
    }
    urls
}

/// Where the citations of the document `id` and its text disagree.
///
/// That is a cited address that the text links nowhere, and an address that
/// the text links and the citations lack. `cited` is the `url` of each
/// citation, and `body` the text. A document with no citations is not asked
/// to list the addresses it links. The Relationships section mirrors the
/// frontmatter; the rest of the body, a Citations section too, is the text.
pub fn citation_mismatches(id: &DocId, cited: &[String], body: &str) -> Vec<ClaimProblem> {
    let cited = web_addresses(cited);
    if cited.is_empty() {
        return Vec::new();
    }
    let mut mirror = false;
    let text = body.split('\n').filter(|line| {
        if let Some(heading) = HEADING.all(line).next() {
            mirror = &heading[1] == "Relationships";
        }
        !mirror
    });
    let linked = text_urls(&text.collect::<Vec<_>>().join("\n"));
    let linked: Vec<&str> = linked.iter().map(String::as_str).collect();
    let lacking = |all: &[&str], other: &[&str], kind| {
        let mut urls: Vec<&str> = all
            .iter()
            .filter(|url| !other.contains(url))
            .copied()
            .collect();
        urls.sort_by(|a, b| cmp_utf16(a, b));
        let problems = urls.into_iter().map(|url| ClaimProblem {
            id: id.clone(),
            kind,
            line: None,
            text: url.to_string(),
            missing: Vec::new(),
            sources: Vec::new(),
        });
        problems.collect::<Vec<_>>()
    };
    let mut problems = lacking(&cited, &linked, ClaimProblemKind::CitationNotLinked);
    problems.extend(lacking(
        &linked,
        &cited,
        ClaimProblemKind::CitationNotListed,
    ));
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_can_be_read() {
        let all = [&URL, &WEB, &CODE, &COMMENT, &HEADING];
        assert!(all.iter().all(|pattern| pattern.is_readable()));
    }
}
