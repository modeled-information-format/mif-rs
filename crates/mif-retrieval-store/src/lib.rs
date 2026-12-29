//! The SQLite index of mif-retrieval: schema, migrations, full-text and vector search.
//!
//! Every search and read takes the principal it is for.

mod changes;
mod entities;
mod error;
mod graph;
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
pub use graph::{GraphDoc, is_below};
pub use index::Index;
pub use meta::{Meanings, Writer};
pub use rank::{RankSource, kept};
pub use rows::DocRows;
pub use schema::{MIGRATE_V1_SQL, MIGRATE_V2_SQL, SCHEMA_VERSION};
pub use search::{Filter, Hit, PassageKey};
