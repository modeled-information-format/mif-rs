//! What a source is, and how a resolver asks its sources.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::{Identifier, Note, Parsed, Reason, Reserved};

/// The kind of record found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Record {
    /// A concept.
    Concept,
    /// An entity's own record (§7.4).
    Entity,
    /// A concept that describes the entity (`entity.entity_id`, §7.6).
    ConceptOfEntity,
}

/// One record that a source holds under an identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// The name of the source.
    pub source: String,
    /// What it is.
    pub record: Record,
    /// The record's own identifier. For [`Record::ConceptOfEntity`] it is that
    /// of the concept.
    pub id: Identifier,
    /// Its place in the source: a file, or the path a store was given.
    pub place: Option<PathBuf>,
    /// The name or title that it states.
    pub name: Option<String>,
    /// The entity type that the record states, as written.
    pub entity_type: Option<String>,
    /// The ontology that the record names.
    pub ontology: Option<String>,
    /// Among the records of one source: the lowest is the answer, and two
    /// that are equally low are ambiguous.
    pub rank: usize,
}

/// Why a source could not be asked.
///
/// The kinds are few and say nothing of the identifier, because the trail shows
/// them to the caller: a message of the source's own could tell a record that
/// the caller may not see from one that is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SourceError {
    /// It is not read here: a linked bundle at a web address, outside the
    /// folder that may be read, or not a folder.
    #[error("it is not read")]
    NotRead,
    /// It is there and could not be read.
    #[error("it cannot be read")]
    Unreadable,
}

/// A place that holds records: a bundle's files, a store, an index.
///
/// A source answers for **one caller**. Where a caller may not see all, the
/// source is made for that caller, and holds nothing else: what is hidden
/// has the same answer as what is not there. That includes its errors: a source
/// that fails for one identifier and not for another tells the two apart.
pub trait Source {
    /// The name that the trail and the records give it.
    fn name(&self) -> &str;

    /// What the source holds under `id`, or nothing.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError`] if the source cannot be asked.
    fn find(&self, id: &Identifier) -> Result<Vec<Located>, SourceError>;

    /// What `id` was merged into, by a merge that was accepted. One step.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError`] if the source cannot be asked.
    fn merged_into(&self, _id: &Identifier) -> Result<Option<Identifier>, SourceError> {
        Ok(None)
    }
}

impl<S: Source + ?Sized> Source for &S {
    fn name(&self) -> &str {
        (**self).name()
    }

    fn find(&self, id: &Identifier) -> Result<Vec<Located>, SourceError> {
        (**self).find(id)
    }

    fn merged_into(&self, id: &Identifier) -> Result<Option<Identifier>, SourceError> {
        (**self).merged_into(id)
    }
}

/// How a source stands to the document that holds the reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The document's own bundle, or a store of it.
    Own,
    /// A bundle that the own bundle links to. Asked for concepts only.
    Linked,
}

/// A valid identifier that no rule says how to look up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// In a reserved sub-namespace.
    Reserved(Reserved),
    /// A URN of another namespace.
    OtherUrn,
    /// No URN.
    NotAUrn,
}

/// What an identifier came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// One record.
    Found(Located),
    /// Several, with nothing to choose by.
    Ambiguous(Vec<Located>),
    /// No source holds it.
    Unresolved,
    /// Valid, with no rule to look it up.
    NotDereferenceable(Kind),
    /// Begins `urn:mif:` and is no identifier.
    Malformed(Reason),
}

/// What one source said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// It holds this many records.
    Holds(usize),
    /// It holds none.
    HoldsNone,
    /// It was not asked, because it is a linked bundle and the identifier is
    /// an entity's.
    NotAskedForEntities,
    /// It could not be asked.
    Failed(SourceError),
}

/// One step of the trail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The source.
    pub source: String,
    /// What it said.
    pub told: Told,
}

/// The answer to one identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// The text, as it was given.
    pub asked: String,
    /// What it identifies, if it is an identifier.
    pub identifier: Option<Identifier>,
    /// What to say about its spelling.
    pub notes: Vec<Note>,
    /// The result.
    pub outcome: Outcome,
    /// Other records under the identifier, which rank below the answer.
    pub also_in: Vec<Located>,
    /// What the record was merged into, step by step. The outcome stays the
    /// record that was asked for.
    pub replaced_by: Vec<Identifier>,
    /// The merges lead back to one already passed.
    pub merge_cycle: bool,
    /// Each source, in order, and what it said.
    pub trail: Vec<Step>,
}

impl Resolution {
    /// The one record that was found.
    #[must_use]
    pub const fn found(&self) -> Option<&Located> {
        match &self.outcome {
            Outcome::Found(record) => Some(record),
            _ => None,
        }
    }
}

/// Sources in the order they are asked. The first that holds a record has
/// the answer; the others are still asked, to report what they hold.
#[derive(Default)]
pub struct Resolver<'a> {
    sources: Vec<(Role, Box<dyn Source + 'a>)>,
}

impl std::fmt::Debug for Resolver<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = self.sources.iter().map(|(role, s)| (role, s.name()));
        f.debug_list().entries(names).finish()
    }
}

impl<'a> Resolver<'a> {
    /// A resolver with no source.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The resolver with `source` after those it has.
    #[must_use]
    pub fn with(mut self, role: Role, source: impl Source + 'a) -> Self {
        self.sources.push((role, Box::new(source)));
        self
    }

    /// What `asked` comes to.
    #[must_use]
    pub fn resolve(&self, asked: &str) -> Resolution {
        let Parsed { identifier, notes } = Identifier::parse(asked);
        let mut answer = Resolution {
            asked: asked.to_owned(),
            identifier: identifier.clone().ok(),
            notes,
            outcome: Outcome::Unresolved,
            also_in: Vec::new(),
            replaced_by: Vec::new(),
            merge_cycle: false,
            trail: Vec::new(),
        };
        let id = match identifier {
            Ok(id) => id,
            Err(reason) => {
                answer.outcome = Outcome::Malformed(reason);
                return answer;
            },
        };
        let no_rule = match id {
            Identifier::Concept(_) | Identifier::Entity { .. } => None,
            Identifier::Reserved(space) => Some(Kind::Reserved(space)),
            Identifier::OtherUrn => Some(Kind::OtherUrn),
            Identifier::NotAUrn => Some(Kind::NotAUrn),
        };
        if let Some(kind) = no_rule {
            answer.outcome = Outcome::NotDereferenceable(kind);
            return answer;
        }
        self.look_up(&id, &mut answer);
        self.follow_merges(id, &mut answer);
        answer
    }

    fn look_up(&self, id: &Identifier, answer: &mut Resolution) {
        let entity = matches!(id, Identifier::Entity { .. });
        for (role, source) in &self.sources {
            let told = if entity && *role == Role::Linked {
                Told::NotAskedForEntities
            } else {
                take(source.find(id), answer)
            };
            answer.trail.push(Step {
                source: source.name().to_owned(),
                told,
            });
        }
    }

    fn follow_merges(&self, id: Identifier, answer: &mut Resolution) {
        let mut passed = BTreeSet::from([id.clone()]);
        let mut at = id;
        while let Some(next) = self.merged_into(&at) {
            if !passed.insert(next.clone()) {
                answer.merge_cycle = true;
                return;
            }
            answer.replaced_by.push(next.clone());
            at = next;
        }
    }

    /// The first merge that a source of the own bundle knows. A source that
    /// fails here has failed in `look_up` too, or knows of no merge.
    fn merged_into(&self, id: &Identifier) -> Option<Identifier> {
        self.sources
            .iter()
            .filter(|(role, _)| *role == Role::Own)
            .find_map(|(_, source)| source.merged_into(id).ok().flatten())
    }
}

/// Takes what one source holds, as the outcome if there is none yet and
/// otherwise as further places, and says what the source told.
fn take(held: Result<Vec<Located>, SourceError>, answer: &mut Resolution) -> Told {
    let mut held = match held {
        Ok(held) if held.is_empty() => return Told::HoldsNone,
        Ok(held) => held,
        Err(error) => return Told::Failed(error),
    };
    let told = Told::Holds(held.len());
    held.sort_by_key(|record| record.rank);
    if answer.outcome != Outcome::Unresolved {
        answer.also_in.append(&mut held);
        return told;
    }
    let best = held.first().map(|record| record.rank);
    let equal = held.partition_point(|record| Some(record.rank) == best);
    answer.also_in.extend(held.split_off(equal));
    if held.len() > 1 {
        answer.outcome = Outcome::Ambiguous(held);
    } else if let Some(only) = held.pop() {
        answer.outcome = Outcome::Found(only);
    }
    told
}
