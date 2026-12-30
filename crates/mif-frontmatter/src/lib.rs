//! Markdown frontmatter <-> JSON-LD projection for the MIF (Modeled
//! Information Format) ecosystem.
//!
//! Ports the canonical `mif_convert.py` reference converter (from the `MIF`
//! spec repository) to Rust. Per the MIF v1.0 specification, a concept file
//! is YAML frontmatter followed by a markdown body; the frontmatter is
//! source of truth (Invariant 2) and JSON-LD is a *derived* projection that
//! must be lossless on a `markdown -> json-ld -> markdown` round trip for
//! all conformance-level data (Invariant 4).
//!
//! # Known deviations from the Python reference
//!
//! - `PyYAML` resolves unquoted YAML timestamps (`2026-01-15T10:30:00Z`) into
//!   typed `datetime`/`date` objects, so `mif_convert.py` has to explicitly
//!   re-stringify them (`stringify_datetimes`). `serde_norway` has no such
//!   implicit timestamp resolution — a timestamp stays a plain string — so
//!   this crate has no equivalent step.
//! - `mif_convert.py`'s `jsonld_to_md` only recovers a fixed list of
//!   passthrough fields from a JSON-LD document, silently dropping any other
//!   frontmatter key on the full `md -> json-ld -> md` pipeline even though
//!   `serialize_markdown` alone preserves it (real corpora hit this: a
//!   document that adds its own frontmatter fields beyond the ones
//!   `mif_convert.py` happens to name loses them on round trip). This crate
//!   deliberately **does not** reproduce that limitation: [`md_to_jsonld`]
//!   and [`jsonld_to_md`] pass every frontmatter/JSON-LD key through
//!   generically — [`FRONTMATTER_ORDER`] governs serialization *order* only,
//!   not which keys survive. This is consistent with the canonical
//!   `mif.schema.json`, whose root object schema does not set
//!   `additionalProperties: false`, so unrecognized top-level keys are
//!   already spec-legal; silently dropping them was a bug in the reference
//!   converter, not a behavior worth preserving.
//! - `mif_convert.py` reads a file in Python's text mode, which turns both
//!   `\r\n` and a bare `\r` into `\n` before the frontmatter is looked for.
//!   This crate takes text its caller has already read, so [`parse_markdown`]
//!   does the `\r\n` half itself (see [`normalize_text`]), and also drops a
//!   leading UTF-8 byte order mark, which Python keeps. It leaves a bare `\r`
//!   alone, which is what the mif-docs Node engine does.
//! - `mif_convert.py` strips all white space around a body, and with it the
//!   indentation of a code block that opens it. This crate keeps that
//!   indentation in `content`.
//! - Where Python would raise an unhandled exception on malformed input
//!   (e.g. frontmatter that parses to a YAML scalar instead of a mapping,
//!   or an `id` field that isn't a string), this crate returns a
//!   [`FrontmatterError`] variant instead, since library code here may not
//!   panic.

use std::borrow::Cow;

use mif_problem::{
    Applicability, CodeAction, ProblemDetails, ProblemMeta, SuggestedFix, ToProblem,
};
use serde_norway::{Mapping, Value};

/// The JSON-LD `@context` URL emitted by [`md_to_jsonld`].
pub const CONTEXT_URL: &str = "https://mif-spec.dev/schema/context.jsonld";

/// Canonical frontmatter key order for deterministic, lossless
/// serialization. Keys not in this list are appended after it, in the
/// order they were first encountered.
pub const FRONTMATTER_ORDER: &[&str] = &[
    "id",
    "type",
    "memoryType",
    "created",
    "modified",
    "namespace",
    "title",
    "summary",
    "properties",
    "compressedAt",
    "tags",
    "aliases",
    "temporal",
    "provenance",
    "embedding",
    "relationships",
    "citations",
    "documents",
    "entities",
    "ontology",
    "entity",
    "extensions",
];

/// Parsed YAML frontmatter, preserving source key order.
pub type Frontmatter = Mapping;

/// Errors from parsing, serializing, or projecting MIF frontmatter.
#[derive(Debug, thiserror::Error)]
pub enum FrontmatterError {
    /// The input did not start with a `---\n...\n---` YAML frontmatter
    /// block (`\r\n` line endings are read as `\n`; see [`normalize_text`]).
    #[error("no YAML frontmatter block found")]
    MissingFrontmatter,
    /// The frontmatter block was not valid YAML.
    #[error("failed to parse frontmatter as YAML: {source}")]
    Yaml {
        /// The underlying parse error.
        #[source]
        source: serde_norway::Error,
    },
    /// The frontmatter block parsed as YAML but was not a mapping (e.g. a
    /// bare scalar or sequence). Python's reference tool has no equivalent
    /// check and would fail later with an unhandled exception instead.
    #[error("frontmatter did not parse to a YAML mapping")]
    NotAMapping,
    /// Failed to serialize frontmatter back to YAML.
    #[error("failed to serialize frontmatter to YAML: {source}")]
    YamlSerialize {
        /// The underlying serialization error.
        #[source]
        source: serde_norway::Error,
    },
    /// Failed to convert a YAML value into its JSON-LD representation.
    #[error("failed to convert field '{field}' to JSON: {source}")]
    JsonConversion {
        /// The frontmatter field being converted.
        field: String,
        /// The underlying conversion error.
        #[source]
        source: serde_json::Error,
    },
    /// Failed to convert a JSON-LD value back into its YAML representation.
    #[error("failed to convert field '{field}' to YAML: {source}")]
    YamlConversion {
        /// The JSON-LD field being converted.
        field: String,
        /// The underlying conversion error.
        #[source]
        source: serde_norway::Error,
    },
    /// A field expected to be a string was not one.
    #[error("field '{field}' is not a string")]
    FieldNotAString {
        /// The offending field.
        field: String,
    },
    /// The JSON-LD input was not a JSON object.
    #[error("JSON-LD input is not a JSON object")]
    JsonNotAnObject,
    /// Failed to serialize or re-parse JSON-LD while simulating an on-disk
    /// projection round trip.
    #[error("failed to round-trip JSON-LD through JSON: {source}")]
    JsonRoundTrip {
        /// The underlying JSON error.
        #[source]
        source: serde_json::Error,
    },
    /// The `markdown -> json-ld -> markdown` round trip was not lossless.
    #[error("round-trip drift: expected {expected:?}, recovered {recovered:?}")]
    RoundTripDrift {
        /// The canonical serialization of the original frontmatter + body.
        expected: String,
        /// The canonical serialization recovered after the round trip.
        recovered: String,
    },
    /// A [`FrontmatterShape`] name was not recognized.
    #[error("unknown frontmatter shape: {0:?} (must be \"v1-canonical\" or \"pre-projected\")")]
    UnknownShape(String),
}

impl FrontmatterError {
    #[must_use]
    const fn meta(&self) -> ProblemMeta {
        match self {
            Self::MissingFrontmatter => ProblemMeta {
                slug: "missing-frontmatter",
                version: "v1",
                title: "No YAML frontmatter block found",
                status: 422,
                exit_code: 2,
            },
            Self::Yaml { .. } => ProblemMeta {
                slug: "invalid-frontmatter-yaml",
                version: "v1",
                title: "Frontmatter block is not valid YAML",
                status: 422,
                exit_code: 2,
            },
            Self::NotAMapping => ProblemMeta {
                slug: "frontmatter-not-a-mapping",
                version: "v1",
                title: "Frontmatter did not parse to a YAML mapping",
                status: 422,
                exit_code: 2,
            },
            Self::YamlSerialize { .. } => ProblemMeta {
                slug: "yaml-serialization-failure",
                version: "v1",
                title: "Internal error serializing frontmatter to YAML",
                status: 500,
                exit_code: 1,
            },
            Self::JsonConversion { .. } => ProblemMeta {
                slug: "field-json-conversion-failure",
                version: "v1",
                title: "Frontmatter field could not be converted to JSON",
                status: 422,
                exit_code: 2,
            },
            Self::YamlConversion { .. } => ProblemMeta {
                slug: "field-yaml-conversion-failure",
                version: "v1",
                title: "JSON-LD field could not be converted to YAML",
                status: 422,
                exit_code: 2,
            },
            Self::FieldNotAString { .. } => ProblemMeta {
                slug: "field-not-a-string",
                version: "v1",
                title: "Expected field was not a string",
                status: 422,
                exit_code: 2,
            },
            Self::JsonNotAnObject => ProblemMeta {
                slug: "jsonld-not-an-object",
                version: "v1",
                title: "JSON-LD input is not a JSON object",
                status: 422,
                exit_code: 2,
            },
            Self::JsonRoundTrip { .. } => ProblemMeta {
                slug: "json-roundtrip-failure",
                version: "v1",
                title: "Internal error round-tripping JSON-LD through JSON",
                status: 500,
                exit_code: 1,
            },
            Self::RoundTripDrift { .. } => ProblemMeta {
                slug: "roundtrip-drift",
                version: "v1",
                title: "Markdown -> JSON-LD -> markdown round trip was not lossless",
                status: 422,
                exit_code: 4,
            },
            Self::UnknownShape(_) => ProblemMeta {
                slug: "unknown-frontmatter-shape",
                version: "v1",
                title: "Unknown frontmatter shape",
                status: 400,
                exit_code: 2,
            },
        }
    }
}

impl ToProblem for FrontmatterError {
    fn to_problem(&self) -> ProblemDetails {
        let unspecified_internal = || {
            (
                SuggestedFix::new(
                    "This indicates a bug in mif-frontmatter. Report it upstream.",
                    Applicability::Unspecified,
                ),
                CodeAction::new(
                    "File a bug against mif-frontmatter",
                    "quickfix",
                    Applicability::Unspecified,
                ),
            )
        };
        let correctable_input = |suggestion: &str| {
            (
                SuggestedFix::new(suggestion.to_string(), Applicability::MaybeIncorrect),
                CodeAction::new(
                    "Fix the input document",
                    "quickfix",
                    Applicability::MaybeIncorrect,
                ),
            )
        };

        let (fix, action) = match self {
            Self::MissingFrontmatter => correctable_input(
                "Begin the document with a line that is exactly `---`, with nothing above it and \
                 no space after it, and end the frontmatter with another such line.",
            ),
            Self::Yaml { .. } => correctable_input("Fix the YAML syntax error in the frontmatter."),
            Self::NotAMapping => correctable_input(
                "Make the frontmatter block a YAML mapping, not a scalar or sequence.",
            ),
            Self::JsonConversion { .. }
            | Self::YamlConversion { .. }
            | Self::FieldNotAString { .. } => {
                correctable_input("Correct the offending field's type in the document.")
            },
            Self::JsonNotAnObject => {
                correctable_input("Supply a JSON-LD document whose top level is a JSON object.")
            },
            Self::RoundTripDrift { .. } => correctable_input(
                "For a JSON-LD document, try the `pre-projected` shape first. Otherwise the \
                 document uses a frontmatter key or structure that does not survive the \
                 markdown -> JSON-LD -> markdown round trip; simplify it or report the drift \
                 upstream if it should be supported.",
            ),
            Self::UnknownShape(_) => {
                correctable_input("Use \"v1-canonical\" or \"pre-projected\".")
            },
            Self::YamlSerialize { .. } | Self::JsonRoundTrip { .. } => unspecified_internal(),
        };
        self.meta()
            .into_details(env!("CARGO_PKG_NAME"), self.to_string())
            .with_suggested_fix(fix)
            .with_code_action(action)
    }
}

/// The text of a document as this crate reads it: without a leading UTF-8
/// byte order mark, and with every `\r\n` line ending written as `\n`.
///
/// A document saved by a Windows editor, or checked out by a git with
/// `core.autocrlf=true`, differs from the same document saved elsewhere only
/// in these bytes. Reading both as one text makes everything derived from
/// them the same: the body, the JSON-LD `content`, the passages and their
/// spans, and the markdown written back, which always has `\n` line endings.
///
/// A `\r` with no `\n` after it is left as it is. It is not a line ending
/// here, as it is not in the mif-docs Node engine, so a file whose line
/// endings are all bare `\r` has no frontmatter block.
///
/// [`parse_markdown`] and [`roundtrip_lossless`] do this themselves. Call it
/// directly for anything else worked out from the text of a file, such as a
/// hash of its content, so that it too is the same for both copies. Text
/// that needs no change is returned borrowed.
///
/// # Examples
///
/// ```
/// let lf = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\n---\n\nBody.\n";
/// let crlf = "\u{feff}---\r\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\r\n---\r\n\r\nBody.\r\n";
/// assert_eq!(mif_frontmatter::normalize_text(crlf), lf);
/// assert_eq!(mif_frontmatter::normalize_text(lf), lf);
/// ```
#[must_use]
pub fn normalize_text(text: &str) -> Cow<'_, str> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    unix_endings(text)
}

/// `text` with each `\r\n` as `\n`. So is `\r\r\n`, which converting the
/// endings twice leaves behind.
#[must_use]
fn unix_endings(text: &str) -> Cow<'_, str> {
    let mut text = Cow::Borrowed(text);
    while text.contains("\r\n") {
        text = Cow::Owned(text.replace("\r\n", "\n"));
    }
    text
}

/// How many bytes of a file to give [`opens_with_frontmatter`], counted from
/// the first that is not white space (see [`opening_of`]).
pub const OPENING_BYTES: usize = 256;

/// As much of a file as [`opens_with_frontmatter`] needs, without the blank
/// lines above it. Any indentation of the first line is cut to one space.
///
/// ```
/// use mif_frontmatter::{opening_of, opens_with_frontmatter};
///
/// let text = format!("{}---\nid: a\n", " \n".repeat(500));
/// assert!(opens_with_frontmatter(&opening_of(text.as_bytes())?));
/// let indented = format!("\n{}---\nText\n", " ".repeat(70));
/// assert!(!opens_with_frontmatter(&opening_of(indented.as_bytes())?));
/// # Ok::<(), std::io::Error>(())
/// ```
///
/// # Errors
///
/// Returns the error of `file` if it cannot be read.
pub fn opening_of(file: impl std::io::Read) -> std::io::Result<Vec<u8>> {
    let mut start = Vec::with_capacity(OPENING_BYTES + 1);
    let mut indented = false;
    for byte in std::io::Read::bytes(std::io::BufReader::new(file)) {
        let byte = byte?;
        // A byte order mark is no white space, but may stand above some.
        let above = start.is_empty() || start == "\u{feff}".as_bytes();
        if above && byte.is_ascii_whitespace() {
            indented = !matches!(byte, b'\n' | b'\r');
            continue;
        }
        if std::mem::take(&mut indented) {
            start.push(b' ');
        }
        start.push(byte);
        if start.len() >= OPENING_BYTES {
            break;
        }
    }
    Ok(start)
}

/// Whether a file that starts with `start` is meant to open with
/// frontmatter: its first line that is not blank is `---`.
///
/// A byte order mark may come first. Blank lines above the dashes, and
/// spaces or tabs after them, count, though [`parse_markdown`] refuses them: the file is a document with a
/// mistake, and not some other file. They may go on past the end of `start`,
/// if that is at least [`OPENING_BYTES`] long. A line may end in `\r` alone,
/// which [`parse_markdown`] refuses too. A longer rule, such as `----------`,
/// does not count, unless the next line gives a key such as `id`. An indented
/// one never does. A file in UTF-16 counts, though it cannot be read.
///
/// ```
/// use mif_frontmatter::opens_with_frontmatter;
///
/// assert!(opens_with_frontmatter(b"---\r\nid: a\r\n"));
/// assert!(opens_with_frontmatter(b"--- \nid: a\n"));
/// assert!(opens_with_frontmatter(b"\n---\nid: a\n"));
/// assert!(opens_with_frontmatter(format!("---{:253}", "").as_bytes()));
/// assert!(opens_with_frontmatter(b"---\rid: a\r"));
/// assert!(!opens_with_frontmatter(b"  ---\nText\n"));
/// assert!(opens_with_frontmatter(b"--- # comment\nid: a\n"));
/// assert!(opens_with_frontmatter(b"----\n'@id': a\n"));
/// assert!(opens_with_frontmatter(b"\xff\xfe-\0-\0-\0\n\0"));
/// assert!(!opens_with_frontmatter(b"----------\nNote: a rule.\n"));
/// assert!(!opens_with_frontmatter(b"---"));
/// ```
#[must_use]
pub fn opens_with_frontmatter(start: &[u8]) -> bool {
    let cut = start.len() >= OPENING_BYTES;
    if UTF_16.iter().any(|dashes| start.starts_with(dashes)) {
        return true;
    }
    let start = start.strip_prefix("\u{feff}".as_bytes()).unwrap_or(start);
    let mut lines = start.split(|byte| matches!(byte, b'\n' | b'\r')).peekable();
    while let Some(line) = lines.next() {
        let ended = lines.peek().is_some();
        if !(ended && line.trim_ascii().is_empty()) {
            let Some(rest) = line.strip_prefix(b"---") else {
                return false;
            };
            // `--- # comment` and `----` open nothing, but above a key of a
            // document they are a mistake.
            return (cut || ended)
                && (rest.trim_ascii().is_empty()
                    || lines
                        .find(|line| !line.trim_ascii().is_empty())
                        .is_some_and(is_document_key));
        }
    }
    false
}

/// A byte order mark and `---` in UTF-16, in both orders.
const UTF_16: [&[u8]; 2] = [b"\xff\xfe-\0-\0-\0", b"\xfe\xff\0-\0-\0-"];

/// Whether `line` gives a key that a MIF document has, and few others do.
#[must_use]
fn is_document_key(line: &[u8]) -> bool {
    let quote = |byte: &u8| matches!(byte, b'"' | b'\'');
    let key: Vec<u8> = line
        .iter()
        .copied()
        .take_while(|byte| *byte != b':')
        .filter(|byte| !quote(byte))
        .collect();
    line.contains(&b':')
        && [
            &b"id"[..],
            b"type",
            b"@id",
            b"@type",
            b"@context",
            b"conceptType",
        ]
        .contains(&key.trim_ascii_end())
}

/// Splits a concept file into (frontmatter, body).
///
/// Mirrors `mif_convert.py`'s `FRONTMATTER_RE` (`^---\n(.*?)\n---\n?(.*)$`,
/// `re.DOTALL`). As there, what follows the closing dashes on their line is
/// read as text. The frontmatter block runs from just after the opening
/// `---\n` to the first subsequent `\n---`, and one following newline (if
/// present) is consumed before the body begins.
///
/// The text is read through [`normalize_text`] first, so a leading byte
/// order mark is ignored and a `\r\n` line ending is a `\n`: a document
/// saved with Windows line endings gives the same frontmatter and the same
/// body, with `\n` line endings, as the same document saved with `\n`.
///
/// # Errors
///
/// Returns [`FrontmatterError::MissingFrontmatter`] if `md_text` does not
/// start with `---` and a line ending, or contains no closing `---` line, or
/// [`FrontmatterError::Yaml`]/[`FrontmatterError::NotAMapping`] if the
/// frontmatter block is not a valid YAML mapping.
///
/// # Examples
///
/// ```
/// let md = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\n---\n\nBody text.\n";
/// let (frontmatter, body) = mif_frontmatter::parse_markdown(md).unwrap();
/// assert_eq!(frontmatter.get("id").and_then(|v| v.as_str()), Some("b9ec008c-8581-5ffd-b826-fc0ae7569661"));
/// assert_eq!(body, "\nBody text.\n");
///
/// // The same document with Windows line endings reads the same.
/// let crlf = md.replace('\n', "\r\n");
/// assert_eq!(mif_frontmatter::parse_markdown(&crlf).unwrap(), (frontmatter, body));
/// ```
pub fn parse_markdown(md_text: &str) -> Result<(Frontmatter, String), FrontmatterError> {
    let md_text = normalize_text(md_text);
    let after_open = md_text
        .strip_prefix("---\n")
        .ok_or(FrontmatterError::MissingFrontmatter)?;
    let close_pos = after_open
        .find("\n---")
        .ok_or(FrontmatterError::MissingFrontmatter)?;
    let yaml_text = &after_open[..close_pos];
    let rest = &after_open[close_pos + "\n---".len()..];
    let body = rest.strip_prefix('\n').unwrap_or(rest);

    let value: Value =
        serde_norway::from_str(yaml_text).map_err(|source| FrontmatterError::Yaml { source })?;
    let frontmatter = match value {
        Value::Null => Mapping::new(),
        Value::Mapping(m) => m,
        _ => return Err(FrontmatterError::NotAMapping),
    };
    Ok((frontmatter, body.to_string()))
}

/// Returns `frontmatter` reordered per [`FRONTMATTER_ORDER`], with any
/// remaining keys appended afterward in their original encounter order.
#[must_use]
fn ordered_frontmatter(frontmatter: &Frontmatter) -> Mapping {
    let mut ordered = Mapping::new();
    for key in FRONTMATTER_ORDER {
        let value_key = Value::String((*key).to_string());
        if let Some(value) = frontmatter.get(&value_key) {
            ordered.insert(value_key, value.clone());
        }
    }
    for (key, value) in frontmatter {
        if !ordered.contains_key(key) {
            ordered.insert(key.clone(), value.clone());
        }
    }
    ordered
}

/// Serializes frontmatter + body back into a concept file in canonical form.
///
/// Frontmatter keys are ordered per [`FRONTMATTER_ORDER`] (extras
/// appended), and the body has leading blank lines trimmed and exactly one
/// trailing newline.
///
/// # Errors
///
/// Returns [`FrontmatterError::YamlSerialize`] if the frontmatter cannot be
/// serialized to YAML.
///
/// # Examples
///
/// ```
/// let (frontmatter, body) =
///     mif_frontmatter::parse_markdown("---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\n---\n\nBody.\n").unwrap();
/// let text = mif_frontmatter::serialize_markdown(&frontmatter, &body).unwrap();
/// assert_eq!(text, "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\n---\n\nBody.\n");
/// ```
pub fn serialize_markdown(
    frontmatter: &Frontmatter,
    body: &str,
) -> Result<String, FrontmatterError> {
    let ordered = ordered_frontmatter(frontmatter);
    let yaml_text = serde_norway::to_string(&Value::Mapping(ordered))
        .map_err(|source| FrontmatterError::YamlSerialize { source })?;
    let short = yaml_text.trim();
    // A last value that ends in line breaks needs them.
    let same = serde_norway::from_str::<Value>(short)
        .is_ok_and(|value| value.as_mapping() == Some(frontmatter));
    let yaml_text = if same { short } else { &yaml_text };
    let body = unix_endings(trimmed_body(body));
    Ok(format!("---\n{yaml_text}\n---\n\n{body}\n"))
}

/// `body` without the blank lines above it and the white space after it. The
/// indentation of its first line stays: it may open a code block.
#[must_use]
fn trimmed_body(body: &str) -> &str {
    let body = body.trim_end();
    let text = body.len() - body.trim_start().len();
    let line = body[..text].rfind('\n').map_or(0, |end| end + 1);
    &body[line..]
}

/// Frontmatter keys with their own special JSON-LD mapping in
/// [`md_to_jsonld`] (`id` -> `@id`, `type` -> `conceptType`); every other
/// frontmatter key passes through under its own name.
const FRONTMATTER_SPECIAL_KEYS: &[&str] = &["id", "type"];

/// JSON-LD keys unconditionally excluded from the generic pass-through in
/// [`jsonld_to_md`] under [`FrontmatterShape::V1Canonical`]:
/// `@context`/`@type`/`@id`/`conceptType`/`content` get their own special
/// frontmatter mapping (or are JSON-LD-only framing), and `timestamp` is
/// always a derived-only mirror of `created`/`modified` computed by
/// [`md_to_jsonld`] — writing it back to frontmatter would invent a field
/// the original document never had. `description` is deliberately **not**
/// listed here: unlike `timestamp`, it is only a derived mirror when the
/// frontmatter had a `summary` field; when it didn't, `description` is a
/// genuine pass-through key that `md_to_jsonld`'s generic loop carried
/// over verbatim, and must round-trip like any other field. See
/// [`jsonld_to_md`]'s handling of the `summary` key for how that
/// distinction is made.
const JSONLD_SPECIAL_KEYS: &[&str] = &[
    "@context",
    "@type",
    "@id",
    "conceptType",
    "content",
    "timestamp",
];

/// JSON-LD keys excluded from the generic pass-through in [`jsonld_to_md`]
/// under [`FrontmatterShape::PreProjected`]: only `content` (consumed into
/// the body). `@context`/`@type`/`@id`/`conceptType` pass through as literal
/// frontmatter keys, since this shape's frontmatter already carries them
/// directly. Unlike [`FrontmatterShape::V1Canonical`], `md_to_jsonld` never
/// synthesizes `timestamp`/`description` mirrors for this shape (see its
/// doc comment), so if they appear in `jsonld` here they are genuine
/// pass-through fields, not derived-only ones, and must round-trip like any
/// other key.
const PRE_PROJECTED_EXCLUDED_KEYS: &[&str] = &["content"];

/// Which convention a document's frontmatter uses to express its `@id`/
/// `@type`/`conceptType` identity.
///
/// The two conventions are genuinely ambiguous to distinguish from a JSON-LD
/// document alone (a v1.0 `id: foo` shorthand and an already-`@id:
/// urn:mif:foo` literal key both produce the identical `@id` string in the
/// projected JSON-LD), so [`jsonld_to_md`] requires the caller to say which
/// one to reconstruct; [`md_to_jsonld`]'s *input* is a frontmatter
/// [`Mapping`], which unambiguously reveals its own shape by whether it
/// already contains a literal `@id` key, so it detects this automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FrontmatterShape {
    /// Bare `id`/`type` frontmatter fields project to `@id`/`conceptType`
    /// (the v1.0 canonical convention `mif_convert.py` and this crate's own
    /// examples use): `id: foo` becomes `@id: urn:mif:foo`.
    V1Canonical,
    /// Frontmatter already carries `@context`/`@type`/`@id`/`conceptType`
    /// directly as literal keys (e.g. `research-harness-template`'s Level-3
    /// report documents) — passed through verbatim, with no
    /// bare-id-to-URN projection and no `id`/`type` shorthand keys.
    PreProjected,
}

impl std::str::FromStr for FrontmatterShape {
    type Err = FrontmatterError;

    /// Parses a shape name: `"v1-canonical"` or `"pre-projected"`. The
    /// single parser both `mif-cli` and `mif-mcp` call, so a caller-facing
    /// shape argument is validated identically everywhere rather than each
    /// binary hand-rolling its own string match.
    ///
    /// # Errors
    ///
    /// Returns [`FrontmatterError::UnknownShape`] for any other string.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "v1-canonical" => Ok(Self::V1Canonical),
            "pre-projected" => Ok(Self::PreProjected),
            other => Err(FrontmatterError::UnknownShape(other.to_string())),
        }
    }
}

impl TryFrom<&str> for FrontmatterShape {
    type Error = FrontmatterError;

    /// Parses a shape name, exactly as the [`FromStr`](std::str::FromStr)
    /// implementation does.
    /// Kept so that existing callers of `try_from` keep compiling.
    ///
    /// # Errors
    ///
    /// Returns [`FrontmatterError::UnknownShape`] for any other string.
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        value.parse()
    }
}

/// Detects which [`FrontmatterShape`] `frontmatter` uses, by whether it
/// already contains a literal `@id` key.
#[must_use]
fn detect_shape(frontmatter: &Frontmatter) -> FrontmatterShape {
    if frontmatter.get("@id").is_some() {
        FrontmatterShape::PreProjected
    } else {
        FrontmatterShape::V1Canonical
    }
}

/// Projects frontmatter + body into a derived JSON-LD document.
///
/// # Errors
///
/// Returns [`FrontmatterError::FieldNotAString`] if `id` is present but not
/// a string, or [`FrontmatterError::JsonConversion`] if a frontmatter field
/// cannot be converted to JSON.
///
/// # Examples
///
/// ```
/// use serde_norway::Mapping;
///
/// let mut frontmatter = Mapping::new();
/// frontmatter.insert("id".into(), "b9ec008c-8581-5ffd-b826-fc0ae7569661".into());
/// frontmatter.insert("type".into(), "semantic".into());
/// let jsonld = mif_frontmatter::md_to_jsonld(&frontmatter, "Body.").unwrap();
/// assert_eq!(jsonld["@id"], "urn:mif:b9ec008c-8581-5ffd-b826-fc0ae7569661");
/// assert_eq!(jsonld["content"], "Body.");
/// ```
pub fn md_to_jsonld(
    frontmatter: &Frontmatter,
    body: &str,
) -> Result<serde_json::Value, FrontmatterError> {
    let shape = detect_shape(frontmatter);
    let mut jsonld = serde_json::Map::new();

    if shape == FrontmatterShape::V1Canonical {
        jsonld.insert("@context".to_string(), serde_json::json!(CONTEXT_URL));
        jsonld.insert("@type".to_string(), serde_json::json!("Concept"));

        if let Some(id_value) = frontmatter.get("id") {
            let id_str = id_value
                .as_str()
                .ok_or_else(|| FrontmatterError::FieldNotAString {
                    field: "id".to_string(),
                })?;
            jsonld.insert(
                "@id".to_string(),
                serde_json::json!(format!("urn:mif:{id_str}")),
            );
        }
        if let Some(type_value) = frontmatter.get("type") {
            let converted = yaml_value_to_json("type", type_value)?;
            jsonld.insert("conceptType".to_string(), converted);
        }
    }

    for (key, value) in frontmatter {
        let Some(key_str) = key.as_str() else {
            continue;
        };
        if shape == FrontmatterShape::V1Canonical && FRONTMATTER_SPECIAL_KEYS.contains(&key_str) {
            continue;
        }
        jsonld.insert(key_str.to_string(), yaml_value_to_json(key_str, value)?);
    }

    // The `timestamp`/`description` OKF-recommended mirror fields are
    // synthesized only for V1Canonical: that shape's frontmatter never
    // authors them directly (they aren't in FRONTMATTER_ORDER), so deriving
    // them from created/modified/summary is safe. Synthesizing them
    // unconditionally for PreProjected would silently clobber a literal
    // `timestamp`/`description` frontmatter key that shape's generic
    // pass-through already carried into `jsonld` above — PreProjected's
    // whole design is "pass everything through, derive nothing."
    if shape == FrontmatterShape::V1Canonical {
        let timestamp = frontmatter
            .get("modified")
            .or_else(|| frontmatter.get("created"));
        jsonld.insert(
            "timestamp".to_string(),
            match timestamp {
                Some(value) => yaml_value_to_json("timestamp", value)?,
                None => serde_json::Value::Null,
            },
        );
        if let Some(summary) = frontmatter.get("summary") {
            jsonld.insert(
                "description".to_string(),
                yaml_value_to_json("summary", summary)?,
            );
        }
    }

    jsonld.insert("content".to_string(), serde_json::json!(trimmed_body(body)));
    Ok(serde_json::Value::Object(jsonld))
}

/// Recovers (frontmatter, body) from a derived JSON-LD document, projecting
/// the identity fields (`@id`/`conceptType`) per `shape`.
///
/// The two [`FrontmatterShape`]s are genuinely ambiguous to tell apart from
/// `jsonld` alone (see [`FrontmatterShape`]'s docs), so `shape` must be
/// supplied explicitly rather than guessed. [`roundtrip_lossless`] detects
/// it from the original markdown automatically; a caller with only a raw
/// JSON-LD document to project (no original frontmatter to consult) should
/// pass [`FrontmatterShape::V1Canonical`], the MIF v1.0 authoring
/// convention, unless it specifically wants the pre-projected form.
///
/// # Errors
///
/// Returns [`FrontmatterError::JsonNotAnObject`] if `jsonld` is not a JSON
/// object, [`FrontmatterError::FieldNotAString`] if `@id` is present but
/// not a string, or [`FrontmatterError::YamlConversion`] if a field cannot
/// be converted back to YAML.
///
/// # Examples
///
/// ```
/// use mif_frontmatter::FrontmatterShape;
///
/// let jsonld = serde_json::json!({
///     "@id": "urn:mif:b9ec008c-8581-5ffd-b826-fc0ae7569661",
///     "conceptType": "semantic",
///     "content": "Body.",
/// });
/// let (frontmatter, body) =
///     mif_frontmatter::jsonld_to_md(&jsonld, FrontmatterShape::V1Canonical).unwrap();
/// assert_eq!(frontmatter.get("id").and_then(|v| v.as_str()), Some("b9ec008c-8581-5ffd-b826-fc0ae7569661"));
/// assert_eq!(body, "Body.");
/// ```
pub fn jsonld_to_md(
    jsonld: &serde_json::Value,
    shape: FrontmatterShape,
) -> Result<(Frontmatter, String), FrontmatterError> {
    let object = jsonld
        .as_object()
        .ok_or(FrontmatterError::JsonNotAnObject)?;
    let mut frontmatter = Mapping::new();

    if shape == FrontmatterShape::V1Canonical {
        if let Some(id_value) = object.get("@id") {
            let id_str = id_value
                .as_str()
                .ok_or_else(|| FrontmatterError::FieldNotAString {
                    field: "@id".to_string(),
                })?;
            let id = id_str.strip_prefix("urn:mif:").unwrap_or(id_str);
            frontmatter.insert("id".into(), id.into());
        }
        if let Some(concept_type) = object.get("conceptType") {
            frontmatter.insert(
                "type".into(),
                json_value_to_yaml("conceptType", concept_type)?,
            );
        }
    }

    // `description` is only a derived mirror of `summary` when `summary`
    // itself is present in `jsonld` (see JSONLD_SPECIAL_KEYS's doc comment);
    // otherwise it is a genuine pass-through key that must round-trip.
    let description_is_derived =
        shape == FrontmatterShape::V1Canonical && object.contains_key("summary");
    for (key, value) in object {
        let is_excluded = match shape {
            FrontmatterShape::V1Canonical => {
                JSONLD_SPECIAL_KEYS.contains(&key.as_str())
                    || (key == "description" && description_is_derived)
            },
            FrontmatterShape::PreProjected => PRE_PROJECTED_EXCLUDED_KEYS.contains(&key.as_str()),
        };
        if is_excluded {
            continue;
        }
        frontmatter.insert(key.as_str().into(), json_value_to_yaml(key, value)?);
    }

    let body = object
        .get("content")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Ok((frontmatter, body))
}

/// Verifies that `md_text` survives a `markdown -> json-ld -> markdown`
/// round trip losslessly, mirroring `mif_convert.py`'s `roundtrip_file`.
///
/// "Losslessly" means the recovered markdown matches the *canonical*
/// serialization of the original frontmatter + body (via
/// [`serialize_markdown`]), not `md_text`'s literal bytes — the same
/// comparison [`FrontmatterError::RoundTripDrift`]'s `expected`/`recovered`
/// fields document. The JSON-LD projection is serialized to a JSON string
/// and re-parsed before recovering markdown from it, to simulate an
/// on-disk projection round trip rather than comparing in-memory values
/// directly.
///
/// # Errors
///
/// Returns any error from [`parse_markdown`], [`md_to_jsonld`],
/// [`jsonld_to_md`], or [`serialize_markdown`] along the way, or
/// [`FrontmatterError::RoundTripDrift`] if the recovered markdown differs
/// from the canonical serialization of the original.
///
/// # Examples
///
/// ```
/// let md = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\n---\n\nBody.\n";
/// mif_frontmatter::roundtrip_lossless(md).unwrap();
/// ```
pub fn roundtrip_lossless(md_text: &str) -> Result<(), FrontmatterError> {
    let (frontmatter, body) = parse_markdown(md_text)?;
    let shape = detect_shape(&frontmatter);
    let jsonld = md_to_jsonld(&frontmatter, &body)?;

    let jsonld_text = serde_json::to_string(&jsonld)
        .map_err(|source| FrontmatterError::JsonRoundTrip { source })?;
    let jsonld: serde_json::Value = serde_json::from_str(&jsonld_text)
        .map_err(|source| FrontmatterError::JsonRoundTrip { source })?;

    let (recovered_frontmatter, recovered_body) = jsonld_to_md(&jsonld, shape)?;
    let recovered = serialize_markdown(&recovered_frontmatter, &recovered_body)?;
    let expected = serialize_markdown(&frontmatter, &body)?;

    if recovered != expected {
        return Err(FrontmatterError::RoundTripDrift {
            expected,
            recovered,
        });
    }
    Ok(())
}

/// Proves a JSON-LD document's round trip through markdown is lossless.
///
/// Every TOP-LEVEL field present in `jsonld` survives with the same value
/// (compared as a whole, so a changed nested structure under an unchanged
/// key is still caught) after projecting to markdown (via [`jsonld_to_md`])
/// and back (via [`md_to_jsonld`]). Returns the derived `(frontmatter,
/// body)` pair on success, so a caller that needs the markdown output
/// doesn't have to reproject.
///
/// Unlike [`roundtrip_lossless`] (which proves a markdown document's own
/// projection is a stable fixed point), this proves fidelity to the
/// JSON-LD INPUT specifically — checking only that the derived markdown is
/// stable under a further cycle (as a naive caller might, by calling
/// `roundtrip_lossless` on the derived markdown) never compares back to
/// the original JSON-LD, so real data loss (e.g. a `timestamp` field with
/// no `created`/`modified` to regenerate it from) can pass silently. This
/// is a subset check, not full equality: a field `md_to_jsonld` always
/// synthesizes (`timestamp` mirrors `created`/`modified`) may legitimately
/// appear in the reconstruction even when absent from `jsonld` — that is
/// not loss.
///
/// # Errors
///
/// Returns [`FrontmatterError::JsonNotAnObject`]/[`FrontmatterError::FieldNotAString`]/
/// [`FrontmatterError::YamlConversion`] per [`jsonld_to_md`], the analogous
/// [`md_to_jsonld`] errors on the reverse projection, or
/// [`FrontmatterError::RoundTripDrift`] if a field present in `jsonld` is
/// missing or holds a different value in the reconstruction. The text is
/// written and read back, so the errors of [`serialize_markdown`] and
/// [`parse_markdown`] are possible too.
///
/// # Examples
///
/// ```
/// use mif_frontmatter::FrontmatterShape;
///
/// let jsonld = serde_json::json!({
///     "@id": "urn:mif:b9ec008c-8581-5ffd-b826-fc0ae7569661",
///     "conceptType": "semantic",
///     "content": "Body.",
/// });
/// let (frontmatter, body) = mif_frontmatter::jsonld_roundtrip_lossless(
///     &jsonld,
///     FrontmatterShape::V1Canonical,
/// )
/// .unwrap();
/// assert_eq!(body, "Body.");
/// ```
pub fn jsonld_roundtrip_lossless(
    jsonld: &serde_json::Value,
    shape: FrontmatterShape,
) -> Result<(Frontmatter, String), FrontmatterError> {
    let (frontmatter, body) = jsonld_to_md(jsonld, shape)?;
    // Through the text, which is what is kept.
    let (read_back, text) = parse_markdown(&serialize_markdown(&frontmatter, &body)?)?;
    let reconstructed = md_to_jsonld(&read_back, &text)?;
    if let Some(missing) = first_field_lost_in_reconstruction(jsonld, &reconstructed) {
        return Err(FrontmatterError::RoundTripDrift {
            expected: format!(
                "original JSON-LD:\n{}",
                serde_json::to_string_pretty(jsonld).unwrap_or_default()
            ),
            recovered: format!(
                "reconstructed JSON-LD (missing or changed: {missing}):\n{}",
                serde_json::to_string_pretty(&reconstructed).unwrap_or_default()
            ),
        });
    }
    Ok((frontmatter, body))
}

/// The name of the first top-level field present in `original` that is
/// either absent from `reconstructed` or holds a different value there, or
/// `None` if every original field survived. White space around `content`, and
/// whether its lines end in `\r\n`, are no part of it. A field the reconstruction
/// gains that the original never had (e.g. `md_to_jsonld`'s always-derived
/// `timestamp` mirror) is not reported — nothing was lost. Falls back to
/// plain equality if either value is not a JSON object.
#[must_use]
fn first_field_lost_in_reconstruction(
    original: &serde_json::Value,
    reconstructed: &serde_json::Value,
) -> Option<String> {
    let (Some(original), Some(reconstructed)) = (original.as_object(), reconstructed.as_object())
    else {
        return (original != reconstructed).then(|| "<non-object value>".to_string());
    };
    original
        .iter()
        .find(|(key, value)| {
            let now = reconstructed.get(key.as_str());
            let text = value.as_str().filter(|_| key.as_str() == "content");
            let same_text = text.is_some_and(|text| {
                let text = unix_endings(text);
                now.and_then(|now| now.as_str()) == Some(trimmed_body(&text))
            });
            now != Some(*value) && !same_text
        })
        .map(|(key, _)| key.clone())
}

/// Converts one YAML value to JSON, wrapping conversion failure with the
/// offending field's name for diagnostics.
fn yaml_value_to_json(field: &str, value: &Value) -> Result<serde_json::Value, FrontmatterError> {
    serde_json::to_value(value).map_err(|source| FrontmatterError::JsonConversion {
        field: field.to_string(),
        source,
    })
}

/// Converts one JSON value to YAML, wrapping conversion failure with the
/// offending field's name for diagnostics.
fn json_value_to_yaml(field: &str, value: &serde_json::Value) -> Result<Value, FrontmatterError> {
    serde_norway::to_value(value).map_err(|source| FrontmatterError::YamlConversion {
        field: field.to_string(),
        source,
    })
}

/// Said when a file is neither markdown that opens with frontmatter nor
/// JSON: the usual cause is a markdown file with no frontmatter block.
const NO_FRONTMATTER_HINT: &str = ". The file does not open with a `---` frontmatter block, so it \
                                   was read as JSON-LD. A markdown MIF document must open with \
                                   frontmatter holding at least `id`, `type` and `created`: add \
                                   that block and validate again";

/// What to add to the message that `contents`, read from `path`, is no JSON:
/// that frontmatter is missing, if the file may be meant as markdown. Empty
/// for JSON with a mistake.
#[must_use]
pub fn no_frontmatter_hint(path: &std::path::Path, contents: &str) -> &'static str {
    let markdown = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"));
    if markdown || !contents.trim_start().starts_with(['{', '[']) {
        NO_FRONTMATTER_HINT
    } else {
        ""
    }
}

/// The id that the document `contents` names, as its JSON-LD has it, if one
/// can be read. The rest of the document may have any mistake.
///
/// # Examples
///
/// ```rust
/// let text = "---\nid: a\ntype: no such type\n---\n";
/// assert_eq!(mif_frontmatter::named_id(text).as_deref(), Some("urn:mif:a"));
/// assert_eq!(mif_frontmatter::named_id("A page."), None);
/// ```
#[must_use]
pub fn named_id(contents: &str) -> Option<String> {
    let contents = contents.strip_prefix('\u{feff}').unwrap_or(contents);
    let (literal, short) = if contents.trim_start().starts_with("---") {
        let (frontmatter, _body) = parse_markdown(contents).ok()?;
        let text = |key| {
            frontmatter
                .get(key)
                .map(|id| id.as_str().map(str::to_owned))
        };
        (text("@id"), text("id"))
    } else {
        let value: serde_json::Value = serde_json::from_str(contents).ok()?;
        let id = value.get("@id").map(|id| id.as_str().map(str::to_owned));
        (id, None)
    };
    let id = match literal {
        Some(id) => id?,
        None => format!("urn:mif:{}", short??),
    };
    let bare = id.strip_prefix("urn:mif:").unwrap_or(&id);
    (!bare.trim().is_empty()).then_some(id)
}

#[cfg(test)]
mod tests {
    use mif_problem::ToProblem;

    use super::{
        FrontmatterError, FrontmatterShape, jsonld_roundtrip_lossless, jsonld_to_md, md_to_jsonld,
        parse_markdown, roundtrip_lossless, serialize_markdown,
    };

    const RATE_LIMIT_POLICY: &str = r"---
id: 7b3c1e90-5a2f-4c8d-9e10-2f6a4b8c1d3e
type: semantic
created: 2026-01-15T10:30:00Z
modified: 2026-01-20T09:00:00Z
namespace: _semantic/policies
title: API Rate Limit Policy
summary: Declarative limits for the public API gateway.
tags:
  - api
  - policy
  - gateway
relationships:
  - type: derived-from
    target: /episodic/incident-2026-01-rate-spike.md
    strength: 0.9
  - type: relates-to
    target: /procedural/rotate-api-keys.md
---

# API Rate Limit Policy

Declarative knowledge: the public API gateway enforces a sliding-window rate
limit of 600 requests per minute per API key, with a burst allowance of 100.

## Rationale

The limit was set after observing sustained abuse traffic. It balances
legitimate batch consumers against gateway saturation.

## Relationships

- derived-from [Rate Spike Incident](/episodic/incident-2026-01-rate-spike.md)
- relates-to [Rotate API Keys](/procedural/rotate-api-keys.md)
";

    #[test]
    fn round_trips_the_rate_limit_policy_fixture_losslessly() {
        roundtrip_lossless(RATE_LIMIT_POLICY).unwrap();
    }

    #[test]
    fn parse_markdown_rejects_missing_frontmatter() {
        let err = parse_markdown("# Just a heading\n\nNo frontmatter here.\n").unwrap_err();
        assert!(matches!(err, FrontmatterError::MissingFrontmatter));
    }

    #[test]
    fn parse_markdown_rejects_unclosed_frontmatter() {
        let err = parse_markdown("---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\n").unwrap_err();
        assert!(matches!(err, FrontmatterError::MissingFrontmatter));
    }

    #[test]
    fn serialize_markdown_reorders_extra_keys_after_canonical_order() {
        let (frontmatter, body) = parse_markdown(
            "---\nzeta_extra: last\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\nalpha_extra: also-extra\n---\n\nBody.\n",
        )
        .unwrap();
        let text = serialize_markdown(&frontmatter, &body).unwrap();
        assert_eq!(
            text,
            "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\nzeta_extra: last\nalpha_extra: also-extra\n---\n\nBody.\n"
        );
    }

    #[test]
    fn full_roundtrip_preserves_keys_outside_frontmatter_order() {
        // Deliberate improvement over mif_convert.py (see the module doc
        // comment "Known deviations"): a genuinely unknown key (not in
        // FRONTMATTER_ORDER, not part of the canonical MIF schema) must
        // survive the full markdown -> json-ld -> markdown pipeline, not
        // just serialize_markdown alone.
        let md = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\ncustom_unknown_field: hello\n---\n\nBody.\n";
        roundtrip_lossless(md).unwrap();

        let (frontmatter, body) = parse_markdown(md).unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert_eq!(jsonld["custom_unknown_field"], "hello");
        let (recovered, _) = jsonld_to_md(&jsonld, FrontmatterShape::V1Canonical).unwrap();
        assert_eq!(
            recovered
                .get("custom_unknown_field")
                .and_then(|v| v.as_str()),
            Some("hello")
        );
    }

    #[test]
    fn full_roundtrip_preserves_keys_within_frontmatter_order() {
        let md = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\naliases:\n  - old-name\n---\n\nBody.\n";
        roundtrip_lossless(md).unwrap();
    }

    #[test]
    fn timestamp_falls_back_from_modified_to_created() {
        let (frontmatter, body) =
            parse_markdown("---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ncreated: 2026-01-01T00:00:00Z\n---\n\nBody.\n").unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert_eq!(jsonld["timestamp"], "2026-01-01T00:00:00Z");
    }

    #[test]
    fn timestamp_prefers_modified_over_created() {
        let (frontmatter, body) = parse_markdown(
            "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ncreated: 2026-01-01T00:00:00Z\nmodified: 2026-02-02T00:00:00Z\n---\n\nBody.\n",
        )
        .unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert_eq!(jsonld["timestamp"], "2026-02-02T00:00:00Z");
    }

    #[test]
    fn datetime_values_come_through_as_plain_strings() {
        // serde_norway has no implicit YAML timestamp resolution (unlike
        // PyYAML), so unquoted timestamps already deserialize as strings
        // with no extra stringification step required.
        let (frontmatter, _) =
            parse_markdown("---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ncreated: 2026-01-15T10:30:00Z\n---\n\nBody.\n").unwrap();
        let created = frontmatter.get("created").unwrap();
        assert_eq!(created.as_str(), Some("2026-01-15T10:30:00Z"));
    }

    #[test]
    fn md_to_jsonld_rejects_non_string_id() {
        let (frontmatter, body) = parse_markdown("---\nid: 42\n---\n\nBody.\n").unwrap();
        let err = md_to_jsonld(&frontmatter, &body).unwrap_err();
        assert!(matches!(err, FrontmatterError::FieldNotAString { field } if field == "id"));
    }

    #[test]
    fn jsonld_to_md_strips_urn_prefix_from_id() {
        let jsonld = serde_json::json!({"@id": "urn:mif:4a175bd8-b7cd-5dcb-a332-a8236a4de383", "content": ""});
        let (frontmatter, _) = jsonld_to_md(&jsonld, FrontmatterShape::V1Canonical).unwrap();
        assert_eq!(
            frontmatter.get("id").and_then(|v| v.as_str()),
            Some("4a175bd8-b7cd-5dcb-a332-a8236a4de383")
        );
    }

    #[test]
    fn jsonld_to_md_leaves_id_unchanged_without_urn_prefix() {
        let jsonld = serde_json::json!({"@id": "not-a-urn", "content": ""});
        let (frontmatter, _) = jsonld_to_md(&jsonld, FrontmatterShape::V1Canonical).unwrap();
        assert_eq!(
            frontmatter.get("id").and_then(|v| v.as_str()),
            Some("not-a-urn")
        );
    }

    #[test]
    fn jsonld_to_md_rejects_non_object_input() {
        let err = jsonld_to_md(
            &serde_json::json!(["not", "an", "object"]),
            FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        assert!(matches!(err, FrontmatterError::JsonNotAnObject));
    }

    #[test]
    fn empty_frontmatter_block_parses_to_empty_mapping() {
        let (frontmatter, body) = parse_markdown("---\n\n---\n\nBody.\n").unwrap();
        assert!(frontmatter.is_empty());
        assert_eq!(body, "\nBody.\n");
    }

    #[test]
    fn missing_frontmatter_and_roundtrip_drift_map_to_distinct_problem_types() {
        let missing = parse_markdown("no frontmatter here")
            .unwrap_err()
            .to_problem();
        assert_eq!(
            missing.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/missing-frontmatter/v1"
        );
        assert_eq!(missing.status, 422);
        assert_eq!(missing.exit_code, Some(2));
        assert!(missing.suggested_fix.is_some());

        let drift = FrontmatterError::RoundTripDrift {
            expected: "a".to_string(),
            recovered: "b".to_string(),
        }
        .to_problem();
        assert_eq!(
            drift.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/roundtrip-drift/v1"
        );
        assert_eq!(drift.exit_code, Some(4));
        assert_ne!(missing.problem_type, drift.problem_type);
    }

    #[test]
    fn frontmatter_shape_try_from_accepts_the_two_known_names() {
        assert_eq!(
            FrontmatterShape::try_from("v1-canonical").unwrap(),
            FrontmatterShape::V1Canonical
        );
        assert_eq!(
            FrontmatterShape::try_from("pre-projected").unwrap(),
            FrontmatterShape::PreProjected
        );
    }

    #[test]
    fn frontmatter_shape_try_from_rejects_unknown_names() {
        let error = FrontmatterShape::try_from("PreProjected").unwrap_err();
        assert!(matches!(error, FrontmatterError::UnknownShape(_)));
        let problem = error.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/unknown-frontmatter-shape/v1"
        );
        assert_eq!(problem.status, 400);
        assert_eq!(problem.exit_code, Some(2));
    }

    #[test]
    fn jsonld_roundtrip_lossless_accepts_a_conformant_document() {
        let jsonld = serde_json::json!({
            "@context": "https://mif-spec.dev/schema/context.jsonld",
            "@type": "Concept",
            "@id": "urn:mif:89886348-4773-5732-88b5-84366da76468",
            "conceptType": "semantic",
            "content": "Test content.",
            "created": "2026-01-01T00:00:00Z",
        });
        let (_, body) = jsonld_roundtrip_lossless(&jsonld, FrontmatterShape::V1Canonical).unwrap();
        assert_eq!(body, "Test content.");
    }

    #[test]
    fn white_space_around_a_body_is_no_drift() {
        let id = "89886348-4773-5732-88b5-84366da76468";
        let text = format!("---\nid: {id}\n---\n  \n\n    code\n\nText.\n\n");
        roundtrip_lossless(&text).unwrap();
        let (frontmatter, body) = parse_markdown(&text).unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert_eq!(jsonld["content"], "    code\n\nText.");
        for content in [
            "Text.\n",
            "\n    code\n",
            "",
            "One.\r\nTwo.\r\n",
            "One.\r\r\nTwo.",
        ] {
            let jsonld = serde_json::json!({
                "@id": format!("urn:mif:{id}"),
                "content": content,
                "summary": "Ends in line breaks.\n\n",
            });
            let (frontmatter, body) =
                jsonld_roundtrip_lossless(&jsonld, FrontmatterShape::V1Canonical).unwrap();
            let text = serialize_markdown(&frontmatter, &body).unwrap();
            assert!(!text.contains('\r'), "{text:?}");
        }
        let (one, other) = (
            serde_json::json!({"content": "Text."}),
            serde_json::json!({"content": "Tex"}),
        );
        assert_eq!(
            super::first_field_lost_in_reconstruction(&one, &other).as_deref(),
            Some("content")
        );
    }

    #[test]
    fn jsonld_roundtrip_lossless_rejects_a_field_that_cannot_be_regenerated() {
        // A `timestamp` value with no backing `created`/`modified` to
        // regenerate it from is silently dropped by `jsonld_to_md` (always
        // a derived-only mirror) — real data loss that must surface as
        // drift, not a false "lossless" report.
        let jsonld = serde_json::json!({
            "@context": "https://mif-spec.dev/schema/context.jsonld",
            "@type": "Concept",
            "@id": "urn:mif:86444d37-f6ca-5b8e-a594-378fcb9d3e7e",
            "conceptType": "semantic",
            "content": "Test content.",
            "timestamp": "2026-01-01T00:00:00Z",
        });
        let error = jsonld_roundtrip_lossless(&jsonld, FrontmatterShape::V1Canonical).unwrap_err();
        assert!(matches!(error, FrontmatterError::RoundTripDrift { .. }));
    }

    #[test]
    fn jsonld_roundtrip_lossless_does_not_flag_a_synthesized_field_as_lost() {
        // Non-regression: a document with no explicit `timestamp` at all
        // must not false-positive just because the reconstruction gains
        // one (md_to_jsonld always synthesizes it from created/modified).
        let jsonld = serde_json::json!({
            "@context": "https://mif-spec.dev/schema/context.jsonld",
            "@type": "Concept",
            "@id": "urn:mif:992e1654-6276-56a1-b993-3e529112a8ac",
            "conceptType": "semantic",
            "content": "Test content.",
            "created": "2026-01-01T00:00:00Z",
        });
        assert!(jsonld_roundtrip_lossless(&jsonld, FrontmatterShape::V1Canonical).is_ok());
    }

    /// A fixture populating every field `mif.schema.json`'s root object
    /// defines, plus one field it does not (`custom_extra_field`) — proving
    /// the full spec surface, not just a sample of it, survives the round
    /// trip losslessly.
    const FULL_SPEC_FIXTURE: &str = r"---
id: 823357c1-7445-562a-97fa-7d26b4016f69
type: semantic
memoryType: semantic
created: 2026-01-15T10:30:00Z
modified: 2026-01-20T09:00:00Z
namespace: _semantic/full-spec-demo
title: Full MIF Spec Surface Fixture
summary: Exercises every root-level field mif.schema.json defines.
properties:
  domain: testing
compressedAt: 2026-02-01T00:00:00Z
tags:
  - full-spec
  - fixture
aliases:
  - old-full-spec-name
temporal:
  '@type': TemporalMetadata
  validFrom: '2026-01-15T00:00:00Z'
  validUntil: '2027-01-15T00:00:00Z'
  ttl: P6M
  recordedAt: '2026-01-15T10:30:00Z'
  decay:
    model: exponential
    halfLife: P3M
    currentStrength: 0.9
provenance:
  '@type': Provenance
  sourceType: agent_inferred
  agent: claude-5-opus
  agentVersion: '2026.07'
  confidence: 0.85
  trustLevel: high_confidence
  statements:
    - attribute: name
      confidence: 0.4
    - relationship: { type: relates-to, target: /semantic/another-fixture.md }
      confidence: 1
embedding:
  '@type': EmbeddingReference
  model: all-MiniLM-L6-v2
  modelVersion: '1.0'
  dimensions: 384
  normalized: true
  vectorUri: file:///tmp/vector.bin
relationships:
  - type: relates-to
    target: /semantic/another-fixture.md
    strength: 0.7
citations:
  - '@type': Citation
    citationType: article
    citationRole: supports
    title: A supporting source
    url: https://example.com/source
entities:
  - '@type': EntityReference
    entity:
      '@id': urn:mif:entity:person:jane-smith
    entityType: Person
documents:
  - '@type': DocumentReference
    url: https://example.com/doc.pdf
    title: Source PDF
    documentType: pdf
    contentType: application/pdf
ontology:
  id: trend-analysis
  version: 1.0.0
entity:
  name: Full spec fixture entity
  entity_type: emerging-issue
custom_extra_field: a value mif.schema.json does not define
---

Body content exercising every root-level MIF field.
";

    #[test]
    fn full_spec_fixture_round_trips_losslessly() {
        roundtrip_lossless(FULL_SPEC_FIXTURE).unwrap();
    }

    #[test]
    fn full_spec_fixture_projects_every_field_into_jsonld() {
        let (frontmatter, body) = parse_markdown(FULL_SPEC_FIXTURE).unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();

        assert_eq!(
            jsonld["@id"],
            "urn:mif:823357c1-7445-562a-97fa-7d26b4016f69"
        );
        assert_eq!(jsonld["conceptType"], "semantic");
        assert_eq!(jsonld["memoryType"], "semantic");
        assert_eq!(jsonld["namespace"], "_semantic/full-spec-demo");
        assert_eq!(jsonld["temporal"]["validFrom"], "2026-01-15T00:00:00Z");
        assert_eq!(jsonld["temporal"]["decay"]["model"], "exponential");
        assert_eq!(jsonld["provenance"]["sourceType"], "agent_inferred");
        assert_eq!(jsonld["provenance"]["agent"], "claude-5-opus");
        // The JSON-LD holds this list as it is (MIF 1.7.0, section 12.4).
        assert_eq!(
            jsonld["provenance"]["statements"],
            serde_json::json!([
                { "attribute": "name", "confidence": 0.4 },
                {
                    "relationship": {
                        "type": "relates-to",
                        "target": "/semantic/another-fixture.md",
                    },
                    "confidence": 1,
                },
            ])
        );
        assert_eq!(jsonld["embedding"]["dimensions"], 384);
        assert_eq!(jsonld["embedding"]["normalized"], true);
        assert_eq!(jsonld["citations"][0]["citationType"], "article");
        assert_eq!(jsonld["documents"][0]["@type"], "DocumentReference");
        assert_eq!(jsonld["documents"][0]["documentType"], "pdf");
        assert_eq!(jsonld["ontology"]["id"], "trend-analysis");
        assert_eq!(jsonld["entity"]["entity_type"], "emerging-issue");
        assert_eq!(
            jsonld["custom_extra_field"],
            "a value mif.schema.json does not define"
        );

        // Validates against the canonical schema this crate is meant to
        // feed, not just this crate's own round-trip check.
        mif_schema::validate_document(&jsonld).unwrap();
    }

    #[test]
    fn every_provenance_source_type_round_trips_losslessly() {
        for source_type in [
            "user_explicit",
            "user_implicit",
            "agent_inferred",
            "external_import",
            "system_generated",
        ] {
            let md = format!(
                "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\nprovenance:\n  '@type': Provenance\n  sourceType: {source_type}\n---\n\nBody.\n"
            );
            let result = roundtrip_lossless(&md);
            assert!(
                result.is_ok(),
                "sourceType {source_type} failed to round-trip: {result:?}"
            );

            let (frontmatter, body) = parse_markdown(&md).unwrap();
            let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
            assert_eq!(jsonld["provenance"]["sourceType"], source_type);
            mif_schema::validate_document(&jsonld).unwrap();
        }
    }

    #[test]
    fn document_reference_identified_by_id_instead_of_url_round_trips() {
        // DocumentReference's schema requires either `url` or `id` (anyOf),
        // not necessarily both — exercise the `id`-only branch too.
        let md = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\ndocuments:\n  - '@type': DocumentReference\n    id: urn:doc:internal-note-1\n    title: Internal note\n---\n\nBody.\n";
        roundtrip_lossless(md).unwrap();

        let (frontmatter, body) = parse_markdown(md).unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert_eq!(jsonld["documents"][0]["id"], "urn:doc:internal-note-1");
        mif_schema::validate_document(&jsonld).unwrap();
    }

    #[test]
    fn the_real_rht_report_with_context_shaped_frontmatter_round_trips() {
        // Regression fixture for the actual failure this redesign fixes:
        // research-harness-template's Level-3 report frontmatter already
        // embeds `@context`/`@type`/`@id`/`conceptType` directly, plus a
        // `slug`/`version` pair the v1.0 canonical shape doesn't define.
        // Before the generic-passthrough redesign, `roundtrip_lossless`
        // rejected this with RoundTripDrift because `slug`/`version` (and
        // the already-JSON-LD-shaped keys) fell outside the fixed
        // FRONTMATTER_ORDER passthrough list.
        let md = r#"---
slug: reports/example-topic/report-exec-summary
version: 1
'@context': https://mif-spec.dev/schema/context.jsonld
'@type': Concept
'@id': urn:mif:70045db9-2cd2-54b0-8f9c-7c7a69130d69
conceptType: semantic
namespace: harness/example-topic
title: 'Executive Summary: An Example Report'
created: "2026-06-28T14:09:45Z"
provenance:
  '@type': Provenance
  sourceType: system_generated
  confidence: 0.9
  trustLevel: moderate_confidence
---

This exec-summary synthesis covers example findings.
"#;
        roundtrip_lossless(md).unwrap();
    }

    #[test]
    fn pre_projected_shape_does_not_synthesize_timestamp_when_absent() {
        // Regression test: md_to_jsonld must not unconditionally overwrite
        // `timestamp`/`description` for PreProjected documents just because
        // it does for V1Canonical ones.
        let md = "---\n'@id': urn:mif:b9ec008c-8581-5ffd-b826-fc0ae7569661\nconceptType: semantic\ncreated: 2026-01-01T00:00:00Z\n---\n\nBody.\n";
        let (frontmatter, body) = parse_markdown(md).unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert!(jsonld.get("timestamp").is_none());
        assert!(jsonld.get("description").is_none());
    }

    #[test]
    fn pre_projected_shape_preserves_a_literal_timestamp_field_losslessly() {
        // The exact collision review-bugscan flagged: a PreProjected
        // document with its own literal `timestamp` field (not a
        // created/modified mirror) must not have that value clobbered or
        // dropped on round trip.
        let md = "---\n'@id': urn:mif:b9ec008c-8581-5ffd-b826-fc0ae7569661\nconceptType: semantic\ncreated: 2026-01-01T00:00:00Z\ntimestamp: a-custom-literal-value\ndescription: a custom literal description\n---\n\nBody.\n";
        roundtrip_lossless(md).unwrap();

        let (frontmatter, body) = parse_markdown(md).unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert_eq!(jsonld["timestamp"], "a-custom-literal-value");
        assert_eq!(jsonld["description"], "a custom literal description");
    }

    #[test]
    fn v1_canonical_shape_still_synthesizes_timestamp_and_description() {
        // Confirms the fix above didn't regress V1Canonical's existing,
        // intentional derived-mirror behavior.
        let md = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\nsummary: A summary.\n---\n\nBody.\n";
        let (frontmatter, body) = parse_markdown(md).unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert_eq!(jsonld["timestamp"], "2026-01-01T00:00:00Z");
        assert_eq!(jsonld["description"], "A summary.");
    }

    #[test]
    fn v1_canonical_shape_round_trips_a_literal_description_field_without_summary() {
        // Regression test for the mif-rs#38 bug: a V1Canonical document
        // carrying its own literal `description` frontmatter key (no
        // `summary` field to derive it from) failed roundtrip_lossless
        // because jsonld_to_md unconditionally treated `description` as a
        // derived-only mirror and dropped it.
        let md = "---\nid: a3ba017d-91ea-5666-938f-2cf3715f769e\ntype: semantic\ncreated: 2026-07-05T00:00:00Z\ndescription: any description here\ntags:\n- x\n---\n\nBody A.\n";
        roundtrip_lossless(md).unwrap();

        let (frontmatter, body) = parse_markdown(md).unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert_eq!(jsonld["description"], "any description here");
        assert!(jsonld.get("summary").is_none());
    }

    #[test]
    fn parse_markdown_rejects_invalid_yaml_syntax_and_maps_to_a_problem() {
        let err = parse_markdown("---\n[1, 2\n---\n\nBody.\n").unwrap_err();
        assert!(matches!(err, FrontmatterError::Yaml { .. }));
        let problem = err.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/invalid-frontmatter-yaml/v1"
        );
        assert_eq!(problem.status, 422);
        assert!(problem.suggested_fix.is_some());
    }

    #[test]
    fn parse_markdown_rejects_sequence_frontmatter_as_not_a_mapping_and_maps_to_a_problem() {
        let err = parse_markdown("---\n- a\n- b\n---\n\nBody.\n").unwrap_err();
        assert!(matches!(err, FrontmatterError::NotAMapping));
        let problem = err.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/frontmatter-not-a-mapping/v1"
        );
        assert_eq!(problem.status, 422);
        assert!(problem.suggested_fix.is_some());
    }

    #[test]
    fn md_to_jsonld_omits_id_when_frontmatter_has_none() {
        // Exercises the `if let Some(id_value) = frontmatter.get("id")`
        // branch's "absent" path — every other test in this suite supplies
        // an `id`, so the no-id case was otherwise never taken.
        let (frontmatter, body) = parse_markdown("---\ntype: semantic\n---\n\nBody.\n").unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert!(jsonld.get("@id").is_none());
        assert_eq!(jsonld["conceptType"], "semantic");
    }

    #[test]
    fn jsonld_to_md_omits_id_when_jsonld_has_none() {
        // Mirror of the test above, on the jsonld_to_md side: the
        // "@id absent" path of its own `if let Some(id_value)` branch.
        let jsonld = serde_json::json!({"conceptType": "semantic", "content": "Body."});
        let (frontmatter, body) = jsonld_to_md(&jsonld, FrontmatterShape::V1Canonical).unwrap();
        assert!(frontmatter.get("id").is_none());
        assert_eq!(body, "Body.");
    }

    #[test]
    fn jsonld_to_md_rejects_non_string_id_and_maps_to_a_problem() {
        let jsonld = serde_json::json!({"@id": 42, "content": ""});
        let err = jsonld_to_md(&jsonld, FrontmatterShape::V1Canonical).unwrap_err();
        assert!(matches!(err, FrontmatterError::FieldNotAString { ref field } if field == "@id"));
        let problem = err.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/field-not-a-string/v1"
        );
        assert_eq!(problem.status, 422);
    }

    #[test]
    fn jsonld_to_md_rejects_non_object_input_and_maps_to_a_problem() {
        let err = jsonld_to_md(
            &serde_json::json!(["not", "an", "object"]),
            FrontmatterShape::V1Canonical,
        )
        .unwrap_err();
        assert!(matches!(err, FrontmatterError::JsonNotAnObject));
        let problem = err.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/jsonld-not-an-object/v1"
        );
        assert_eq!(problem.status, 422);
    }

    #[test]
    fn non_string_top_level_frontmatter_key_is_dropped_and_causes_roundtrip_drift() {
        // A bare numeric key (`123: ...`) resolves to a non-string YAML
        // scalar; md_to_jsonld's generic pass-through loop can only key a
        // JSON object by a Rust &str, so it silently `continue`s past any
        // frontmatter key that isn't a string (see the `key.as_str()` else
        // branch). That silent drop is exactly what turns a real
        // roundtrip_lossless call into genuine RoundTripDrift, not just a
        // hand-constructed FrontmatterError::RoundTripDrift value.
        let md = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\n123: orphaned-value\n---\n\nBody.\n";

        let (frontmatter, body) = parse_markdown(md).unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        assert!(jsonld.get("123").is_none());

        let err = roundtrip_lossless(md).unwrap_err();
        assert!(matches!(err, FrontmatterError::RoundTripDrift { .. }));
    }

    #[test]
    fn a_complex_yaml_mapping_key_nested_in_a_field_fails_json_conversion() {
        // Real, spec-legal YAML (the explicit `? ... : ...` complex-key
        // form) that JSON's data model cannot represent: a mapping keyed by
        // a sequence. Unlike a non-string *top-level* frontmatter key (which
        // md_to_jsonld silently skips, see the test above), this key is
        // buried inside a field's *value*, so yaml_value_to_json actually
        // attempts — and fails — to convert it, hitting its JsonConversion
        // error path for real rather than by hand-constructing the variant.
        let md = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\nproperties:\n  ? [1, 2]\n  : value\n---\n\nBody.\n";
        let (frontmatter, body) = parse_markdown(md).unwrap();
        let err = md_to_jsonld(&frontmatter, &body).unwrap_err();
        assert!(
            matches!(err, FrontmatterError::JsonConversion { ref field, .. } if field == "properties")
        );
        let problem = err.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/field-json-conversion-failure/v1"
        );
        assert_eq!(problem.status, 422);
    }

    #[test]
    fn yaml_serialize_yaml_conversion_and_json_roundtrip_variants_map_to_expected_problems() {
        // These three variants' own error-construction call sites
        // (`YamlSerialize`/`YamlConversion`'s serde_norway failure and
        // `JsonRoundTrip`'s serde_json failure) are not reachable through
        // this crate's public functions with a legitimately constructed
        // input — see the module-level note on json_value_to_yaml's mirror
        // branch. Constructed directly here (each `#[source]` obtained from
        // a real, independently forced parse failure) purely to prove the
        // `meta()`/`to_problem()` mapping for each variant, per the two
        // "internal bug" arms of `FrontmatterError::to_problem`.
        let forced_yaml_error =
            || serde_norway::from_str::<serde_norway::Value>("[1, 2").unwrap_err();
        let forced_json_error =
            || serde_json::from_str::<serde_json::Value>("not json").unwrap_err();

        let yaml_serialize = FrontmatterError::YamlSerialize {
            source: forced_yaml_error(),
        };
        let problem = yaml_serialize.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/yaml-serialization-failure/v1"
        );
        assert_eq!(problem.status, 500);
        assert_eq!(problem.exit_code, Some(1));
        assert!(problem.suggested_fix.is_some());
        assert!(!problem.code_actions.is_empty());

        let yaml_conversion = FrontmatterError::YamlConversion {
            field: "some_field".to_string(),
            source: forced_yaml_error(),
        };
        let problem = yaml_conversion.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/field-yaml-conversion-failure/v1"
        );
        assert_eq!(problem.status, 422);

        let json_roundtrip = FrontmatterError::JsonRoundTrip {
            source: forced_json_error(),
        };
        let problem = json_roundtrip.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/json-roundtrip-failure/v1"
        );
        assert_eq!(problem.status, 500);
        assert_eq!(problem.exit_code, Some(1));
        assert!(problem.suggested_fix.is_some());
        assert!(!problem.code_actions.is_empty());
    }

    /// A document with a multi-line frontmatter scalar and a body holding a
    /// heading, a code fence and a table, saved with `\n` line endings.
    const LINE_ENDING_FIXTURE: &str = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\ntitle: Line endings\nsummary: |\n  First line.\n  Second line.\ntags:\n  - one\n  - two\n---\n\n# Heading\n\nFirst paragraph,\nwrapped.\n\n```sh\necho one\necho two\n```\n\n| a | b |\n| - | - |\n| 1 | 2 |\n";

    /// Everything the crate derives from a document, for comparing one
    /// document with a copy of it saved another way.
    fn derived(md: &str) -> (super::Frontmatter, String, serde_json::Value, String) {
        let (frontmatter, body) = parse_markdown(md).unwrap();
        let jsonld = md_to_jsonld(&frontmatter, &body).unwrap();
        let emitted = serialize_markdown(&frontmatter, &body).unwrap();
        roundtrip_lossless(md).unwrap();
        (frontmatter, body, jsonld, emitted)
    }

    #[test]
    fn a_crlf_document_reads_as_its_lf_twin() {
        let crlf = LINE_ENDING_FIXTURE.replace('\n', "\r\n");
        assert_eq!(crlf.matches("\r\n").count(), 26);

        let from_lf = derived(LINE_ENDING_FIXTURE);
        let from_crlf = derived(&crlf);
        assert_eq!(from_crlf, from_lf);

        let (_frontmatter, body, jsonld, emitted) = from_crlf;
        assert!(!body.contains('\r'));
        assert!(!emitted.contains('\r'));
        assert!(!serde_json::to_string(&jsonld).unwrap().contains("\\r"));
        assert_eq!(jsonld["summary"], "First line.\nSecond line.\n");
    }

    #[test]
    fn a_document_with_mixed_line_endings_reads_as_its_lf_twin() {
        // Only the frontmatter fences and some body lines end in `\r\n`,
        // as after an editor on one system changes part of a file from
        // another.
        let mixed = LINE_ENDING_FIXTURE
            .replacen("---\n", "---\r\n", 2)
            .replace("wrapped.\n", "wrapped.\r\n")
            .replace("echo one\n", "echo one\r\n");
        assert_ne!(mixed, LINE_ENDING_FIXTURE);
        assert_eq!(derived(&mixed), derived(LINE_ENDING_FIXTURE));
    }

    #[test]
    fn a_crlf_closing_fence_at_the_end_of_the_file_is_read() {
        let (frontmatter, body) = parse_markdown("---\r\nid: only\r\n---\r\n").unwrap();
        assert_eq!(
            frontmatter.get("id").and_then(|id| id.as_str()),
            Some("only")
        );
        assert_eq!(body, "");
        let (_frontmatter, body) = parse_markdown("---\r\nid: only\r\n---").unwrap();
        assert_eq!(body, "");
    }

    #[test]
    fn a_leading_byte_order_mark_is_not_part_of_the_document() {
        let lf = derived(LINE_ENDING_FIXTURE);
        let with_mark = format!("\u{feff}{LINE_ENDING_FIXTURE}");
        assert_eq!(derived(&with_mark), lf);
        let with_mark_and_crlf = with_mark.replace('\n', "\r\n");
        assert_eq!(derived(&with_mark_and_crlf), lf);
    }

    #[test]
    fn a_lone_carriage_return_is_not_a_line_ending() {
        // The mif-docs Node engine reads `\r\n` and `\n` as line endings and
        // nothing else, so a file with bare `\r` line endings has no
        // frontmatter fence in either engine.
        let cr_only = LINE_ENDING_FIXTURE.replace('\n', "\r");
        assert!(matches!(
            parse_markdown(&cr_only),
            Err(FrontmatterError::MissingFrontmatter)
        ));

        // A bare `\r` inside a line is text, and is kept.
        let (_frontmatter, body) =
            parse_markdown("---\r\nid: x\r\n---\r\n\r\nkept\rhere\r\n").unwrap();
        assert_eq!(body, "\nkept\rhere\n");
    }

    #[test]
    fn only_a_file_that_may_be_markdown_is_told_to_add_frontmatter() {
        let hint = |file: &str, text: &str| super::no_frontmatter_hint(file.as_ref(), text);
        assert_eq!(hint("note.json", "\n{\"a\": 1,}"), "");
        assert!(!hint("note.json", "# A heading").is_empty());
        assert!(!hint("note.md", "[a link](b.md)").is_empty());
    }
}
