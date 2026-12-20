//! Migration batches: the proposals that have a slug are grouped by why that slug was chosen (the `basis`), each group is saved as a batch, and a
//! person (or, after three clean batches of that basis, the system) approves it before it is applied. Every step is one line in an append-only
//! ledger. Applying saves a copy of each page first (the original and the rewritten text) and restore puts the original back. Nothing here runs by
//! itself: a caller runs the commands. Nothing touches a page except `apply` and `restore`, which only touch the lines a batch names.
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::propose::{replacement_for, Proposal, Proposals};
use crate::resolver::{json_str, page_path, Roots};

/// Three clean batches of one basis, then that basis applies by itself (the owner's dry-run rule of 2026-12-07).
pub const CLEAN_BATCHES_FOR_AUTO: u32 = 3;

/// The proposals of one basis that have a slug.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub id: String,
    pub basis: String,
    pub proposals: Vec<Proposal>,
}

/// One ledger line: `at`, `event` (`proposed`, `approved`, `changed`, `applied`, `restored`), the batch, its basis and a detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: u64,
    pub event: String,
    pub batch: String,
    pub basis: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MigrateError {
    BatchMissing(String),
    BatchUnreadable(String),
    NotApproved { batch: String, basis: String },
    AlreadyApplied(String),
    NotApplied(String),
    CopyFailed(String),
    WriteFailed(String),
    LedgerFailed(String),
}

impl MigrateError {
    pub fn code(&self) -> &'static str {
        match self {
            MigrateError::BatchMissing(_) => "batch-missing",
            MigrateError::BatchUnreadable(_) => "batch-unreadable",
            MigrateError::NotApproved { .. } => "not-approved",
            MigrateError::AlreadyApplied(_) => "already-applied",
            MigrateError::NotApplied(_) => "not-applied",
            MigrateError::CopyFailed(_) => "copy-failed",
            MigrateError::WriteFailed(_) => "write-failed",
            MigrateError::LedgerFailed(_) => "ledger-failed",
        }
    }

    /// 2 for a wrong request (no such batch, not approved, wrong state); 1 when a file could not be read or written.
    pub fn exit_code(&self) -> i32 {
        match self {
            MigrateError::BatchMissing(_) | MigrateError::NotApproved { .. } | MigrateError::AlreadyApplied(_) | MigrateError::NotApplied(_) => 2,
            _ => 1,
        }
    }

    pub fn detail(&self) -> String {
        match self {
            MigrateError::NotApproved { batch, basis } => format!("batch {batch} ({basis}) is not approved and its basis has not had {CLEAN_BATCHES_FOR_AUTO} clean batches"),
            MigrateError::BatchMissing(s) | MigrateError::BatchUnreadable(s) | MigrateError::AlreadyApplied(s) | MigrateError::NotApplied(s) | MigrateError::CopyFailed(s) | MigrateError::WriteFailed(s) | MigrateError::LedgerFailed(s) => s.clone(),
        }
    }

    pub fn to_json(&self) -> String {
        format!("{{\"ok\":false,\"error\":{},\"detail\":{}}}", json_str(self.code()), json_str(&self.detail()))
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

// ---- the ledger ----

pub fn append_event(ledger: &Path, e: &Event) -> Result<(), MigrateError> {
    let line = format!("{}\t{}\t{}\t{}\t{}\n", e.at, esc(&e.event), esc(&e.batch), esc(&e.basis), esc(&e.detail));
    let mut f = fs::OpenOptions::new().create(true).append(true).open(ledger).map_err(|x| MigrateError::LedgerFailed(format!("{}: {}", ledger.display(), x)))?;
    f.write_all(line.as_bytes()).map_err(|x| MigrateError::LedgerFailed(format!("{}: {}", ledger.display(), x)))
}

/// Every event in the ledger, in order. A missing ledger is an empty one; a line that is not five tab-separated parts is skipped and counted in the second value.
pub fn read_events(ledger: &Path) -> (Vec<Event>, usize) {
    let text = fs::read_to_string(ledger).unwrap_or_default();
    let mut events = Vec::new();
    let mut bad = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let p: Vec<&str> = line.split('\t').collect();
        match (p.as_slice(), p.first().and_then(|a| a.parse::<u64>().ok())) {
            ([_, ev, b, ba, d], Some(at)) => events.push(Event { at, event: unesc(ev), batch: unesc(b), basis: unesc(ba), detail: unesc(d) }),
            _ => bad += 1,
        }
    }
    (events, bad)
}

/// Clean batches in a row per basis: each `approved` adds one, a `changed` sets that basis back to zero.
pub fn clean_counts(events: &[Event]) -> BTreeMap<String, u32> {
    let mut m: BTreeMap<String, u32> = BTreeMap::new();
    for e in events {
        match e.event.as_str() {
            "approved" => *m.entry(e.basis.clone()).or_insert(0) += 1,
            "changed" => {
                m.insert(e.basis.clone(), 0);
            }
            _ => {}
        }
    }
    m
}

fn last_state(events: &[Event], batch: &str) -> Option<String> {
    events.iter().rev().find(|e| e.batch == batch && matches!(e.event.as_str(), "approved" | "changed" | "applied" | "restored")).map(|e| e.event.clone())
}

// ---- batches ----

/// One batch per basis among the proposals that have a slug, ids `b<N>` continuing from the ledger. The rest need a person and are returned apart.
pub fn make_batches(p: &Proposals, events: &[Event]) -> (Vec<Batch>, Vec<Proposal>) {
    let used = events.iter().filter(|e| e.event == "proposed").count();
    let mut by: BTreeMap<String, Vec<Proposal>> = BTreeMap::new();
    let mut rest = Vec::new();
    for pr in &p.proposals {
        if pr.proposed.is_some() && pr.before.is_some() {
            by.entry(pr.basis.clone()).or_default().push(pr.clone());
        } else {
            rest.push(pr.clone());
        }
    }
    let batches = by.into_iter().enumerate().map(|(i, (basis, proposals))| Batch { id: format!("b{}", used + i + 1), basis, proposals }).collect();
    (batches, rest)
}

fn batch_file(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.batch"))
}

pub fn save_batch(folder: &Path, b: &Batch) -> Result<(), MigrateError> {
    fs::create_dir_all(folder).map_err(|e| MigrateError::BatchUnreadable(format!("{}: {}", folder.display(), e)))?;
    let mut text = format!("B\t{}\t{}\n", esc(&b.id), esc(&b.basis));
    for p in &b.proposals {
        text.push_str(&format!("P\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", esc(&p.page), p.line, esc(&p.link), esc(&p.reason), esc(p.proposed.as_deref().unwrap_or("")), esc(p.before.as_deref().unwrap_or("")), esc(p.after.as_deref().unwrap_or(""))));
    }
    let file = batch_file(folder, &b.id);
    fs::write(&file, text).map_err(|e| MigrateError::BatchUnreadable(format!("{}: {}", file.display(), e)))
}

pub fn load_batch(folder: &Path, id: &str) -> Result<Batch, MigrateError> {
    if id.is_empty() || id.contains('/') || id.contains("..") {
        return Err(MigrateError::BatchMissing(format!("{id}: not a batch id")));
    }
    let file = batch_file(folder, id);
    let text = fs::read_to_string(&file).map_err(|_| MigrateError::BatchMissing(format!("no batch {id} in {}", folder.display())))?;
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap_or("").split('\t').collect();
    let (bid, basis) = match head.as_slice() {
        ["B", i, b] => (unesc(i), unesc(b)),
        _ => return Err(MigrateError::BatchUnreadable(format!("{}: no batch header", file.display()))),
    };
    let mut proposals = Vec::new();
    for (n, line) in lines.enumerate() {
        let p: Vec<&str> = line.split('\t').collect();
        match p.as_slice() {
            ["P", page, ln, link, reason, proposed, before, after] => {
                let line_no = ln.parse::<usize>().map_err(|_| MigrateError::BatchUnreadable(format!("{}: line {}: bad line number", file.display(), n + 2)))?;
                proposals.push(Proposal {
                    page: unesc(page),
                    line: line_no,
                    link: unesc(link),
                    reason: unesc(reason),
                    proposed: Some(unesc(proposed)),
                    basis: basis.clone(),
                    alternatives: Vec::new(),
                    before: Some(unesc(before)),
                    after: Some(unesc(after)),
                });
            }
            _ => return Err(MigrateError::BatchUnreadable(format!("{}: line {}: not a proposal record", file.display(), n + 2))),
        }
    }
    Ok(Batch { id: bid, basis, proposals })
}

impl Batch {
    /// The card: counts and every row as before and after.
    pub fn to_json(&self) -> String {
        let rows: Vec<String> = self
            .proposals
            .iter()
            .map(|p| format!("{{\"page\":{},\"line\":{},\"link\":{},\"proposed\":{},\"before\":{},\"after\":{}}}", json_str(&p.page), p.line, json_str(&p.link), json_str(p.proposed.as_deref().unwrap_or("")), json_str(p.before.as_deref().unwrap_or("")), json_str(p.after.as_deref().unwrap_or(""))))
            .collect();
        format!("{{\"id\":{},\"basis\":{},\"links\":{},\"rows\":[{}]}}", json_str(&self.id), json_str(&self.basis), self.proposals.len(), rows.join(","))
    }
}

// ---- apply and restore ----

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub links: usize,
    pub pages: usize,
    /// Lines that no longer read as the batch saw them: (page, line). Nothing was written for them.
    pub stale: Vec<(String, usize)>,
    pub copy: String,
}

fn rel_in_copy(page: &str) -> PathBuf {
    page.split('/').collect()
}

fn write_copy(root: &Path, kind: &str, page: &str, text: &str) -> Result<(), MigrateError> {
    let file = root.join(kind).join(rel_in_copy(page));
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(|e| MigrateError::CopyFailed(format!("{}: {}", dir.display(), e)))?;
    }
    fs::write(&file, text).map_err(|e| MigrateError::CopyFailed(format!("{}: {}", file.display(), e)))
}

/// Applies a batch that is approved, or whose basis has had three clean batches. The original and the rewritten text of every page are saved under
/// `<copy_root>/<batch id>/` before any page is written; if a copy cannot be made nothing is written.
pub fn apply(roots: &Roots, folder: &Path, ledger: &Path, copy_root: &Path, id: &str, now: u64) -> Result<Applied, MigrateError> {
    let batch = load_batch(folder, id)?;
    let (events, _) = read_events(ledger);
    match last_state(&events, id).as_deref() {
        Some("applied") => return Err(MigrateError::AlreadyApplied(format!("batch {id} is already applied; restore it first"))),
        _ => {}
    }
    let approved = last_state(&events, id).as_deref() == Some("approved");
    let due = clean_counts(&events).get(&batch.basis).copied().unwrap_or(0) >= CLEAN_BATCHES_FOR_AUTO && last_state(&events, id).as_deref() != Some("changed");
    if !approved && !due {
        return Err(MigrateError::NotApproved { batch: id.to_string(), basis: batch.basis.clone() });
    }
    let root = copy_root.join(id);
    let mut out = Applied { copy: root.display().to_string(), ..Applied::default() };
    let mut by_page: BTreeMap<String, Vec<&Proposal>> = BTreeMap::new();
    for p in &batch.proposals {
        by_page.entry(p.page.clone()).or_default().push(p);
    }
    let mut writes: Vec<(PathBuf, String)> = Vec::new();
    for (page, props) in &by_page {
        let Some(file) = page_path(roots, page) else {
            out.stale.extend(props.iter().map(|p| (page.clone(), p.line)));
            continue;
        };
        let Ok(bytes) = fs::read(&file) else {
            out.stale.extend(props.iter().map(|p| (page.clone(), p.line)));
            continue;
        };
        let original = String::from_utf8_lossy(&bytes).to_string();
        let mut lines: Vec<String> = original.split('\n').map(str::to_string).collect();
        let mut changed = 0;
        let mut seen: Vec<usize> = Vec::new();
        for p in props {
            if seen.contains(&p.line) {
                continue;
            }
            seen.push(p.line);
            let on_line: Vec<&&Proposal> = props.iter().filter(|q| q.line == p.line).collect();
            let idx = p.line - 1;
            if idx >= lines.len() || Some(&lines[idx]) != p.before.as_ref() {
                out.stale.push((page.clone(), p.line));
                continue;
            }
            let mut text = lines[idx].clone();
            for q in on_line {
                if let Some(slug) = &q.proposed {
                    text = text.replace(&q.link, &replacement_for(&q.link, slug));
                    changed += 1;
                }
            }
            lines[idx] = text;
        }
        if changed > 0 {
            let rewritten = lines.join("\n");
            write_copy(&root, "before", page, &original)?;
            write_copy(&root, "after", page, &rewritten)?;
            writes.push((file, rewritten));
            out.links += changed;
            out.pages += 1;
        }
    }
    for (file, text) in &writes {
        fs::write(file, text).map_err(|e| MigrateError::WriteFailed(format!("{}: {} (the saved copies are in {})", file.display(), e, root.display())))?;
    }
    append_event(ledger, &Event { at: now, event: "applied".into(), batch: id.into(), basis: batch.basis.clone(), detail: format!("{} links on {} pages; {} stale; copy {}", out.links, out.pages, out.stale.len(), root.display()) })?;
    Ok(out)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Restored {
    pub pages: usize,
    /// Pages that were edited after the batch was applied: left as they are.
    pub changed_since: Vec<String>,
}

/// Puts the saved original back for each page of an applied batch whose text is still what the batch wrote.
pub fn restore(roots: &Roots, folder: &Path, ledger: &Path, copy_root: &Path, id: &str, now: u64) -> Result<Restored, MigrateError> {
    let batch = load_batch(folder, id)?;
    let (events, _) = read_events(ledger);
    if last_state(&events, id).as_deref() != Some("applied") {
        return Err(MigrateError::NotApplied(format!("batch {id} is not applied")));
    }
    let root = copy_root.join(id);
    let mut out = Restored::default();
    let mut pages: Vec<&String> = batch.proposals.iter().map(|p| &p.page).collect();
    pages.sort();
    pages.dedup();
    for page in pages {
        let (Ok(before), Ok(after)) = (fs::read_to_string(root.join("before").join(rel_in_copy(page))), fs::read_to_string(root.join("after").join(rel_in_copy(page)))) else {
            continue; // this page had nothing applied (stale lines only)
        };
        let Some(file) = page_path(roots, page) else {
            out.changed_since.push(page.clone()); // no folder, or two folders, have this page: nothing is put back
            continue;
        };
        if fs::read_to_string(&file).ok().as_deref() == Some(after.as_str()) {
            fs::write(&file, before).map_err(|e| MigrateError::WriteFailed(format!("{}: {}", file.display(), e)))?;
            out.pages += 1;
        } else {
            out.changed_since.push(page.clone());
        }
    }
    append_event(ledger, &Event { at: now, event: "restored".into(), batch: id.into(), basis: batch.basis, detail: format!("{} pages; {} edited since", out.pages, out.changed_since.len()) })?;
    Ok(out)
}

/// Batch ids whose basis is due for the system to apply by itself and that nothing has been done with yet.
pub fn due_batches(folder: &Path, events: &[Event]) -> Vec<String> {
    let counts = clean_counts(events);
    let mut out = Vec::new();
    for e in events.iter().filter(|e| e.event == "proposed") {
        if counts.get(&e.basis).copied().unwrap_or(0) >= CLEAN_BATCHES_FOR_AUTO && last_state(events, &e.batch).is_none() && batch_file(folder, &e.batch).exists() {
            out.push(e.batch.clone());
        }
    }
    out
}

pub fn status_json(events: &[Event], bad: usize) -> String {
    let counts = clean_counts(events);
    let c: Vec<String> = counts.iter().map(|(b, n)| format!("{{\"basis\":{},\"clean\":{},\"auto\":{}}}", json_str(b), n, *n >= CLEAN_BATCHES_FOR_AUTO)).collect();
    let mut ids: Vec<&str> = events.iter().filter(|e| e.event == "proposed").map(|e| e.batch.as_str()).collect();
    ids.dedup();
    let b: Vec<String> = ids.iter().map(|id| format!("{{\"batch\":{},\"state\":{}}}", json_str(id), json_str(&last_state(events, id).unwrap_or_else(|| "proposed".to_string())))).collect();
    format!("{{\"ok\":true,\"clean_batches\":[{}],\"batches\":[{}],\"unreadable_ledger_lines\":{}}}", c.join(","), b.join(","), bad)
}
