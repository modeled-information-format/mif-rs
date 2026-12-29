//! The owner's review of a gold set (design, "Owner review").

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::EvalError;
use crate::gold::{EntityLink, GoldItem, Review, Split, Template, sort_items};

/// How many items a sample must hold.
pub const SAMPLE_SIZE: usize = 150;
/// The least share of the sample that must be accepted, in percent.
pub const ACCEPTED_PERCENT: usize = 90;
/// The largest share of a template's sample that may be rejected, in percent.
pub const REJECTED_PERCENT: usize = 20;

/// The owner's verdict on one item, kept apart from the gold set so that
/// regenerating the set does not lose it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewRecord {
    /// The item as it was reviewed. The verdict holds for this answer and this
    /// evidence only.
    pub item: GoldItem,
    /// The verdict on the item.
    pub verdict: Review,
    /// The entity links the owner accepts.
    pub accepted_links: Vec<EntityLink>,
    /// Why, when the owner said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Whether the generator no longer gives the item as it was reviewed. A
    /// stale verdict counts for nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stale: bool,
}

/// Whether `a` and `b` ask the same question with the same gold answer and
/// evidence.
fn same(a: &GoldItem, b: &GoldItem) -> bool {
    let bare = |item: &GoldItem| GoldItem {
        review: None,
        split: Split::Tuning,
        ..item.clone()
    };
    bare(a) == bare(b)
}

/// Marks each record stale unless `generated`, a set before any review is
/// applied to it, holds its item as it was reviewed. A record that is not
/// stale takes the split its item has now.
pub fn mark_stale(records: &mut [ReviewRecord], generated: &[GoldItem]) {
    for record in records {
        let now = generated.iter().find(|i| same(i, &record.item));
        record.stale = now.is_none();
        if let Some(item) = now {
            record.item.split = item.split;
        }
    }
}

/// One template's part of the reviewed sample.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// Items accepted.
    pub accepted: usize,
    /// Items rejected.
    pub rejected: usize,
    /// Items to be corrected.
    pub to_fix: usize,
}

impl Tally {
    /// Items reviewed.
    pub const fn reviewed(&self) -> usize {
        self.accepted + self.rejected + self.to_fix
    }

    /// Whether too many items were rejected, so that the template must be
    /// corrected and its sample reviewed again.
    pub const fn fails(&self) -> bool {
        self.rejected * 100 > self.reviewed() * REJECTED_PERCENT
    }
}

/// Where the review of a gold set stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewStatus {
    /// The sample by template.
    pub tallies: BTreeMap<Template, Tally>,
    /// Items whose verdict is stale. They are not in `tallies`.
    pub stale: Vec<String>,
}

impl ReviewStatus {
    /// The status of `records`.
    pub fn new(records: &[ReviewRecord]) -> Self {
        let mut status = Self::default();
        for record in records {
            if record.stale {
                status.stale.push(record.item.id.clone());
                continue;
            }
            let tally = status.tallies.entry(record.item.template).or_default();
            match record.verdict {
                Review::Accept => tally.accepted += 1,
                Review::Reject => tally.rejected += 1,
                Review::Fix => tally.to_fix += 1,
            }
        }
        status
    }

    /// The whole sample.
    pub fn total(&self) -> Tally {
        let mut total = Tally::default();
        for tally in self.tallies.values() {
            total.accepted += tally.accepted;
            total.rejected += tally.rejected;
            total.to_fix += tally.to_fix;
        }
        total
    }

    /// Why the set is not accepted; empty when it is.
    pub fn open(&self) -> Vec<String> {
        let total = self.total();
        let reviewed = total.reviewed();
        let mut open = Vec::new();
        if reviewed < SAMPLE_SIZE {
            open.push(format!("{reviewed} of {SAMPLE_SIZE} items reviewed"));
        }
        if total.accepted * 100 < reviewed * ACCEPTED_PERCENT {
            open.push(format!(
                "{} of {reviewed} accepted, below {ACCEPTED_PERCENT}%",
                total.accepted
            ));
        }
        for (template, tally) in self.tallies.iter().filter(|(_, t)| t.fails()) {
            open.push(format!(
                "{} {} of {} rejected, above {REJECTED_PERCENT}%: correct the template and review it again",
                tally.rejected,
                template.as_str(),
                tally.reviewed()
            ));
        }
        open
    }
}

/// Marks the reviewed `items`, removes the rejected ones, and puts back any
/// that were rejected before and no longer are.
pub fn apply_reviews(items: &mut Vec<GoldItem>, records: &[ReviewRecord]) {
    let current = || records.iter().filter(|r| !r.stale);
    for item in current().map(|r| &r.item) {
        if items.iter().all(|i| i.id != item.id) {
            items.push(item.clone());
        }
    }
    for item in items.iter_mut() {
        let record = current().find(|r| same(&r.item, item));
        item.review = record.map(|r| r.verdict);
    }
    items.retain(|i| i.review != Some(Review::Reject));
    sort_items(items);
}

/// Reads a review file; one that does not exist holds no records.
pub fn read_reviews(path: &Path) -> Result<Vec<ReviewRecord>, EvalError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(EvalError::Io {
                path: path.display().to_string(),
                source,
            });
        },
    };
    text.lines()
        .enumerate()
        .map(|(n, line)| {
            serde_json::from_str(line)
                .map_err(|e| EvalError::Config(format!("{}:{}: {e}", path.display(), n + 1)))
        })
        .collect()
}

/// The records as JSON Lines, by template and identifier.
pub fn reviews_to_jsonl(records: &[ReviewRecord]) -> Result<String, EvalError> {
    let mut records: Vec<&ReviewRecord> = records.iter().collect();
    records.sort_by(|a, b| (a.item.template, &a.item.id).cmp(&(b.item.template, &b.item.id)));
    let mut out = String::new();
    for record in records {
        let line = serde_json::to_string(record).map_err(|e| EvalError::Config(e.to_string()))?;
        out.push_str(&line);
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use mif_retrieval_core::Principal;

    use super::*;

    fn record(n: usize, template: Template, verdict: Review) -> ReviewRecord {
        ReviewRecord {
            item: item(n, template),
            verdict,
            accepted_links: Vec::new(),
            note: None,
            stale: false,
        }
    }

    fn item(n: usize, template: Template) -> GoldItem {
        GoldItem {
            id: format!("i{n}"),
            template,
            question_type: template.question_type(),
            question: "Which?".to_string(),
            answer: "That one".to_string(),
            hops: Vec::new(),
            path: Vec::new(),
            split_key: "uses".to_string(),
            entities: Vec::new(),
            abstain: false,
            as_of: None,
            principal: Principal::implicit_local(),
            split: Split::Tuning,
            review: None,
        }
    }

    /// `verdicts` as `(template, accepted, rejected)`, with every accepted
    /// item still in the set.
    fn status(verdicts: &[(Template, usize, usize)]) -> ReviewStatus {
        let tallies = verdicts.iter().map(|&(template, accepted, rejected)| {
            let tally = Tally {
                accepted,
                rejected,
                to_fix: 0,
            };
            (template, tally)
        });
        ReviewStatus {
            tallies: tallies.collect(),
            stale: Vec::new(),
        }
    }

    #[test]
    fn a_set_is_accepted_at_ninety_percent_of_a_full_sample() {
        let ok = status(&[(Template::Bridge, 60, 15), (Template::Negative, 75, 0)]);
        assert_eq!(ok.open(), Vec::<String>::new());
        let few = status(&[(Template::Bridge, 149, 0)]);
        assert_eq!(few.open(), ["149 of 150 items reviewed"]);
        let low = status(&[(Template::Bridge, 60, 15), (Template::Negative, 74, 1)]);
        assert_eq!(low.open(), ["134 of 150 accepted, below 90%"]);
    }

    #[test]
    fn a_template_fails_above_twenty_percent_rejected() {
        let one = status(&[(Template::Bridge, 11, 3), (Template::Negative, 136, 0)]);
        assert_eq!(one.open().len(), 1);
        assert!(one.open()[0].starts_with("3 bridge of 14 rejected"));
    }

    #[test]
    fn a_verdict_holds_only_for_the_answer_that_was_reviewed() {
        let mut records = [
            record(1, Template::Bridge, Review::Accept),
            record(2, Template::Bridge, Review::Reject),
            record(3, Template::Bridge, Review::Reject),
        ];
        // Item 1 has a new answer, item 2 is as it was, item 3 is gone.
        let mut items = vec![item(1, Template::Bridge), item(2, Template::Bridge)];
        items[0].answer = "Another".to_string();
        items[1].split = Split::HeldOut;
        mark_stale(&mut records, &items);
        let status = ReviewStatus::new(&records);
        assert_eq!(status.stale, ["i1", "i3"]);
        assert_eq!(records[1].item.split, Split::HeldOut);
        assert_eq!((status.total().accepted, status.total().rejected), (0, 1));
        apply_reviews(&mut items, &records);
        assert_eq!(items.len(), 1);
        assert_eq!(
            (items[0].answer.as_str(), items[0].review),
            ("Another", None)
        );
    }

    #[test]
    fn a_rejection_can_be_taken_back() {
        let mut items = vec![item(1, Template::Bridge), item(2, Template::Bridge)];
        let before = items.clone();
        let mut records = [record(1, Template::Bridge, Review::Reject)];
        apply_reviews(&mut items, &records);
        assert_eq!(items, before[1..]);
        records[0].verdict = Review::Accept;
        apply_reviews(&mut items, &records);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].review, Some(Review::Accept));
    }

    #[test]
    fn records_read_back_as_written() {
        let records = vec![
            record(2, Template::Negative, Review::Fix),
            record(1, Template::Bridge, Review::Accept),
        ];
        let file = std::env::temp_dir().join(format!("reviews-{}.jsonl", std::process::id()));
        std::fs::write(&file, reviews_to_jsonl(&records).unwrap()).unwrap();
        let read = read_reviews(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(read, [records[1].clone(), records[0].clone()]);
        assert_eq!(read_reviews(Path::new("/nowhere.jsonl")).unwrap(), []);
    }
}
