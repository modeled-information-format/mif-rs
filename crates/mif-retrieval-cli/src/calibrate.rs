//! `mif-retrieval eval calibrate`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use clap::Args;
use mif_retrieval_core::Instant;
use mif_retrieval_eval::{
    AllowList, Corpus, EvalError, GoldLock, LinkSample, PipelineIndex, Review, Split, read_reviews,
    sweep, write_file,
};
use mif_retrieval_store::Index;

use crate::eval::review_file;
use crate::run::{Scratch, models};

#[derive(Debug, Args)]
pub struct CalibrateArgs {
    /// The corpus: a folder, or a Git checkout when a commit is pinned.
    #[arg(long, env = "MIF_RETRIEVAL_GOLD_CORPUS")]
    corpus: PathBuf,
    /// The corpus's name in the allow-list and the lock.
    #[arg(long)]
    name: String,
    /// The embedding model, by its name in `models.toml`.
    #[arg(long, default_value = "all-MiniLM-L6-v2")]
    embedder: String,
    /// The file to write. One beside a `models.toml` goes with it, and the
    /// default goes with the built-in models.
    #[arg(long, default_value = "crates/mif-retrieval-models/calibration.json")]
    out: PathBuf,
    /// The folder holding `allow-list.toml`, `gold.lock`, and `reviews/`.
    #[arg(long, default_value = "eval")]
    eval_dir: PathBuf,
}

impl CalibrateArgs {
    pub fn run(self) -> Result<String, EvalError> {
        let lock = GoldLock::load(&self.eval_dir.join("gold.lock"))?;
        let locked = lock.corpus(&self.name)?;
        let allow_list = AllowList::load(&self.eval_dir.join("allow-list.toml"))?;
        let corpus = match &locked.commit {
            Some(commit) => Corpus::from_git(&self.corpus, commit)?,
            None => Corpus::from_dir(&self.corpus)?,
        };
        let reviews = read_reviews(&review_file(&self.eval_dir, &self.name))?;
        let accepted = reviews
            .iter()
            .filter(|r| !r.stale && r.verdict == Review::Accept)
            // The held-out questions are for measuring alone.
            .filter(|r| r.item.split == Split::Tuning);
        let links: BTreeSet<(String, String)> = accepted
            .flat_map(|r| &r.accepted_links)
            .map(|link| (link.mention.clone(), link.target.to_string()))
            .collect();

        let embedder = models(&self.embedder)?.load_embedder()?;
        let scratch = Scratch::new()?;
        let (file, folder) = (scratch.0.join("index.db"), scratch.0.join("corpus"));
        let rules = allow_list.rules(&self.name)?;
        PipelineIndex::build(
            &file,
            &folder,
            &corpus,
            rules,
            embedder.as_ref(),
            locked.now,
        )?;
        let entities = Index::open(&file)?.writer()?.entities()?;
        let mut samples = Vec::new();
        for (mention, target) in &links {
            for text in as_asked(mention) {
                let query = embedder.embed_query(&text)?;
                let all: Vec<(f32, &str)> = entities
                    .iter()
                    .map(|row| (cosine(&query, &row.vector), row.entity.urn.as_str()))
                    .collect();
                // The same mention when the index lacks its entity: whatever
                // is most similar then is wrong.
                let others = all.iter().filter(|(_, urn)| urn != target).copied();
                samples.extend(LinkSample::new(target, others.collect()));
                samples.extend(LinkSample::new(target, all));
            }
        }
        let model = &embedder.id().repository;
        let made = sweep(&samples, model, &Instant::now().to_string())?;
        let text =
            serde_json::to_string_pretty(&made).map_err(|e| EvalError::Config(e.to_string()))?;
        write_file(&self.out, format!("{text}\n").as_bytes())?;
        let right = samples.iter().filter(|s| s.correct).count();
        Ok(format!(
            "{} links, {} samples, {} entities; the most similar entity is right for {right}\n\
             tier 1: similarity {:.2}, margin {:.2}; tier 2: similarity {:.2}\nwritten to {}\n",
            links.len(),
            samples.len(),
            entities.len(),
            made.tier1_floor,
            made.tier1_margin,
            made.tier2_floor,
            self.out.display()
        ))
    }
}

/// How a person may write the name of an entity: as it is, and without the
/// label before a colon and the capitals.
fn as_asked(name: &str) -> BTreeSet<String> {
    let bare = name.split_once(": ").map_or(name, |(_, bare)| bare);
    [name.to_string(), bare.to_lowercase()].into()
}

/// The cosine of two vectors.
fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
    let lengths = (dot(a, a) * dot(b, b)).sqrt();
    if lengths > 0.0 {
        dot(a, b) / lengths
    } else {
        0.0
    }
}
