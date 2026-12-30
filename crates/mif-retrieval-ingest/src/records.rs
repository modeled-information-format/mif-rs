//! The records of entities that a bundle keeps in `.mif/entities/`.

use std::path::Path;

use mif_core::BundleFiles;
use mif_resolve::EntityRecord;
use mif_retrieval_store::EntityFile;

use crate::{
    BuildReport, Flagged, Indexer, IngestError, PersonalDataCheck, scan_personal_data,
    strip_invisible,
};

impl Indexer<'_> {
    /// The records of entities in the bundle at `root`, by path. The rules for
    /// documents hold for them too: what to leave out, who may see them, and
    /// what to do about personal data.
    pub(crate) fn records(&self, root: &Path, report: &mut BuildReport) -> Vec<EntityFile> {
        let mut records = Vec::new();
        for file in BundleFiles::entities_of(root).entities {
            let parts = file.strip_prefix(root).unwrap_or(&file).components();
            let parts = parts.map(|part| part.as_os_str().to_string_lossy());
            let path = parts.collect::<Vec<_>>().join("/");
            if self.ignore.is_match(&path) {
                continue;
            }
            match self.record(&file, &path, report) {
                Ok(record) => records.push(record),
                Err(error) => report.skip(&path, &error),
            }
        }
        records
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
        let text = strip_invisible(&mif_frontmatter::normalize_text(&text));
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
