//! Document identifiers, scopes, and principals.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::CoreError;

/// A document identifier: `urn:mif:<uuid>`, lowercased.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DocId(String);

impl DocId {
    /// Parses `urn:mif:<uuid>` (any case) or a bare hyphenated UUID, as the
    /// frontmatter `id` field holds it, into the lowercased URN.
    ///
    /// ```
    /// use mif_retrieval_core::DocId;
    ///
    /// let id = DocId::parse("URN:MIF:C3C3C3C3-0000-4000-8000-000000000003").unwrap();
    /// assert_eq!(id.as_str(), "urn:mif:c3c3c3c3-0000-4000-8000-000000000003");
    /// assert_eq!(DocId::parse("c3c3c3c3-0000-4000-8000-000000000003").unwrap(), id);
    /// assert!(DocId::parse("urn:mif:my-note").is_err());
    /// ```
    pub fn parse(raw: &str) -> Result<Self, CoreError> {
        let lower = raw.trim().to_ascii_lowercase();
        let urn = if lower.starts_with(mif_core::CONCEPT_URN_PREFIX) {
            lower
        } else {
            format!("{}{lower}", mif_core::CONCEPT_URN_PREFIX)
        };
        if mif_core::is_concept_urn(&urn) {
            Ok(Self(urn))
        } else {
            Err(CoreError::InvalidDocId(raw.to_string()))
        }
    }

    /// The identifier as `urn:mif:<uuid>`.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The UUID part of the identifier.
    pub fn uuid(&self) -> &str {
        &self.0[mif_core::CONCEPT_URN_PREFIX.len()..]
    }
}

impl fmt::Display for DocId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for DocId {
    type Err = CoreError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl TryFrom<String> for DocId {
    type Error = CoreError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::parse(&s)
    }
}

impl From<DocId> for String {
    fn from(id: DocId) -> Self {
        id.0
    }
}

/// An access scope, written `tenant/acl` (for example `local/_shared`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Scope {
    /// The tenant.
    pub tenant: String,
    /// The access-control list within the tenant.
    pub acl: String,
}

impl Scope {
    /// The default scope of documents under `_shared/`.
    pub fn local_shared() -> Self {
        Self {
            tenant: "local".into(),
            acl: "_shared".into(),
        }
    }

    /// The default scope of every other document.
    pub fn local_private() -> Self {
        Self {
            tenant: "local".into(),
            acl: "_local".into(),
        }
    }
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.tenant, self.acl)
    }
}

impl FromStr for Scope {
    type Err = CoreError;

    /// Parses `tenant/acl`; both parts must be non-empty and contain no `/`.
    ///
    /// ```
    /// use mif_retrieval_core::Scope;
    ///
    /// let s: Scope = "local/_shared".parse().unwrap();
    /// assert_eq!(s, Scope::local_shared());
    /// assert!("local".parse::<Scope>().is_err());
    /// assert!("a/b/c".parse::<Scope>().is_err());
    /// ```
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut parts = s.split('/');
        match (parts.next(), parts.next(), parts.next()) {
            (Some(tenant), Some(acl), None) if !tenant.is_empty() && !acl.is_empty() => Ok(Self {
                tenant: tenant.to_string(),
                acl: acl.to_string(),
            }),
            _ => Err(CoreError::InvalidScope(s.to_string())),
        }
    }
}

impl TryFrom<String> for Scope {
    type Error = CoreError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl From<Scope> for String {
    fn from(s: Scope) -> Self {
        s.to_string()
    }
}

/// Who a request acts for: a subject and the scopes it may read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Principal {
    /// The subject's identifier.
    pub subject: String,
    /// The scopes the subject may read.
    pub scopes: BTreeSet<Scope>,
}

impl Principal {
    /// The implicit local principal of the concept: subject `local`, holding
    /// `local/_local` and `local/_shared` (Requirement 11.3).
    pub fn implicit_local() -> Self {
        Self {
            subject: "local".into(),
            scopes: BTreeSet::from([Scope::local_private(), Scope::local_shared()]),
        }
    }

    /// Whether the principal may read `scope`.
    pub fn holds(&self, scope: &Scope) -> bool {
        self.scopes.contains(scope)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_id_round_trips_through_serde() {
        let id = DocId::parse("urn:mif:c3c3c3c3-0000-4000-8000-000000000003").unwrap();
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, "\"urn:mif:c3c3c3c3-0000-4000-8000-000000000003\"");
        assert_eq!(serde_json::from_str::<DocId>(&json).unwrap(), id);
        assert!(serde_json::from_str::<DocId>("\"urn:mif:nope\"").is_err());
        assert_eq!(id.uuid(), "c3c3c3c3-0000-4000-8000-000000000003");
    }

    #[test]
    fn doc_id_rejects_entity_urns_and_slugs() {
        assert!(DocId::parse("urn:mif:entity:person:x").is_err());
        assert!(DocId::parse("").is_err());
        assert!(DocId::parse("urn:mif:c3c3c3c3000040008000000000000003").is_err());
    }

    #[test]
    fn implicit_local_principal() {
        let p = Principal::implicit_local();
        assert!(p.holds(&Scope::local_private()));
        assert!(p.holds(&Scope::local_shared()));
        assert!(!p.holds(&"other/_shared".parse().unwrap()));
        assert_eq!(Scope::local_shared().to_string(), "local/_shared");
    }
}
