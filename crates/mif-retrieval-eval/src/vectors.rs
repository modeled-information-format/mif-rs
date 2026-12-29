//! The passages of a corpus with their vectors, computed or read from a
//! committed cache (decision D24).

use std::collections::BTreeMap;
use std::path::Path;

use mif_embed::passages::{Passage, Span, passages as split};
use mif_retrieval_core::DocId;
use mif_retrieval_models::{Embedder, ModelId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::bm25::estimate_tokens;
use crate::gold::{GoldItem, digest};
use crate::probe::Probe;
use crate::{Corpus, CorpusDoc, EvalError};

/// One passage of a document.
#[derive(Debug, Clone, PartialEq)]
pub struct IndexedPassage {
    /// The document.
    pub doc: DocId,
    /// The heading the passage stands under.
    pub heading: Option<String>,
    /// The text that is embedded: header and body.
    pub text: String,
    /// The body alone.
    pub body: String,
    /// `(start_char, end_char, start_line, end_line)` in the document's body.
    pub span: Option<Span>,
    /// Tokens of `text` by the embedder's tokenizer.
    pub tokens: usize,
    /// The vector of `text`.
    pub vector: Vec<f32>,
}

/// A corpus's passages and a gold set's questions, embedded by one model.
#[derive(Debug, Clone, PartialEq)]
pub struct Embedded {
    /// The model.
    pub model: String,
    /// The model files' commit, when known.
    pub revision: Option<String>,
    /// What the vectors were computed from; see [`Embedded::cache_digest`].
    pub source: String,
    /// What the model said about a few fixed texts then.
    pub probe: Probe,
    /// The passages, by document in path order; a document's first passage is
    /// its summary.
    pub passages: Vec<IndexedPassage>,
    /// The vector of each question.
    pub questions: BTreeMap<String, Vec<f32>>,
}

/// The first line of a cache file. The vectors follow it as little-endian
/// `f32`: one for each passage, then one for each question.
#[derive(Debug, Serialize, Deserialize)]
struct Header {
    model: String,
    revision: Option<String>,
    source: String,
    probe: Probe,
    dim: usize,
    passages: Vec<HeaderPassage>,
    questions: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct HeaderPassage {
    doc: DocId,
    heading: Option<String>,
    text: String,
    body: String,
    span: Option<[usize; 4]>,
    tokens: usize,
}

/// Splits `corpus` into passages and embeds them.
pub fn embed_corpus(
    corpus: &Corpus,
    embedder: &dyn Embedder,
) -> Result<Vec<IndexedPassage>, EvalError> {
    let mut passages = Vec::new();
    for doc in corpus.docs() {
        let mut split = split_doc(doc, embedder);
        let texts: Vec<&str> = split.iter().map(|p| p.text.as_str()).collect();
        let vectors = embedder.embed_passages(&texts)?;
        for (passage, vector) in split.iter_mut().zip(vectors) {
            passage.vector = vector;
        }
        passages.append(&mut split);
    }
    Ok(passages)
}

/// The passages of `doc` as `embedder` counts tokens, without their vectors.
fn split_doc(doc: &CorpusDoc, embedder: &dyn Embedder) -> Vec<IndexedPassage> {
    let split = split(&doc.projection, &|text| embedder.count_tokens(text));
    let passages = split.into_iter().map(|passage| IndexedPassage {
        doc: doc.id.clone(),
        heading: passage.heading,
        tokens: embedder.count_tokens(&passage.text),
        text: passage.text,
        body: passage.body,
        span: passage.span,
        vector: Vec::new(),
    });
    passages.collect()
}

impl Embedded {
    /// Puts the embedded `passages` of `corpus` together with the vectors of
    /// the questions of `items`.
    pub fn compute(
        corpus: &Corpus,
        items: &[GoldItem],
        passages: Vec<IndexedPassage>,
        embedder: &dyn Embedder,
    ) -> Result<Self, EvalError> {
        let texts: Vec<&str> = items.iter().map(|i| i.question.as_str()).collect();
        let vectors = embedder.embed_passages(&texts)?;
        Ok(Self {
            model: embedder.id().repository.clone(),
            revision: Some(embedder.id().revision.clone()),
            source: Self::cache_digest(corpus, items),
            probe: Probe::of(embedder)?,
            passages,
            questions: texts.into_iter().map(str::to_string).zip(vectors).collect(),
        })
    }

    /// A digest of every document and question.
    pub fn source_digest(corpus: &Corpus, items: &[GoldItem]) -> String {
        let docs = corpus
            .docs()
            .iter()
            .map(|d| format!("{}\n{}\n{}", d.path, d.projection, d.body));
        let questions = items.iter().map(|i| i.question.clone());
        let parts: Vec<String> = docs
            .chain(questions)
            .map(|part| digest(&part, 64))
            .collect();
        digest(&parts.join("\n"), 64)
    }

    /// A digest of every document and question and of how the documents are
    /// split into passages, to tell whether cached vectors are still those of
    /// this corpus and gold set.
    ///
    /// The passages are split with [`estimate_tokens`], so no model is needed.
    /// They are not the ones that are embedded, and a change to the splitter
    /// may change only those: [`Embedded::check`] finds that. The version of
    /// `mif-embed` is not in the digest: a release that splits as before leaves
    /// the vectors as they are.
    pub fn cache_digest(corpus: &Corpus, items: &[GoldItem]) -> String {
        let docs = corpus.docs().iter();
        let split = docs.map(|d| passages_text(&split(&d.projection, &estimate_tokens)));
        let parts: Vec<String> = std::iter::once(Self::source_digest(corpus, items))
            .chain(split.map(|part| digest(&part, 64)))
            .collect();
        digest(&parts.join("\n"), 64)
    }

    /// Writes the cache file at `path`.
    pub fn write(&self, path: &Path) -> Result<(), EvalError> {
        let header = Header {
            model: self.model.clone(),
            revision: self.revision.clone(),
            source: self.source.clone(),
            probe: self.probe.clone(),
            dim: self.passages.first().map_or(0, |p| p.vector.len()),
            passages: self
                .passages
                .iter()
                .map(|p| HeaderPassage {
                    doc: p.doc.clone(),
                    heading: p.heading.clone(),
                    text: p.text.clone(),
                    body: p.body.clone(),
                    span: p.span.map(numbers),
                    tokens: p.tokens,
                })
                .collect(),
            questions: self.questions.keys().cloned().collect(),
        };
        let vectors = self.passages.iter().map(|p| &p.vector);
        let bytes = to_bytes(&header, vectors.chain(self.questions.values()))?;
        crate::write_file(path, &bytes)
    }

    /// Reads the cache file at `path`, failing when it is not what `model`
    /// would compute now for `corpus` and `items`.
    pub fn reuse(
        path: &Path,
        corpus: &Corpus,
        items: &[GoldItem],
        model: &dyn Embedder,
    ) -> Result<Self, EvalError> {
        let kept = Self::read(path, corpus, items, model.id())?;
        kept.check(corpus, model)?;
        Ok(kept)
    }

    /// Fails when `model` computes other vectors now, or when `corpus` is split
    /// into other passages with its token counts.
    pub fn check(&self, corpus: &Corpus, model: &dyn Embedder) -> Result<(), EvalError> {
        self.probe.check(model)?;
        let docs = corpus.docs().iter();
        let now: Vec<_> = docs.flat_map(|doc| split_doc(doc, model)).collect();
        let kept = self.passages.iter().map(|kept| IndexedPassage {
            vector: Vec::new(),
            ..kept.clone()
        });
        let kept: Vec<_> = kept.collect();
        if now == kept {
            return Ok(());
        }
        let differ = now.iter().zip(&kept).find(|(now, kept)| now != kept);
        let place = differ.map_or_else(
            || format!("{} instead of {}", now.len(), kept.len()),
            |(now, _)| format!("the first in {}", now.doc),
        );
        Err(EvalError::Config(format!(
            "the documents are now split into other passages than the kept ones ({place}); \
             compute them again (`just eval-cache` for the fixture's)"
        )))
    }

    /// Reads a cache file, failing when it was not computed from `corpus` and
    /// `items` by `model`.
    ///
    /// No model is loaded, so this cannot tell whether the model computes
    /// other vectors or counts other tokens now: [`Embedded::reuse`] and
    /// `just test-models` do.
    pub fn read(
        path: &Path,
        corpus: &Corpus,
        items: &[GoldItem],
        model: &ModelId,
    ) -> Result<Self, EvalError> {
        let bad = |why: &str| EvalError::Config(format!("{}: {why}", path.display()));
        let bytes = std::fs::read(path).map_err(|source| EvalError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let (header, numbers): (Header, _) = from_bytes(&bytes).map_err(|e| bad(&e))?;
        let expected = Self::cache_digest(corpus, items);
        if header.source != expected {
            return Err(bad(&format!(
                "out of date: computed from {}, not from this corpus and gold set as they are split \
                 now ({expected}); \
                 compute it again (`just eval-cache` for the fixture's)",
                header.source
            )));
        }
        let made_by = ModelId {
            repository: header.model.clone(),
            revision: header.revision.clone().unwrap_or_default(),
        };
        if made_by != *model {
            return Err(bad(&format!(
                "out of date: made with {made_by}, not with {model}; \
                 compute it again (`just eval-cache` for the fixture's)"
            )));
        }
        if header.dim == 0
            || numbers.len() != header.dim * (header.passages.len() + header.questions.len())
        {
            return Err(bad("the vectors do not match the header"));
        }
        let mut vectors = numbers.chunks(header.dim).map(<[f32]>::to_vec);
        let passages = header
            .passages
            .into_iter()
            .zip(vectors.by_ref())
            .map(|(p, vector)| IndexedPassage {
                doc: p.doc,
                heading: p.heading,
                text: p.text,
                body: p.body,
                span: p
                    .span
                    .map(|[start_char, end_char, start_line, end_line]| Span {
                        start_char,
                        end_char,
                        start_line,
                        end_line,
                    }),
                tokens: p.tokens,
                vector,
            })
            .collect();
        Ok(Self {
            model: header.model,
            revision: header.revision,
            source: header.source,
            probe: header.probe,
            passages,
            questions: header.questions.into_iter().zip(vectors).collect(),
        })
    }
}

/// The four numbers of `span`, as [`IndexedPassage::span`] names them.
const fn numbers(span: Span) -> [usize; 4] {
    [
        span.start_char,
        span.end_char,
        span.start_line,
        span.end_line,
    ]
}

/// Everything of `passages` that is embedded or kept beside a vector, as JSON:
/// its escaping does not change with the version of Rust, as that of `{:?}` may.
fn passages_text(passages: &[Passage]) -> String {
    let parts = passages
        .iter()
        .map(|p| json!([p.heading, p.text, p.body, p.span.map(numbers)]));
    Value::Array(parts.collect()).to_string()
}

/// `header` as a line of JSON, and after it `vectors` as little-endian `f32`.
pub fn to_bytes<'a>(
    header: &impl Serialize,
    vectors: impl Iterator<Item = &'a Vec<f32>>,
) -> Result<Vec<u8>, EvalError> {
    let mut bytes = serde_json::to_vec(header).map_err(|e| EvalError::Config(e.to_string()))?;
    bytes.push(b'\n');
    for value in vectors.flatten() {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Ok(bytes)
}

/// The header and the numbers that [`to_bytes`] wrote, or what is wrong.
pub fn from_bytes<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<(T, Vec<f32>), String> {
    let end = bytes.iter().position(|b| *b == b'\n');
    let (head, rest) = end
        .and_then(|end| bytes.split_at_checked(end))
        .ok_or("no header line")?;
    let header = serde_json::from_slice(head).map_err(|e| e.to_string())?;
    let (numbers, _) = rest.get(1..).unwrap_or_default().as_chunks::<4>();
    Ok((
        header,
        numbers.iter().map(|b| f32::from_le_bytes(*b)).collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitting_otherwise_changes_what_is_digested() {
        let projection = json!({"title": "Pea sticks", "content": "Push them in.\n\nThen water."});
        let passages = split(&projection, &estimate_tokens);
        assert!(!passages.is_empty());
        let now = passages_text(&passages);
        assert_eq!(now, passages_text(&split(&projection, &estimate_tokens)));

        assert_ne!(now, passages_text(&passages[1..]));
        let changes: [fn(&mut Passage); 4] = [
            |p| p.span = None,
            |p| p.text.push('.'),
            |p| p.body.push('.'),
            |p| p.heading = Some("Another".to_string()),
        ];
        for change in changes {
            // The last one has a span; the first is the summary.
            let mut other = passages.clone();
            change(other.last_mut().unwrap());
            assert_ne!(now, passages_text(&other));
        }
    }

    /// The digests in the committed files hang on this form.
    #[test]
    fn passages_are_digested_as_json() {
        let span = Span {
            start_char: 1,
            end_char: 2,
            start_line: 3,
            end_line: 4,
        };
        let passage = Passage {
            heading: None,
            text: "Één\u{301}\n\"🌱\"".to_string(),
            body: "b".to_string(),
            span: Some(span),
            section: Some(9),
        };
        assert_eq!(
            passages_text(&[passage]),
            "[[null,\"Één\u{301}\\n\\\"🌱\\\"\",\"b\",[1,2,3,4]]]"
        );
    }
}
