//! The BM25 check that removes questions plain keyword search answers.

use mif_retrieval_core::DocId;
use std::path::Path;

use rusqlite::{Connection, OpenFlags, params};

use crate::{Corpus, EvalError};

/// A SQLite FTS5 table over the `mif_embed` passages of a corpus.
#[derive(Debug)]
pub struct Bm25 {
    db: Connection,
}

/// The best passage for a query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The document the passage is from.
    pub doc: DocId,
    /// The passage text.
    pub text: String,
}

/// Estimates model tokens as four thirds of the words, rounded up.
///
/// The generator splits passages with this instead of a model's tokenizer, so
/// a gold set can be regenerated without downloading a model.
pub fn estimate_tokens(text: &str) -> usize {
    (text.split_whitespace().count() * 4).div_ceil(3)
}

impl Bm25 {
    /// Indexes every passage of `corpus`, in memory.
    pub fn build(corpus: &Corpus) -> Result<Self, EvalError> {
        let passages = corpus.docs().iter().flat_map(|doc| {
            mif_embed::passages::passages(&doc.projection, &estimate_tokens)
                .into_iter()
                .map(|passage| (doc.id.as_str(), passage.text))
        });
        Self::create(Path::new(":memory:"), passages)
    }

    /// Opens the index that [`Bm25::create`] wrote at `path`.
    pub fn open(path: &Path) -> Result<Self, EvalError> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Ok(Self { db })
    }

    /// Indexes `(document, text)` pairs in a new database at `path`, which may
    /// be `:memory:`.
    pub fn create<'a>(
        path: &Path,
        passages: impl IntoIterator<Item = (&'a str, impl AsRef<str>)>,
    ) -> Result<Self, EvalError> {
        let mut db = Connection::open(path)?;
        db.execute_batch(
            "CREATE VIRTUAL TABLE passages USING fts5(doc UNINDEXED, text, tokenize = 'unicode61')",
        )?;
        let tx = db.transaction()?;
        {
            let mut insert = tx.prepare("INSERT INTO passages (doc, text) VALUES (?1, ?2)")?;
            for (doc, text) in passages {
                insert.execute(params![doc, text.as_ref()])?;
            }
        }
        tx.commit()?;
        Ok(Self { db })
    }

    /// The top passage for `question`, matching any of its words.
    pub fn top(&self, question: &str) -> Result<Option<Hit>, EvalError> {
        Ok(self.search(question, 1)?.into_iter().next())
    }

    /// The best `limit` documents for `question`, each with its best passage.
    pub fn search(&self, question: &str, limit: usize) -> Result<Vec<Hit>, EvalError> {
        let query: Vec<String> = question
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(|word| format!("\"{word}\""))
            .collect();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let mut statement = self.db.prepare(
            "SELECT doc, text FROM passages WHERE passages MATCH ?1 \
             ORDER BY bm25(passages), rowid",
        )?;
        let mut rows = statement.query(params![query.join(" OR ")])?;
        let mut hits: Vec<Hit> = Vec::new();
        while hits.len() < limit
            && let Some(row) = rows.next()?
        {
            let doc: String = row.get(0)?;
            let doc = DocId::parse(&doc).map_err(|e| EvalError::InvalidCorpus(e.to_string()))?;
            if hits.iter().all(|hit| hit.doc != doc) {
                hits.push(Hit {
                    doc,
                    text: row.get(1)?,
                });
            }
        }
        Ok(hits)
    }
}
