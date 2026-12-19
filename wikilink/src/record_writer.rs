//! The per-folder check record writer (wikiforge FF-11, step 2 of 4).
//!
//! A check of one folder either reads the folder and writes a `checked` record with the findings, or, when the folder
//! cannot be read, writes an `unchecked` record that keeps the previous `last_checked_at` (or none, if there was no
//! readable prior record). The record text and its parser are the step 1 format in [`crate::check_record`]; this module
//! only adds the writer that produces that text. Errors from the disk are returned, not swallowed.

use std::io;
use std::path::{Path, PathBuf};

use crate::check_record::{parse_check_record, read_check_record, BatchRecord, CheckRecord, CheckStatus, SAMPLE_LIMIT};

/// What a check found in a folder that could be read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Findings {
    pub unresolved: u32,
    pub ambiguous: u32,
    pub dangling: u32,
    pub old_link_callers: Vec<String>,
    pub batch: Option<BatchRecord>,
}

/// Write the check record for one folder to `record_path` and return the record as it will be read back.
///
/// If `folder` can be read, the record is `checked` at `checked_at` with `findings`. If it cannot be read, the record
/// is `unchecked` with no counts, callers or batch, and its `last_checked_at` is copied from the record already at
/// `record_path` (empty when there is no readable prior record).
///
/// The record is replaced in one step, so a write that fails leaves the previous record, and its time, in place.
pub fn write_check_record(
    folder_name: &str,
    folder: &Path,
    record_path: &Path,
    checked_at: &str,
    findings: &Findings,
) -> io::Result<CheckRecord> {
    one_line("folder name", folder_name)?;
    if folder_name.trim().is_empty() {
        return Err(invalid("a check record needs a folder name"));
    }
    let record = if std::fs::read_dir(folder).is_ok() {
        one_line("checked_at", checked_at)?;
        if checked_at.trim().is_empty() {
            return Err(invalid("a checked record needs a time"));
        }
        for caller in &findings.old_link_callers {
            one_line("old_link_caller", caller)?;
        }
        if let Some(batch) = &findings.batch {
            check_batch(batch)?;
        }
        CheckRecord {
            folder: folder_name.to_string(),
            status: CheckStatus::Checked,
            last_checked_at: Some(checked_at.to_string()),
            unresolved: findings.unresolved,
            ambiguous: findings.ambiguous,
            dangling: findings.dangling,
            old_link_callers: findings.old_link_callers.clone(),
            batch: capped(&findings.batch),
        }
    } else {
        let prior = read_check_record(record_path);
        let mut record = CheckRecord::unchecked(folder_name);
        record.last_checked_at = prior.last_checked_at;
        record
    };
    let text = render(&record);
    replace_file(record_path, &text)?;
    Ok(parse_check_record(&text))
}

/// Write `text` to a new file beside `path`, then rename it over `path`. The name carries the process id, so two processes do not share it.
fn replace_file(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".tmp-{}", std::process::id()));
    let new = PathBuf::from(name);
    let result = std::fs::write(&new, text).and_then(|()| std::fs::rename(&new, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    result
}

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg.to_string())
}

/// A value is written on one line, so a newline in it would corrupt the record.
fn one_line(what: &str, value: &str) -> io::Result<()> {
    if value.contains('\n') || value.contains('\r') {
        return Err(invalid(&format!("{what} must be one line")));
    }
    Ok(())
}

fn check_batch(batch: &BatchRecord) -> io::Result<()> {
    if batch.batch_id.trim().is_empty() {
        return Err(invalid("a batch needs an id"));
    }
    one_line("batch_id", &batch.batch_id)?;
    for row in batch.before.iter().chain(batch.after.iter()) {
        one_line("batch row", row)?;
    }
    if let Some(refusal) = &batch.refusal {
        one_line("refusal", refusal)?;
    }
    Ok(())
}

/// The batch as it will be read back: at most [`SAMPLE_LIMIT`] before and after rows.
fn capped(batch: &Option<BatchRecord>) -> Option<BatchRecord> {
    batch.as_ref().map(|b| BatchRecord {
        batch_id: b.batch_id.clone(),
        clean_count: b.clean_count,
        before: b.before.iter().take(SAMPLE_LIMIT).cloned().collect(),
        after: b.after.iter().take(SAMPLE_LIMIT).cloned().collect(),
        refusal: b.refusal.clone(),
    })
}

/// The text of a record, in the format [`crate::check_record::parse_check_record`] reads.
fn render(r: &CheckRecord) -> String {
    let mut out = String::new();
    out.push_str(&format!("folder: {}\n", r.folder));
    let status = match r.status {
        CheckStatus::Checked => "checked",
        CheckStatus::Unchecked => "unchecked",
    };
    out.push_str(&format!("status: {status}\n"));
    if let Some(at) = &r.last_checked_at {
        out.push_str(&format!("last_checked_at: {at}\n"));
    }
    out.push_str(&format!("unresolved: {}\n", r.unresolved));
    out.push_str(&format!("ambiguous: {}\n", r.ambiguous));
    out.push_str(&format!("dangling: {}\n", r.dangling));
    for caller in &r.old_link_callers {
        out.push_str(&format!("old_link_caller: {caller}\n"));
    }
    if let Some(b) = &r.batch {
        out.push_str(&format!("batch_id: {}\n", b.batch_id));
        out.push_str(&format!("clean_count: {}\n", b.clean_count));
        for row in &b.before {
            out.push_str(&format!("before: {row}\n"));
        }
        for row in &b.after {
            out.push_str(&format!("after: {row}\n"));
        }
        if let Some(refusal) = &b.refusal {
            out.push_str(&format!("refusal: {refusal}\n"));
        }
    }
    out
}
