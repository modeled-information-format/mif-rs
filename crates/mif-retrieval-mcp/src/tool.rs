//! The tools, in the order they are listed.

use std::sync::Arc;

use rmcp::handler::server::common::{schema_for_output, schema_for_type};
use rmcp::model::{JsonObject, Tool as Listed, ToolAnnotations};

use crate::answer::Aged;
use crate::{args, claims, concept, concepts, gaps, impact, relations, search, view};

/// A tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Search,
    GetConcept,
    ReadConcepts,
    ListRelationships,
    ExpandNeighborhood,
    FindPath,
    ListDependents,
    CheckClaims,
    ListChanges,
    TraceImpact,
    FindGaps,
}

impl Tool {
    /// Every tool, as they are listed (Requirement 12.3).
    pub const ALL: [Self; 11] = [
        Self::Search,
        Self::GetConcept,
        Self::ReadConcepts,
        Self::ListRelationships,
        Self::ExpandNeighborhood,
        Self::FindPath,
        Self::ListDependents,
        Self::CheckClaims,
        Self::ListChanges,
        Self::TraceImpact,
        Self::FindGaps,
    ];

    /// The tool that a client calls `name`.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    /// What a client calls it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Search => "mif_retrieval_search",
            Self::GetConcept => "mif_retrieval_get_concept",
            Self::ReadConcepts => "mif_retrieval_read_concepts",
            Self::ListRelationships => "mif_retrieval_list_relationships",
            Self::ExpandNeighborhood => "mif_retrieval_expand_neighborhood",
            Self::FindPath => "mif_retrieval_find_path",
            Self::ListDependents => "mif_retrieval_list_dependents",
            Self::CheckClaims => "mif_retrieval_check_claims",
            Self::ListChanges => "mif_retrieval_list_changes",
            Self::TraceImpact => "mif_retrieval_trace_impact",
            Self::FindGaps => "mif_retrieval_find_gaps",
        }
    }

    const fn description(self) -> &'static str {
        match self {
            Self::Search => {
                "Find documents for a question, by words and by meaning, or the documents nearest \
                 in meaning to one (similar_to). Each result has its best passage. A superseded \
                 document is listed under the one that replaced it. A date in the question, or \
                 as_of, asks for what held then."
            },
            Self::GetConcept => {
                "Read one document whole, or one section of it: its text, how fresh it is, what \
                 replaces it, and how many relationships it has of each type; with include, also \
                 its citations, provenance, and entities. The identifier of an entity \
                 (urn:mif:entity:...) gives the document that defines it, or else its record. Text \
                 is never cut: a long one goes on at next_offset."
            },
            Self::ReadConcepts => {
                "Read several documents whole, one after the other, such as those behind an \
                 answer; with about, each with how it is related to that document. Text is never \
                 cut: what does not fit goes on at next_offset."
            },
            Self::ListRelationships => {
                "List the typed relationships of one document or several, those they declare and \
                 those declared to them. Compare several with combine, follow more hops with depth \
                 or one type per hop with path, or find the chain to a second document with \
                 path_to. The identifier of an entity lists the documents that lead to it."
            },
            Self::ExpandNeighborhood => {
                "The documents around one document, one or two hops out, with every relationship \
                 among them, nearest first."
            },
            Self::FindPath => {
                "How two documents are connected: the shortest paths between them, those through \
                 documents that hold before those through meetings and logs, each with the \
                 relationships that lead from one document to the next; with include_text, also \
                 the line that links each document to the next, and the lines anywhere that are \
                 about both documents, linked or not, conflicts first."
            },
            Self::ListDependents => {
                "The lines in other documents that rest on statements of one document that \
                 changed. Give the old lines; the answer says where they are repeated or built on."
            },
            Self::CheckClaims => {
                "Check a draft answer before giving it: whether the documents it cites state the \
                 figures and dates in each sentence. Withhold the sentences that are not \
                 supported. A number is read in digits, and in words from ten to ninety-nine, or \
                 below ten as a percentage. A sentence gets no verdict when it has no figure or \
                 date, or when other words of numbers, in it or in a document, may matter to it: \
                 its `supported` is null, and `without_verdict` counts such sentences. `unclear` \
                 lists the figures that could not be told: read the document for them."
            },
            Self::ListChanges => {
                "What changed between two dates: documents that were created, documents that were \
                 changed, documents that were replaced, and documents that stopped holding, oldest \
                 first, with how many of each kind and entity type. Narrow a long list with kinds \
                 and the filters."
            },
            Self::TraceImpact => {
                "What a change to one document touches: the lines in other documents that cite or \
                 name it, whole and in order of what matters, conflicts first (a risk, an \
                 exception, a departure), then possible conflicts in documents that do not link \
                 it, then what its dependents state about it. Beside the lines, the documents that \
                 relationships tie to it, in both directions, each with its type and metadata."
            },
            Self::FindGaps => {
                "What is missing among all the documents: a relationship that only one of two \
                 documents declares, a relationship to a document that is not there, and \
                 documents without a relationship that nearly all of their entity type have. The \
                 rules are learned from the documents and come with their numbers."
            },
        }
    }

    fn schema(self) -> Arc<JsonObject> {
        match self {
            Self::Search => schema_for_type::<args::Search>(),
            Self::GetConcept => schema_for_type::<args::GetConcept>(),
            Self::ReadConcepts => schema_for_type::<args::ReadConcepts>(),
            Self::ListRelationships => schema_for_type::<args::ListRelationships>(),
            Self::ExpandNeighborhood => schema_for_type::<args::ExpandNeighborhood>(),
            Self::FindPath => schema_for_type::<args::FindPath>(),
            Self::ListDependents => schema_for_type::<args::ListDependents>(),
            Self::CheckClaims => schema_for_type::<args::CheckClaims>(),
            Self::ListChanges => schema_for_type::<args::ListChanges>(),
            Self::TraceImpact => schema_for_type::<args::TraceImpact>(),
            Self::FindGaps => schema_for_type::<args::FindGaps>(),
        }
    }

    fn output(self) -> Arc<JsonObject> {
        match self {
            Self::Search => schema_for_output::<Aged<search::Output>>(),
            Self::GetConcept => schema_for_output::<Aged<concept::Output>>(),
            Self::ReadConcepts => schema_for_output::<Aged<concepts::Output>>(),
            Self::ListRelationships => schema_for_output::<Aged<relations::Relationships>>(),
            Self::ExpandNeighborhood => schema_for_output::<Aged<relations::Neighborhood>>(),
            Self::FindPath => schema_for_output::<Aged<relations::Paths>>(),
            Self::ListDependents => schema_for_output::<Aged<relations::Dependents>>(),
            Self::CheckClaims => schema_for_output::<Aged<claims::Checked>>(),
            Self::ListChanges => schema_for_output::<Aged<relations::Changes>>(),
            Self::TraceImpact => schema_for_output::<Aged<impact::Output>>(),
            Self::FindGaps => schema_for_output::<Aged<gaps::Output>>(),
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Search => "Search documents",
            Self::GetConcept => "Read a document",
            Self::ReadConcepts => "Read several documents",
            Self::ListRelationships => "List relationships",
            Self::ExpandNeighborhood => "Explore around a document",
            Self::FindPath => "Find how two documents are related",
            Self::ListDependents => "Find what rests on a document",
            Self::CheckClaims => "Check an answer's figures and dates",
            Self::ListChanges => "List what changed",
            Self::TraceImpact => "Trace what a document touches",
            Self::FindGaps => "Find what is missing",
        }
    }

    /// The tool as a client is told of it.
    pub fn listed(self) -> Listed {
        let annotations = ToolAnnotations::new()
            .read_only(true)
            .idempotent(true)
            .open_world(false);
        let listed = Listed::new(self.name(), self.description(), self.schema())
            .with_title(self.title())
            .with_raw_output_schema(self.output())
            .with_annotations(annotations);
        match self {
            Self::ExpandNeighborhood | Self::FindPath => listed.with_meta(view::of_tool()),
            _ => listed,
        }
    }
}
