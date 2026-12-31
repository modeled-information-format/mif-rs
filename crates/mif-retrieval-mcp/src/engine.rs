//! Answering a call.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant as Clock;

use mif_ontology::CalibrationConfig;
use mif_problem::ToProblem;
use mif_retrieval_core::{
    DocId, Event, EventId, IndexAge, Instant, Outcome, Principal, ProblemType, Stage, StageResult,
    StageTimes, milliseconds, relationship_token,
};
use mif_retrieval_graph::Graph;
use mif_retrieval_models::Embedder;
use mif_retrieval_pipeline::{Graphs, Reranking, Routing, Searcher};
use mif_retrieval_store::{DocRows, Index};
use serde_json::{Map, Value, json};

use crate::answer::Answer;
use crate::complete::Pace;
use crate::envelope::Name;
use crate::error::{not_reranked, rebuild};
use crate::namesakes::Namesakes;
use crate::tool::Tool;
use crate::updates::{UpdateState, Updates};
use crate::{Refusal, ToolError};

/// Writes an event to the log.
type Log = Box<dyn Fn(&Event) + Send + Sync>;

/// What a server needs.
pub struct Settings {
    /// The index file.
    pub file: PathBuf,
    /// Who asks.
    pub who: Principal,
    /// The model that the index was built with.
    pub embedder: Box<dyn Embedder>,
    /// The reranking, if any, or why it cannot be had; the answers then come
    /// without it.
    pub reranking: Result<Option<Reranking>, String>,
    /// What each kind of question is searched for with.
    pub routing: Routing,
    /// How alike a question must be to an entity to be about it.
    pub calibration: CalibrationConfig,
    /// When it is, for a run that is to be repeated; the clock says otherwise.
    pub now: Option<Instant>,
    /// What the answers say of the updates of the index.
    pub updates: Updates,
    /// Where events go.
    pub log: Log,
}

/// Answers the tools from an index.
pub struct Engine {
    pub(crate) settings: Settings,
    pub(crate) pace: Pace,
    /// Whether the index logs its changes.
    pub(crate) has_events: bool,
    /// The graphs that the searches before have made.
    pub(crate) graphs: Arc<Graphs>,
}

/// How a call is followed while it runs.
pub trait Watch {
    /// A stage begins.
    fn begins(&self, stage: Stage);
    /// Whether nobody waits for the answer any more.
    fn cancelled(&self) -> bool;
}

/// Nobody follows the call.
impl Watch for () {
    fn begins(&self, _: Stage) {}
    fn cancelled(&self) -> bool {
        false
    }
}

/// The work on one call.
pub struct Work<'w> {
    watch: &'w dyn Watch,
    /// The index, as it was when the call came.
    pub index: Index,
    /// How old it is.
    pub age: Option<IndexAge>,
    /// How it is kept up to date.
    pub update: Option<UpdateState>,
    /// How long each stage took.
    pub stages: StageTimes,
    /// Whether the answer is without the reranker that it should have.
    pub not_reranked: bool,
    /// Whether the answer says that the documents do not answer the question.
    pub abstained: bool,
    /// The names of the call that other documents have in their titles too.
    namesakes: Vec<Namesakes>,
    /// The stage that failed.
    failed: Option<Stage>,
}

impl Work<'_> {
    /// The document of `graph` that `name` names, as [`resolve`] finds it. The
    /// answer then lists the others that the name can mean.
    pub fn resolve(&mut self, graph: &Graph, name: &str) -> Result<DocId, ToolError> {
        let id = resolve(graph, name)?;
        let namesakes = Namesakes::of(graph, name, &id);
        let new = namesakes.filter(|new| !self.namesakes.iter().any(|held| held.is_of(new)));
        self.namesakes.extend(new);
        Ok(id)
    }

    /// The names that were resolved and that other documents have in their
    /// titles too.
    pub fn namesakes(&self) -> &[Namesakes] {
        &self.namesakes
    }

    /// Tells who follows the call that `stage` begins, and fails when they
    /// have left.
    pub fn begins(&self, stage: Stage) -> Result<(), ToolError> {
        if self.watch.cancelled() {
            return Err(ToolError::Cancelled);
        }
        self.watch.begins(stage);
        Ok(())
    }

    /// Runs `work` as a part of `stage`.
    pub fn step<T, E: Into<ToolError>>(
        &mut self,
        stage: Stage,
        work: impl FnOnce(&Index) -> Result<T, E>,
    ) -> Result<T, ToolError> {
        self.begins(stage)?;
        let Self { index, stages, .. } = self;
        let done = stages.time(stage, || work(index));
        done.map_err(|error| {
            self.failed = Some(stage);
            error.into()
        })
    }
}

impl Engine {
    /// An engine for the index that `settings` names.
    ///
    /// # Errors
    ///
    /// Fails when the index cannot be read or was built with another model.
    pub fn new(settings: Settings) -> Result<Self, ToolError> {
        let index = Index::open_read_only(&settings.file)?;
        Searcher::new(&index, settings.embedder.as_ref())?;
        let has_events = index.change_log()?.is_some();
        Ok(Self {
            settings,
            pace: Pace::new(),
            has_events,
            graphs: Arc::default(),
        })
    }

    /// The index, as it is now.
    pub(crate) fn index(&self) -> Result<Index, ToolError> {
        Ok(Index::open_read_only(&self.settings.file)?)
    }

    /// When it is.
    pub(crate) fn now(&self) -> Instant {
        self.settings.now.unwrap_or_else(Instant::now)
    }

    /// When the index was built.
    pub(crate) fn version(&self) -> Option<Instant> {
        self.index().ok()?.index_meta().ok()?.built_at
    }

    pub(crate) fn log(&self, event: &Event) {
        (self.settings.log)(event);
    }

    /// Answers a call of the tool that clients call `tool`, and logs it.
    ///
    /// # Errors
    ///
    /// Returns the problem to show to the client.
    pub fn call(
        &self,
        tool: &str,
        arguments: Map<String, Value>,
        watch: &dyn Watch,
    ) -> Result<Value, Refusal> {
        let Some(tool) = Tool::named(tool) else {
            let error = ToolError::Argument(format!("there is no tool '{tool}'"));
            return self.logged("unknown", watch, |_| Err(error));
        };
        let answer = self.logged(tool.name(), watch, |work| {
            let (age, update) = (work.age, work.update);
            let answer = self.run(tool, arguments, work)?;
            let answer = answer.with_namesakes(&work.namesakes)?.aged(age, update)?;
            Ok((answer.body, answer.results))
        });
        answer.map(Value::Object)
    }

    /// Does `run` for the request `name`, which gives an answer and its number
    /// of results, and logs it. A panic, whose place the log has, fails this
    /// request alone.
    pub(crate) fn logged<T>(
        &self,
        name: &'static str,
        watch: &dyn Watch,
        run: impl FnOnce(&mut Work<'_>) -> Result<(T, usize), ToolError>,
    ) -> Result<T, Refusal> {
        let request_id = EventId::new();
        let started = Clock::now();
        let mut report = Report::default();
        let guarded = AssertUnwindSafe(|| self.reported(watch, &mut report, run));
        let answer = catch_unwind(guarded).unwrap_or(Err(ToolError::Internal));
        let results = answer.as_ref().map_or(0, |(_, results)| *results);
        let answer = answer.map_err(|error| refusal(&error, &report));
        let mut stages = Vec::new();
        if report.not_reranked {
            let problem = ProblemType::from(&not_reranked());
            stages.push((Stage::Rerank, StageResult::Fallback, problem));
        }
        let outcome = if let Err(refusal) = &answer {
            let problem = ProblemType::from(refusal.problem.as_ref());
            let failed = refusal.stage;
            stages.extend(failed.map(|stage| (stage, StageResult::Failed, problem.clone())));
            Outcome::Failed(problem)
        } else if report.abstained {
            Outcome::Abstained
        } else {
            Outcome::Ok
        };
        for (stage, result, problem_type) in stages {
            self.log(&Event::Stage {
                request_id,
                stage,
                result,
                problem_type,
            });
        }
        self.log(&Event::Request {
            request_id,
            tool: name,
            outcome,
            duration_ms: milliseconds(started.elapsed()),
            stages: report.stages,
            results,
            index_version: report.index_version,
        });
        answer.map(|(answer, _)| answer)
    }

    /// Does `run` without a line in the log, unless it panics.
    pub(crate) fn unlogged<T>(
        &self,
        run: impl FnOnce(&mut Work<'_>) -> Result<T, ToolError>,
    ) -> Result<T, ToolError> {
        let mut report = Report::default();
        let guarded =
            AssertUnwindSafe(|| self.reported(&(), &mut report, |work| Ok((run(work)?, 0))));
        let answer = catch_unwind(guarded).unwrap_or(Err(ToolError::Internal));
        answer.map(|(answer, _)| answer)
    }

    fn reported<T>(
        &self,
        watch: &dyn Watch,
        report: &mut Report,
        run: impl FnOnce(&mut Work<'_>) -> Result<(T, usize), ToolError>,
    ) -> Result<(T, usize), ToolError> {
        // Before the index is opened: an update that ends after that is not in the answer.
        report.update = self.settings.updates.state();
        let index = self.index()?;
        // An update that ends during the call must not be in half of the answer.
        index.hold_build()?;
        report.index_version = index.index_meta()?.built_at;
        let now = self.now();
        let age = report.index_version.map(|built| IndexAge::at(built, now));
        let mut work = Work {
            watch,
            index,
            age,
            update: report.update,
            stages: StageTimes::default(),
            not_reranked: false,
            abstained: false,
            namesakes: Vec::new(),
            failed: None,
        };
        let answer = run(&mut work);
        report.stages = work.stages;
        report.not_reranked = work.not_reranked;
        report.abstained = work.abstained;
        report.failed = work.failed;
        report.namesakes = work.namesakes;
        answer
    }

    fn run(
        &self,
        tool: Tool,
        arguments: Map<String, Value>,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let now = self.now();
        match tool {
            Tool::Search => self.search(arguments, now, work),
            Tool::GetConcept => self.concept(arguments, now, work),
            Tool::ReadConcepts => self.concepts(arguments, now, work),
            Tool::ListRelationships => self.relationships(arguments, now, work),
            Tool::ExpandNeighborhood => self.neighborhood(arguments, now, work),
            Tool::FindPath => self.paths(arguments, now, work),
            Tool::ListDependents => self.dependents(arguments, now, work),
            Tool::CheckClaims => self.claims(arguments, work),
            Tool::ListChanges => self.changes(arguments, now, work),
            Tool::TraceImpact => self.impact(arguments, now, work),
            Tool::FindGaps => self.gaps(arguments, now, work),
        }
    }

    /// The graph at `at`.
    pub(crate) fn graph(&self, work: &mut Work<'_>, at: Instant) -> Result<Graph, ToolError> {
        let who = &self.settings.who;
        work.step(Stage::Graph, |index| Graph::load(index, who, at))
    }

    /// All that the index holds of the document `id`, but for its edges.
    pub(crate) fn rows(
        &self,
        work: &mut Work<'_>,
        id: &DocId,
    ) -> Result<Option<DocRows>, ToolError> {
        let who = &self.settings.who;
        work.step(Stage::Assemble, |index| index.rows(id, who))
    }
}

/// What the log says of a call.
#[derive(Default)]
struct Report {
    stages: StageTimes,
    not_reranked: bool,
    abstained: bool,
    failed: Option<Stage>,
    namesakes: Vec<Namesakes>,
    index_version: Option<Instant>,
    update: Option<UpdateState>,
}

fn refusal(error: &ToolError, report: &Report) -> Refusal {
    let names = |list: &[String]| -> Vec<Name> { list.iter().map(|n| Name(n.clone())).collect() };
    let mut untrusted = match error {
        ToolError::UnknownType { known, .. } => Some(json!({"types": names(known)})),
        ToolError::NoSection { headings, .. } => Some(json!({"headings": names(headings)})),
        ToolError::SeveralRecords { paths, .. } => Some(json!({"paths": names(paths)})),
        _ => None,
    };
    // What went wrong with one document may not with the one that was meant.
    if !report.namesakes.is_empty() {
        let all = untrusted.get_or_insert_with(|| json!({}));
        all["also_named"] = json!(report.namesakes);
    }
    let stage = match error {
        ToolError::Pipeline(error) => Some(error.stage()),
        // A query that cannot be answered is no failure of a stage.
        ToolError::Graph(error) if !matches!(error, mif_retrieval_graph::GraphError::Store(_)) => {
            None
        },
        _ => report.failed,
    };
    let mut problem = error.to_problem();
    let no_document = matches!(
        error,
        ToolError::NoConcept(_) | ToolError::Graph(mif_retrieval_graph::GraphError::NoDocument(_))
    );
    if let Some(built_at) = report.index_version.filter(|_| no_document) {
        problem = problem.with_suggested_fix(rebuild(built_at, report.update));
    }
    Refusal {
        problem: Box::new(problem),
        untrusted,
        update: report.update,
        stage,
        ambiguous: matches!(error, ToolError::Ambiguous { .. }),
    }
}

/// The document of `graph` that `name` names: its identifier, that of the
/// entity that it defines, its path, or its whole title.
pub fn resolve(graph: &Graph, name: &str) -> Result<DocId, ToolError> {
    let name = name.trim();
    let bare = name.parse::<DocId>();
    let id = bare.ok().filter(|id| graph.doc(id).is_some());
    if let Some(id) = id.or_else(|| graph.described(name)) {
        return Ok(id);
    }
    if graph.entity(name).is_some() {
        return Err(ToolError::OnlyRecord(name.to_string()));
    }
    let paths = graph.several(name);
    if !paths.is_empty() {
        let urn = name.to_string();
        return Err(ToolError::SeveralRecords { urn, paths });
    }
    let path = name.trim_start_matches('/');
    let at_path = graph.docs().find(|doc| {
        let source = doc.source.as_str();
        source == path || source.strip_suffix(".md") == Some(path)
    });
    if let Some(doc) = at_path {
        return Ok(doc.id.clone());
    }
    let title = name.to_lowercase();
    let titled = graph
        .docs()
        .filter(|doc| doc.name().trim().to_lowercase() == title);
    let mut ids: Vec<DocId> = titled.map(|doc| doc.id.clone()).collect();
    match ids.len() {
        0 => Err(ToolError::NoConcept(name.to_string())),
        1 => Ok(ids.remove(0)),
        _ => Err(ToolError::Ambiguous {
            title: name.to_string(),
            ids,
        }),
    }
}

/// Fails unless every one of `types` is a relationship type in use.
pub fn known_types<'t>(
    graph: &Graph,
    types: impl IntoIterator<Item = &'t String>,
) -> Result<(), ToolError> {
    let known = graph.types();
    let unknown = types
        .into_iter()
        .find(|edge_type| !known.contains(relationship_token(edge_type).as_str()));
    unknown.map_or(Ok(()), |edge_type| {
        Err(ToolError::UnknownType {
            edge_type: edge_type.clone(),
            known: known.iter().map(ToString::to_string).collect(),
        })
    })
}
