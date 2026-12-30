//! The SQLite index of mif-retrieval: schema, migrations, full-text and vector search.
//!
//! Each search, and each read of documents or their changes, takes the principal it is
//! for, and gives only documents that this one may see. [`Index::index_meta`],
//! [`Index::change_log`], and [`Index::meanings`] are about the index as a whole and take
//! none: do not show what only they say. The ranking by words counts how common a word
//! is in all documents, so hidden ones can change the order of those found. [`Writer`]
//! reads everything.

mod changes;
mod entities;
mod error;
mod graph;
mod identifiers;
mod index;
mod meta;
mod rank;
mod rows;
mod schema;
mod search;
mod text;

pub use changes::{ChangeKind, ChangeLog, Content, DocChange};
pub use entities::EntityRow;
pub use error::StoreError;
pub use graph::{GraphDoc, GraphRows, is_below};
pub use identifiers::{Described, EntityFile, Identifiers};
pub use index::Index;
pub use meta::{LinkPhrases, Meanings, Writer};
pub use rank::{RankSource, kept};
pub use rows::DocRows;
pub use schema::{MIGRATE_V1_SQL, MIGRATE_V2_SQL, MIGRATE_V3_SQL, SCHEMA_VERSION};
pub use search::{Filter, Hit, PassageKey};
