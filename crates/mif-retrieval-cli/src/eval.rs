//! `mif-retrieval eval`.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use mif_retrieval_eval::{
    AllowList, Baseline, Corpus, EvalError, Generated, GoldItem, GoldLock, LockedCorpus, Review,
    ReviewRecord, ReviewStatus, Scored, Split, adoptions, adoptions_to_markdown, apply_reviews,
    generate, mark_stale, read_gold, read_reviews, reviews_to_jsonl, to_jsonl, write_file,
};

use crate::acceptance::AcceptanceArgs;
use crate::calibrate::CalibrateArgs;
use crate::run::{ColdArgs, RunArgs};

#[derive(Debug, Subcommand)]
pub enum EvalCommand {
    /// Generate a corpus's gold set from its typed edges.
    Generate(GenerateArgs),
    /// Record the owner's verdicts on gold items, and show whether the set is accepted.
    Review(ReviewArgs),
    /// Run the retrieval arms over a gold set, report, and check the baseline.
    Run(Box<RunArgs>),
    /// Set how sure entity linking must be, from the links the owner accepted.
    Calibrate(CalibrateArgs),
    /// Test for which questions the graph arms are better, over several runs.
    Adopt(AdoptArgs),
    /// Ask served indexes the held-out questions over MCP, and report for the owner.
    Acceptance(AcceptanceArgs),
    /// Answer one question from a written index, for `run` to time.
    #[command(hide = true)]
    Cold(ColdArgs),
}

#[derive(Debug, Args)]
pub struct GenerateArgs {
    /// The corpus: a folder, or a Git checkout when a commit is pinned.
    #[arg(long, env = "MIF_RETRIEVAL_GOLD_CORPUS")]
    corpus: PathBuf,
    /// The corpus's name in the allow-list and the lock; the folder's name by default.
    #[arg(long)]
    name: Option<String>,
    /// The commit to read; the one in the lock by default. It must be the locked one.
    #[arg(long)]
    commit: Option<String>,
    /// The folder holding `allow-list.toml`, `gold.lock`, and `gold/`.
    #[arg(long, default_value = "eval")]
    eval_dir: PathBuf,
}

impl EvalCommand {
    pub fn run(self) -> Result<String, EvalError> {
        match self {
            Self::Generate(args) => args.run(),
            Self::Review(args) => args.run(),
            Self::Run(args) => args.run(),
            Self::Calibrate(args) => args.run(),
            Self::Adopt(args) => args.run(),
            Self::Acceptance(args) => args.run(),
            Self::Cold(args) => args.run(),
        }
    }
}

impl GenerateArgs {
    fn run(self) -> Result<String, EvalError> {
        let name = self.name.clone().unwrap_or_else(|| {
            self.corpus
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        let lock = gold_lock(&self.eval_dir)?;
        let allow_list = AllowList::load(&self.eval_dir.join("allow-list.toml"))?;
        let locked = lock.corpus(&name)?;
        if let Some(commit) = &self.commit
            && Some(commit) != locked.commit.as_ref()
        {
            return Err(EvalError::Config(format!(
                "commit {commit} is not the one gold.lock pins for '{name}' ({})",
                locked.commit.as_deref().unwrap_or("none")
            )));
        }
        let corpus = if let Some(commit) = &locked.commit {
            Corpus::from_git(&self.corpus, commit)?
        } else {
            Corpus::from_dir(&self.corpus)?
        };
        let mut made = generate(&name, &corpus, allow_list.rules(&name)?, locked.now)?;
        let file = review_file(&self.eval_dir, &name);
        let mut reviews = read_reviews(&file)?;
        if !reviews.is_empty() {
            mark_stale(&mut reviews, &made.items);
            apply_reviews(&mut made.items, &reviews);
            write_file(&file, reviews_to_jsonl(&reviews)?.as_bytes())?;
        }
        let out = gold_file(&self.eval_dir, &name, locked);
        write_file(&out, to_jsonl(&made.items)?.as_bytes())?;
        Ok(summary(&corpus, &made, &out))
    }
}

#[derive(Debug, Args)]
pub struct AdoptArgs {
    /// What `eval run --scores` wrote, for each corpus.
    #[arg(required = true, value_name = "FILE")]
    scores: Vec<PathBuf>,
    /// The corpus on which a graph arm must not be worse.
    #[arg(long, default_value = "design-patterns-for-ai")]
    pinned: String,
    /// The folder holding `gold.lock` and `gold/`.
    #[arg(long, default_value = "eval")]
    eval_dir: PathBuf,
}

impl AdoptArgs {
    fn run(self) -> Result<String, EvalError> {
        let lock = gold_lock(&self.eval_dir)?;
        let mut corpora = Vec::new();
        for file in &self.scores {
            let scores = Baseline::read(file)?;
            let name = &scores.source.corpus;
            let items = read_gold(&gold_file(&self.eval_dir, name, lock.corpus(name)?))?;
            if items.iter().map(|item| &item.id).ne(&scores.items) {
                return Err(EvalError::Config(format!(
                    "'{}' is of other questions than the gold set has now",
                    file.display()
                )));
            }
            corpora.push(Scored { items, scores });
        }
        // Without it, the rule that nothing gets worse there would not be held to.
        if corpora
            .iter()
            .all(|c| c.scores.source.corpus != self.pinned)
        {
            return Err(EvalError::Config(format!(
                "none of the scores is of the pinned corpus '{}'",
                self.pinned
            )));
        }
        Ok(adoptions_to_markdown(&adoptions(&corpora, &self.pinned)))
    }
}

#[derive(Debug, Args)]
pub struct ReviewArgs {
    /// The corpus's name in the lock.
    #[arg(long)]
    name: String,
    /// Items that are good as generated, with their entity links.
    #[arg(long, num_args = 1.., value_name = "ID")]
    accept: Vec<String>,
    /// Items that are not usable; they leave the set.
    #[arg(long, num_args = 1.., value_name = "ID")]
    reject: Vec<String>,
    /// Items that are usable once corrected.
    #[arg(long, num_args = 1.., value_name = "ID")]
    fix: Vec<String>,
    /// An entity link that is wrong although its item is accepted.
    #[arg(long, num_args = 1.., value_name = "ID=MENTION")]
    reject_link: Vec<String>,
    /// A note kept with each verdict given now.
    #[arg(long)]
    note: Option<String>,
    /// The folder holding `gold.lock`, `gold/`, and `reviews/`.
    #[arg(long, default_value = "eval")]
    eval_dir: PathBuf,
}

impl ReviewArgs {
    fn run(self) -> Result<String, EvalError> {
        let lock = gold_lock(&self.eval_dir)?;
        let gold = gold_file(&self.eval_dir, &self.name, lock.corpus(&self.name)?);
        let mut items = read_gold(&gold)?;
        let file = review_file(&self.eval_dir, &self.name);
        let mut records = read_reviews(&file)?;
        // A rejected item has left the set, but its verdict can still change.
        let mut known = items.clone();
        known.extend(
            records
                .iter()
                .filter(|r| !r.stale && r.verdict == Review::Reject)
                .map(|r| r.item.clone()),
        );
        let given = self.verdicts(&known)?;
        if !given.is_empty() {
            records.retain(|r| given.iter().all(|g| g.item.id != r.item.id));
            records.extend(given);
            apply_reviews(&mut items, &records);
            write_file(&file, reviews_to_jsonl(&records)?.as_bytes())?;
            write_file(&gold, to_jsonl(&items)?.as_bytes())?;
        }
        Ok(review_summary(&ReviewStatus::new(&records)))
    }

    /// The verdicts given on the command line, one for each item.
    fn verdicts(&self, items: &[GoldItem]) -> Result<Vec<ReviewRecord>, EvalError> {
        let items: BTreeMap<&str, &GoldItem> = items.iter().map(|i| (i.id.as_str(), i)).collect();
        let mut wrong = Vec::new();
        for link in &self.reject_link {
            let pair = link.split_once('=').filter(|(id, mention)| {
                let item = items
                    .get(id)
                    .filter(|_| self.accept.iter().any(|a| a == id));
                item.is_some_and(|i| i.entities.iter().any(|e| e.mention == *mention))
            });
            wrong.push(pair.ok_or_else(|| {
                EvalError::Config(format!("'{link}' names no entity link of an accepted item"))
            })?);
        }
        let given = [
            (&self.accept, Review::Accept),
            (&self.reject, Review::Reject),
            (&self.fix, Review::Fix),
        ];
        let mut records: BTreeMap<&str, ReviewRecord> = BTreeMap::new();
        for (id, verdict) in given
            .iter()
            .flat_map(|(ids, v)| ids.iter().map(|id| (id, *v)))
        {
            let item = items
                .get(id.as_str())
                .ok_or_else(|| EvalError::Config(format!("the gold set has no item '{id}'")))?;
            let mut accepted_links = item.entities.clone();
            accepted_links.retain(|e| {
                verdict == Review::Accept && !wrong.contains(&(id.as_str(), e.mention.as_str()))
            });
            let record = ReviewRecord {
                item: GoldItem {
                    review: None,
                    ..(*item).clone()
                },
                verdict,
                accepted_links,
                note: self.note.clone(),
                stale: false,
            };
            if records.insert(id, record).is_some() {
                return Err(EvalError::Config(format!("'{id}' is given twice")));
            }
        }
        Ok(records.into_values().collect())
    }
}

/// The lock in `eval_dir`. An installed program does not have that folder, and a
/// project can have another one of that name, so this says where the data is.
pub fn gold_lock(eval_dir: &Path) -> Result<GoldLock, EvalError> {
    let file = eval_dir.join("gold.lock");
    if !file.is_file() {
        return Err(EvalError::Config(format!(
            "the folder '{}' with the data of the evaluation is not here: there is no file \
             '{}'. That data is in the repository of mif-rs, and not in the installed program: \
             run this command at the root of a clone, or name the folder with --eval-dir",
            eval_dir.display(),
            file.display()
        )));
    }
    GoldLock::load(&file)
}

/// The gold file of the corpus `name`.
pub fn gold_file(eval_dir: &Path, name: &str, locked: &LockedCorpus) -> PathBuf {
    let file = locked.commit.as_ref().map_or_else(
        || format!("{name}.jsonl"),
        |commit| format!("{name}-{}.jsonl", commit.get(..12).unwrap_or(commit)),
    );
    eval_dir.join("gold").join(file)
}

pub fn review_file(eval_dir: &Path, name: &str) -> PathBuf {
    eval_dir.join("reviews").join(format!("{name}.jsonl"))
}

fn review_summary(status: &ReviewStatus) -> String {
    let mut text = String::new();
    let _ = writeln!(
        text,
        "{:<12} {:>8} {:>8} {:>8} {:>6}",
        "template", "reviewed", "accepted", "rejected", "to fix"
    );
    let rows = status.tallies.iter().map(|(t, tally)| (t.as_str(), *tally));
    for (name, tally) in rows.chain([("all", status.total())]) {
        let _ = writeln!(
            text,
            "{name:<12} {:>8} {:>8} {:>8} {:>6}",
            tally.reviewed(),
            tally.accepted,
            tally.rejected,
            tally.to_fix
        );
    }
    for id in &status.stale {
        let _ = writeln!(
            text,
            "not counted: {id} is no longer generated as it was reviewed"
        );
    }
    let open = status.open();
    if open.is_empty() {
        text.push_str("\nThe set is accepted.\n");
    }
    for reason in open {
        let _ = writeln!(text, "\nNot accepted: {reason}.");
    }
    text
}

fn summary(corpus: &Corpus, made: &Generated, out: &Path) -> String {
    let mut text = format!(
        "{} documents, {} files skipped, {} items written to {}\n\n",
        corpus.docs().len(),
        corpus.skipped.len(),
        made.items.len(),
        out.display()
    );
    let mut held = BTreeMap::new();
    for item in made.items.iter().filter(|i| i.split == Split::HeldOut) {
        *held.entry(item.template).or_insert(0_usize) += 1;
    }
    let _ = writeln!(
        text,
        "{:<12} {:>10} {:>8} {:>8} {:>6} {:>8}",
        "template", "candidates", "by BM25", "over cap", "kept", "held out"
    );
    for (template, count) in &made.counts {
        let _ = writeln!(
            text,
            "{:<12} {:>10} {:>8} {:>8} {:>6} {:>8}",
            template.as_str(),
            count.candidates,
            count.answered_by_bm25,
            count.over_cap,
            count.kept,
            held.get(template).unwrap_or(&0)
        );
    }
    text
}
