//! What `search` and `serve` need: an index, who asks, and the search models.

use std::path::PathBuf;

use clap::Args;
use mif_ontology::CalibrationConfig;
use mif_retrieval_core::{Principal, Scope};
use mif_retrieval_models::Embedder;
use mif_retrieval_pipeline::{Reranking, Routing};

use crate::options::Options;
use crate::settings::{CommandError, Config, Folders, RerankCandidates, bundle, must_be_indexed};

#[derive(Debug, Args)]
pub struct OpenArgs {
    /// The folder of the bundle. It may be left out when `--index` names the
    /// index.
    #[arg(required_unless_present = "index")]
    root: Option<PathBuf>,
    /// The index file [default: the one that `index` writes].
    #[arg(long, value_name = "FILE")]
    index: Option<PathBuf>,
    /// The configuration file [default:
    /// $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one].
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// The search models [default: the built-in ones].
    #[arg(long, value_name = "FILE")]
    models: Option<PathBuf>,
    /// Search as one who may read this scope, such as local/_shared. May be
    /// repeated [default: the configuration file's `principal.scopes`, or else
    /// local/_local and local/_shared].
    #[arg(long, value_name = "SCOPE")]
    scope: Vec<Scope>,
    /// Rerank this many of the best documents: 0, 10 or 20 [default: the
    /// configuration file's `rerank_candidates`, or else 0].
    #[arg(long, value_name = "COUNT")]
    rerank_candidates: Option<RerankCandidates>,
    /// The reranker, by its name in the search models [default: the
    /// configuration file's `reranker`, or else the one those select].
    #[arg(long, value_name = "NAME")]
    reranker: Option<String>,
    /// What each kind of question is searched for with [default: the
    /// configuration file's `routing`, or else the built-in one].
    #[arg(long, value_name = "FILE")]
    routing: Option<PathBuf>,
}

/// An index to search, and the models to do it with.
pub struct Opened {
    /// The index file.
    pub file: PathBuf,
    /// Who asks.
    pub who: Principal,
    /// The embedding model.
    pub embedder: Box<dyn Embedder>,
    /// The reranking, if any, or why it cannot be had.
    pub reranking: Result<Option<Reranking>, String>,
    /// What each kind of question is searched for with.
    pub routing: Routing,
    /// How alike a question must be to an entity to be about it.
    pub calibration: CalibrationConfig,
}

impl OpenArgs {
    /// The folders and the configuration file.
    pub fn configuration(&self, options: &Options) -> Result<(Folders, Config), CommandError> {
        options.configuration(self.config.as_deref())
    }

    /// Whether the folder of the bundle is named, and whether the index is.
    pub const fn names(&self) -> (bool, bool) {
        (self.root.is_some(), self.index.is_some())
    }

    /// The folder of the bundle, whole, when one is named.
    pub fn bundle(&self) -> Result<Option<PathBuf>, CommandError> {
        self.root.as_deref().map(bundle).transpose()
    }

    /// Finds the index and loads the models.
    pub fn open(self, folders: &Folders, config: &Config) -> Result<Opened, CommandError> {
        let file = config.named_or_of(self.index, folders, self.root.as_deref())?;
        must_be_indexed(&file)?;
        let who = config.principal.with(self.scope);
        let routing = config.routing(self.routing.as_ref())?;
        let mut models = config.search_models(self.models.as_ref())?;
        let candidates = self.rerank_candidates.unwrap_or(config.rerank_candidates).0;
        let reranker = self.reranker.as_ref().or(config.reranker.as_ref());
        if let Some(name) = reranker.filter(|_| candidates > 0) {
            models = models.with_reranker(name)?;
        }
        let embedder = models.load_embedder()?;
        let calibration =
            config.calibration(self.models.as_ref(), folders, &embedder.id().repository)?;
        let reranking = match candidates {
            0 => Ok(None),
            _ => models
                .load_reranker()
                .map(|reranker| Some(Reranking::new(reranker, candidates)))
                .map_err(|error| error.to_string()),
        };
        Ok(Opened {
            file,
            who,
            embedder,
            reranking,
            routing,
            calibration,
        })
    }
}
