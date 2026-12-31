//! Telling a client which documents a new build changed.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mif_retrieval_core::{DocId, Instant};
use mif_retrieval_store::Content;
use percent_encoding::percent_decode_str;

use crate::engine::Engine;
use crate::resources::INDEX;
use crate::updates::UpdateState;

/// How often the server looks for a new build while somebody listens.
pub const EVERY: Duration = Duration::from_secs(2);

/// The documents of a build, as the principal sees them.
#[derive(Clone, Default)]
pub struct Seen {
    build: Option<Instant>,
    update: Option<UpdateState>,
    documents: BTreeMap<DocId, Content>,
}

/// What a new build, or another state of the updates, changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct News {
    /// The addresses, of those asked about, whose content is another.
    pub updated: Vec<String>,
    /// Whether the list of documents is another.
    pub list: bool,
}

impl Engine {
    /// The documents of the index as it is.
    pub fn seen(&self) -> Option<Seen> {
        let update = self.settings.updates.state();
        let index = self.index().ok()?;
        Some(Seen {
            update,
            build: index.index_meta().ok()?.built_at,
            documents: index.contents(&self.settings.who).ok()?,
        })
    }

    /// The documents of the index, when its build or the state of its updates is not
    /// that of `before`, which has no build when the index could not be read then. An
    /// index that cannot be read now is looked at again the next time.
    pub fn seen_since(&self, before: &Seen) -> Option<Seen> {
        let update = self.settings.updates.state();
        if Some(self.version()?) != before.build {
            return self.seen();
        }
        (update != before.update).then(|| Seen {
            update,
            ..before.clone()
        })
    }
}

impl Seen {
    /// How `self` differs from `before`, for a client that asked about
    /// `addresses`.
    pub fn news(&self, before: &Self, addresses: &BTreeSet<String>) -> News {
        let changed =
            |address: &&String| address.as_str() == INDEX || self.at(address) != before.at(address);
        let name = |(id, content): (&DocId, &Content)| {
            (id.clone(), content.source.clone(), content.title.clone())
        };
        let names = |seen: &Self| -> Vec<_> { seen.documents.iter().map(name).collect() };
        News {
            updated: addresses.iter().filter(changed).cloned().collect(),
            list: names(self) != names(before),
        }
    }

    /// The document at `address`, and its hash.
    fn at(&self, address: &str) -> Option<(&DocId, &str)> {
        let Some(path) = address.strip_prefix("mif-retrieval://doc/") else {
            let found = self.documents.get_key_value(&address.parse().ok()?);
            return found.map(|(id, content)| (id, content.hash.as_str()));
        };
        let path = percent_decode_str(path).decode_utf8().ok()?;
        let mut documents = self.documents.iter();
        let found = documents.find(|(_, content)| content.source == path);
        found.map(|(id, content)| (id, content.hash.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(documents: &[(u8, &str, &str)]) -> Seen {
        let id = |n| {
            format!("urn:mif:00000000-0000-4000-8000-{n:012}")
                .parse()
                .unwrap()
        };
        let content = |path: &str, hash: &str| Content {
            source: path.to_string(),
            title: None,
            hash: hash.to_string(),
        };
        let documents = documents.iter();
        Seen {
            build: None,
            update: None,
            documents: documents
                .map(|(n, path, hash)| (id(n), content(path, hash)))
                .collect(),
        }
    }

    #[test]
    fn only_what_was_asked_about_and_changed_is_told() {
        let before = seen(&[(1, "a.md", "h"), (2, "b.md", "h"), (3, "c d.md", "h")]);
        let addresses = [
            "urn:mif:00000000-0000-4000-8000-000000000001",
            "mif-retrieval://doc/b.md",
            "mif-retrieval://doc/c%20d.md",
            "urn:mif:00000000-0000-4000-8000-000000000009",
            "nonsense",
            INDEX,
        ];
        let addresses: BTreeSet<String> = addresses.map(String::from).into();
        let news = seen(&[(1, "a.md", "i"), (2, "b.md", "h")]).news(&before, &addresses);
        assert_eq!(
            news.updated,
            [
                "mif-retrieval://doc/c%20d.md",
                INDEX,
                "urn:mif:00000000-0000-4000-8000-000000000001"
            ]
        );
        assert!(news.list);
        let news = seen(&[(1, "a.md", "h"), (2, "b.md", "i"), (3, "c d.md", "h")]);
        let news = news.news(&before, &addresses);
        assert_eq!((news.updated.len(), news.list), (2, false));
    }
}
