//! The records of entities that a bundle keeps in `.mif/entities/`.

use std::collections::BTreeSet;
use std::path::Path;

use mif_core::BundleFiles;
use mif_resolve::EntityRecord;
use mif_retrieval_store::EntityFile;

use crate::{
    BuildReport, Cleaned, Flagged, Indexer, IngestError, PersonalDataCheck, scan_personal_data,
    strip_invisible,
};

impl Indexer<'_> {
    /// The records of entities in the bundle at `root`, by path. The rules for
    /// documents hold for them too: what to leave out, who may see them, what to
    /// do about personal data, and that the one in `held`, which the index has,
    /// stays while its file cannot be used and no other file describes the entity.
    pub(crate) fn records(
        &self,
        root: &Path,
        held: &[EntityFile],
        report: &mut BuildReport,
    ) -> Vec<EntityFile> {
        let found = BundleFiles::entities_of(root);
        let mut records = Vec::new();
        let mut listed = BTreeSet::new();
        let mut earlier: Vec<&EntityFile> = Vec::new();
        for file in found.entities {
            let parts = file.strip_prefix(root).unwrap_or(&file).components();
            let parts = parts.map(|part| part.as_os_str().to_string_lossy());
            let path = parts.collect::<Vec<_>>().join("/");
            if self.ignore.is_match(&path) {
                continue;
            }
            match self.record(&file, &path, report) {
                Ok(record) => records.push(record),
                Err(error) => {
                    report.skip(&path, &error);
                    let stays = !matches!(
                        error,
                        IngestError::PersonalData { .. } | IngestError::NoScope { .. }
                    );
                    earlier.extend(held.iter().filter(|held| stays && held.path == path));
                },
            }
            listed.insert(path);
        }
        if found.refused > 0 {
            let path = mif_core::BUNDLE_ENTITIES.to_string();
            let count = found.refused;
            let source =
                std::io::Error::other(format!("{count} files or folders in it are closed"));
            report.skip(&path.clone(), &IngestError::Io { path, source });
            // Which records are in there, only the index can tell.
            let unseen = held.iter().filter(|held| !listed.contains(&held.path));
            earlier.extend(unseen.filter(|held| !self.ignore.is_match(&held.path)));
        }
        let read: BTreeSet<String> = records.iter().map(|record| record.urn.clone()).collect();
        earlier.retain(|held| !read.contains(&held.urn));
        for held in earlier {
            records.extend(self.keep_record(held, report));
        }
        // In the order of the index, so that the same records compare as equal.
        records.sort_by(|a, b| a.path.cmp(&b.path));
        records
    }

    /// `held` with the scope that the rules give it now; `None` when they give it
    /// none.
    fn keep_record(&self, held: &EntityFile, report: &mut BuildReport) -> Option<EntityFile> {
        let path = held.path.clone();
        let Some(scope) = self.extractor.scopes.scope(&path, None) else {
            report.skip(&path.clone(), &IngestError::NoScope { path });
            return None;
        };
        Some(EntityFile {
            acl_scope: scope.clone(),
            ..held.clone()
        })
    }

    fn record(
        &self,
        file: &Path,
        path: &str,
        report: &mut BuildReport,
    ) -> Result<EntityFile, IngestError> {
        let text = std::fs::read_to_string(file).map_err(|source| IngestError::Io {
            path: path.to_string(),
            source,
        })?;
        let written = mif_frontmatter::normalize_text(&text);
        let text = strip_invisible(&written);
        let removed_bytes = written.len() - text.len();
        let record = EntityRecord::parse(&text);
        let urn = record.as_ref().and_then(|record| record.id.urn());
        let (record, urn) = record.zip(urn).ok_or_else(|| IngestError::Invalid {
            path: path.to_string(),
            reason: "the record of an entity is YAML with an `id` and a `type`".to_string(),
        })?;
        if self.reader.personal_data != PersonalDataCheck::Off {
            let findings = scan_personal_data(&text);
            let count = findings.len();
            if count > 0 {
                let path = path.to_string();
                report.personal_data.push(Flagged { path, findings });
            }
            if count > 0 && self.reader.personal_data == PersonalDataCheck::Block {
                let path = path.to_string();
                return Err(IngestError::PersonalData { path, count });
            }
        }
        let scope = self.extractor.scopes.scope(path, None);
        let scope = scope.ok_or_else(|| IngestError::NoScope {
            path: path.to_string(),
        })?;
        if removed_bytes > 0 {
            let path = path.to_string();
            report.cleaned.push(Cleaned {
                path,
                removed_bytes,
            });
        }
        Ok(EntityFile {
            path: path.to_string(),
            urn,
            entity_type: record.entity_type,
            name: record.name,
            aliases: record.aliases,
            text,
            acl_scope: scope.clone(),
        })
    }
}
