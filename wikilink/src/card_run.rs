//! The link card's two commands around the check records (agent-manager WikiLinks callers FF-4).
//!
//! A run that checks folders or answers a batch keeps one record per folder up to date when `--records <folder>` is given:
//! the run is the event, nothing is polled. `card` reads those records back and prints the card as one JSON line.
//! The record format, its writer and the card view model are [`crate::check_record`], [`crate::record_writer`] and
//! [`crate::card_view`]; this module only connects them to a run.
//!
//! One record per page-id prefix: `<records>/<kind>.record` for the folders of a kind given without a name (counted
//! together, since their page ids do not tell them apart) and `<records>/<kind>-<name>.record` for a named one. A batch
//! belongs to the folder whose pages it rewrites.
//! - `propose` shows the first batch it just saved for the folder, or none.
//! - `validate` keeps the batch the folder had, unless it has been answered since.
//! - `approve`, `change`, `apply`, `restore` and `auto-apply` move on to the next unanswered batch of the same proposal run.
//! - A refused `approve` or `change` is written beside its batch.

use std::path::{Path, PathBuf};

use crate::card_view::{card_view, FolderState};
use crate::check_record::{read_check_record, BatchRecord, CheckRecord, CheckStatus};
use crate::migrate::{self, Batch, Event};
use crate::propose::Proposals;
use crate::record_writer::{write_check_record, Findings};
use crate::resolver::{json_str, Roots};
use crate::validate::Report;
use crate::{vault, Kind};

/// What a run was told about the records.
pub struct Keep<'a> {
    pub records: &'a Path,
    pub roots: &'a Roots,
    pub ledger: Option<&'a Path>,
    pub batches: Option<&'a Path>,
    /// Callers still on the old link code; `None` keeps what each record already says.
    pub old_callers: Option<Vec<String>>,
}

/// A time as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn time_utc(secs: u64) -> String {
    let day = secs % 86_400;
    format!("{}T{:02}:{:02}:{:02}Z", vault::date_utc(secs), day / 3600, day / 60 % 60, day % 60)
}

struct Folder {
    /// The card's name for it: `<kind>:<last part of the folder>`.
    name: String,
    /// What its page ids start with.
    prefix: String,
    /// Prefixes of named folders inside `prefix`, whose pages are theirs.
    others: Vec<String>,
    file: String,
    dirs: Vec<PathBuf>,
}

impl Folder {
    fn holds(&self, page: &str) -> bool {
        page.starts_with(&self.prefix) && !self.others.iter().any(|o| page.starts_with(o.as_str()))
    }
}

fn folders(roots: &Roots) -> Vec<Folder> {
    let mut out: Vec<Folder> = Vec::new();
    for &kind in Kind::ALL.iter() {
        let mine: Vec<_> = roots.entries().filter(|(k, _, _)| *k == kind).collect();
        for &(_, name, dir) in &mine {
            let file = if name.is_empty() { format!("{}.record", kind.prefix()) } else { format!("{}-{name}.record", kind.prefix()) };
            if let Some(f) = out.iter_mut().find(|f| f.file == file) {
                f.dirs.push(dir.to_path_buf());
                continue;
            }
            let prefix = if name.is_empty() { format!("{}/", kind.prefix()) } else { format!("{}/{name}/", kind.prefix()) };
            let others = if name.is_empty() {
                mine.iter().filter(|(_, n, _)| !n.is_empty()).map(|(_, n, _)| format!("{}/{n}/", kind.prefix())).collect()
            } else {
                Vec::new()
            };
            let last = if name.is_empty() { dir.file_name().and_then(|n| n.to_str()).unwrap_or("") } else { name };
            out.push(Folder { name: format!("{}:{last}", kind.prefix()), prefix, others, file, dirs: vec![dir.to_path_buf()] });
        }
    }
    out
}

fn record_path(records: &Path, f: &Folder) -> PathBuf {
    records.join(&f.file)
}

fn answered(events: &[Event], id: &str) -> bool {
    events.iter().any(|e| e.batch == id && matches!(e.event.as_str(), "approved" | "changed" | "applied" | "restored"))
}

fn batch_record(b: &Batch, f: &Folder, events: &[Event]) -> Option<BatchRecord> {
    let mine: Vec<_> = b.proposals.iter().filter(|p| f.holds(&p.page)).collect();
    if mine.is_empty() {
        return None;
    }
    let rows = |f: fn(&crate::propose::Proposal) -> &Option<String>| mine.iter().map(|p| f(p).clone().unwrap_or_default()).collect();
    Some(BatchRecord {
        batch_id: b.id.clone(),
        clean_count: migrate::clean_counts(events).get(&b.basis).copied().unwrap_or(0),
        before: rows(|p| &p.before),
        after: rows(|p| &p.after),
        refusal: None,
    })
}

/// The next unanswered batch for this folder among those proposed in the same run as `after`.
fn next_batch(batches: &Path, events: &[Event], after: &str, f: &Folder) -> Option<BatchRecord> {
    let at = events.iter().rev().find(|e| e.event == "proposed" && e.batch == after)?.at;
    events
        .iter()
        .filter(|e| e.event == "proposed" && e.at == at && !answered(events, &e.batch))
        .find_map(|e| batch_record(&migrate::load_batch(batches, &e.batch).ok()?, f, events))
}

fn save(keep: &Keep, f: &Folder, dir: &Path, at: &str, findings: &Findings, errors: &mut Vec<String>) {
    if let Err(e) = write_check_record(&f.name, dir, &record_path(keep.records, &f), at, findings) {
        errors.push(format!("{}: {e}", f.name));
    }
}

fn callers(keep: &Keep, prior: &CheckRecord) -> Vec<String> {
    keep.old_callers.clone().unwrap_or_else(|| prior.old_link_callers.clone())
}

fn events(keep: &Keep) -> Vec<Event> {
    keep.ledger.map(|l| migrate::read_events(l).0).unwrap_or_default()
}

/// The first folder or file under `f` that the run could not read, else the first of its folders that cannot be listed
/// now, else its first folder. The writer records an unreadable one as unchecked.
fn checked_dir(f: &Folder, unchecked: &[String]) -> PathBuf {
    let missed = unchecked.iter().map(PathBuf::from).find(|p| f.dirs.iter().any(|d| p.starts_with(d)));
    missed.or_else(|| f.dirs.iter().find(|d| std::fs::read_dir(d).is_err()).cloned()).unwrap_or_else(|| f.dirs[0].clone())
}

/// After `validate`: the counts of every folder.
pub fn after_validate(keep: &Keep, report: &Report, now: u64) -> Vec<String> {
    let events = events(keep);
    let mut errors = Vec::new();
    for f in folders(keep.roots) {
        let prior = read_check_record(&record_path(keep.records, &f));
        let count = |list: &[crate::validate::Finding]| list.iter().filter(|x| f.holds(&x.page)).count() as u32;
        let findings = Findings {
            unresolved: count(&report.unresolved),
            ambiguous: count(&report.ambiguous),
            dangling: count(&report.dangling),
            old_link_callers: callers(keep, &prior),
            batch: prior.batch.clone().filter(|b| !answered(&events, &b.batch_id)),
        };
        save(keep, &f, &checked_dir(&f, &report.unchecked), &time_utc(now), &findings, &mut errors);
    }
    errors
}

/// After `propose`: the counts of every folder and the batch just saved for it.
pub fn after_propose(keep: &Keep, found: &Proposals, saved: &[Batch], now: u64) -> Vec<String> {
    let events = events(keep);
    let mut errors = Vec::new();
    for f in folders(keep.roots) {
        let prior = read_check_record(&record_path(keep.records, &f));
        let count = |reasons: &[&str]| found.proposals.iter().filter(|p| f.holds(&p.page) && reasons.contains(&p.reason.as_str())).count() as u32;
        let findings = Findings {
            unresolved: count(&["unresolved"]),
            ambiguous: count(&["ambiguous"]),
            dangling: count(&["unknown-slug", "page-missing", "page-clash"]),
            old_link_callers: callers(keep, &prior),
            batch: saved.iter().find_map(|b| batch_record(b, &f, &events)),
        };
        save(keep, &f, &checked_dir(&f, &found.unchecked), &time_utc(now), &findings, &mut errors);
    }
    errors
}

/// After a command on saved batches. `refused` is the batch and the reason when `approve` or `change` was refused.
/// The counts and the time of the last check are not touched: no folder was checked.
pub fn after_batch(keep: &Keep, refused: Option<(&str, &str)>) -> Vec<String> {
    let events = events(keep);
    let mut errors = Vec::new();
    for f in folders(keep.roots) {
        let prior = read_check_record(&record_path(keep.records, &f));
        let (CheckStatus::Checked, Some(at), Some(held)) = (prior.status, prior.last_checked_at.clone(), prior.batch.clone()) else { continue };
        let batch = match refused {
            Some((id, why)) if held.batch_id == id => Some(BatchRecord { refusal: Some(why.replace(['\n', '\r'], " ")), ..held }),
            Some(_) => continue,
            None if answered(&events, &held.batch_id) => keep.batches.and_then(|b| next_batch(b, &events, &held.batch_id, &f)),
            None => continue,
        };
        let findings = Findings {
            unresolved: prior.unresolved,
            ambiguous: prior.ambiguous,
            dangling: prior.dangling,
            old_link_callers: callers(keep, &prior),
            batch,
        };
        save(keep, &f, &checked_dir(&f, &[]), &at, &findings, &mut errors);
    }
    errors
}

/// A check that could not run at all (the registry is missing or bad): no folder counts as checked.
pub fn not_checked(keep: &Keep) -> Vec<String> {
    let mut errors = Vec::new();
    for f in folders(keep.roots) {
        save(keep, &f, Path::new(""), "", &Findings::default(), &mut errors);
    }
    errors
}

/// The `detail` words of a failure answer (the last key of the object); the whole answer when it has none.
pub fn detail_of(answer: &str) -> String {
    match answer.split_once("\"detail\":\"").and_then(|(_, rest)| rest.strip_suffix("\"}")) {
        Some(d) => d.replace("\\\"", "\"").replace("\\\\", "\\"),
        None => answer.to_string(),
    }
}

/// `answer` (one JSON object) with the record errors added, so a failed write is never silent.
pub fn with_errors(mut answer: String, errors: &[String]) -> String {
    if !errors.is_empty() && answer.ends_with('}') {
        answer.pop();
        let list = errors.iter().map(|e| json_str(e)).collect::<Vec<_>>().join(",");
        answer.push_str(&format!(",\"record_errors\":[{list}]}}"));
    }
    answer
}

fn strings(list: &[String]) -> String {
    format!("[{}]", list.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(","))
}

/// The card for the records of these roots, as one JSON line.
pub fn card_json(records: &Path, roots: &Roots) -> String {
    let read: Vec<CheckRecord> = folders(roots)
        .iter()
        .map(|f| {
            let mut r = read_check_record(&record_path(records, f));
            if r.folder.is_empty() {
                r.folder = f.name.clone();
            }
            r
        })
        .collect();
    let view = card_view(&read);
    let rows: Vec<String> = view
        .folders
        .iter()
        .zip(&read)
        .map(|(row, record)| {
            let state = match &row.state {
                FolderState::Checked(c) => format!(
                    "\"state\":\"checked\",\"at\":{},\"unresolved\":{},\"ambiguous\":{},\"dangling\":{}",
                    json_str(record.last_checked_at.as_deref().unwrap_or("")),
                    c.unresolved,
                    c.ambiguous,
                    c.dangling
                ),
                FolderState::UncheckedSince(at) => format!("\"state\":\"unchecked\",\"since\":{}", json_str(at)),
                FolderState::NeverChecked => "\"state\":\"never\"".to_string(),
            };
            format!("{{\"folder\":{},{state},\"old_link_callers\":{}}}", json_str(&row.folder), row.old_link_callers)
        })
        .collect();
    let mut names: Vec<String> = read.iter().flat_map(|r| r.old_link_callers.iter().cloned()).collect();
    names.sort();
    names.dedup();
    let batch = match &view.batch {
        None => "null".to_string(),
        Some(b) => format!(
            "{{\"folder\":{},\"id\":{},\"clean_count\":{},\"before\":{},\"after\":{},\"refusal\":{}}}",
            json_str(&b.folder),
            json_str(&b.batch_id),
            b.clean_count,
            strings(&b.before),
            strings(&b.after),
            b.refusal.as_ref().map(|r| json_str(r)).unwrap_or_else(|| "null".to_string())
        ),
    };
    format!("{{\"ok\":true,\"folders\":[{}],\"callers\":{},\"batch\":{batch}}}", rows.join(","), strings(&names))
}
