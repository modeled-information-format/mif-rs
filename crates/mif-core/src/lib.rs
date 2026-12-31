//! Shared foundational types for the MIF (Modeled Information Format) ecosystem.
//!
//! `mif-core` provides the types shared across the ecosystem's other crates:
//! [`OntologyReference`], [`EntityReference`], [`EntityData`], and
//! [`ConceptType`], plus the concept-URN helpers ([`concept_urn`],
//! [`is_concept_urn`]) for the `urn:mif:<uuid>` id form MIF 1.4.0 requires. Field definitions are
//! taken directly from the canonical
//! MIF JSON Schema (`mif.schema.json`, `entity-reference.schema.json`,
//! draft 2020-12; see <https://mif-spec.dev/schema/>).
//!
//! [`Folders`] says where the tools keep a user's stores and models.
//!
//! [`BundleFiles`] finds the files of a bundle, and [`BundleFolders`] the bundles
//! that it declares in `linked_bundles` (MIF 1.6.0, §5.3.1). The crate
//! `mif-resolve` resolves identifiers in them.
//!
//! [`replace_file`] writes a file without losing the one that was there, and
//! [`can_create`] says whether one can be created.
//!
//! Validation of MIF documents against the schema itself lives in the
//! `mif-schema` crate.

mod bundle;
mod concept;
mod entity;
mod files;
mod folders;
mod namespace;
mod ontology;
mod relationship;
mod urn;

pub use bundle::{
    BUNDLE_CONFIG, BUNDLE_ENTITIES, BundleError, BundleFiles, BundleFolders, BundlePlace,
    DeclaredType, DeclaredTypes, LinkedBundle, LinkedBundleNote, LinkedBundleProblem, LinkedFolder,
    bundle_of, bundle_of_folder, bundle_root, config_root, config_root_of_folder,
    declared_relationship_types, is_reserved_file, is_uri, linked_bundles, relationship_token,
};
pub use concept::ConceptType;
pub use entity::{EntityData, EntityId, EntityReference, EntityType, KnownEntityType};
pub use files::{can_create, replace_file};
pub use folders::{
    FolderSettings, Folders, FoldersError, create_folder, distinct_files, set_folder_arguments,
    unused_earlier_store,
};
pub use namespace::{comparable_namespace, namespace_spellings};
pub use ontology::OntologyReference;
pub use relationship::{core_inverse, core_relationship_types};
pub use urn::{
    CONCEPT_URN_PREFIX, comparable_id, concept_urn, concept_uuid, id_spellings, is_concept_urn,
    mif_namespace,
};
