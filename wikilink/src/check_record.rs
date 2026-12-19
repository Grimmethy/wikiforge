//! The per-folder check record (wikiforge FF-11, the phone link card, step 1 of 4): the text format a folder's last check is kept in, and its parser.
//!
//! One `key: value` per line; blank lines and lines starting with `#` are skipped. Keys: `folder`, `status` (`checked` or `unchecked`),
//! `last_checked_at` (kept as the text it was written with; this crate has no clock), `unresolved`, `ambiguous`, `dangling` (counts),
//! `old_link_caller` (repeat the line once per caller) and, for a batch, `batch_id`, `clean_count`, up to 3 `before` and 3 `after` sample rows
//! (each row is kept as the text after the colon) and an optional `refusal` (one line: why the batch was refused). A key this file does not know is ignored, so a later writer can add one.
//!
//! A record that is malformed (a line with no colon, a repeated single-value key, a count that is not a number, no folder, no or an unknown status,
//! a checked record missing its time or a count, a batch missing its id or clean count) or cannot be read is returned as status `unchecked`
//! with no batch data and zero counts, and nothing is applied from it. The folder name is kept when it could be read, so the card can say which
//! folder is unchecked. Callers: the writer (FF-11 step 2), the card view model (step 3) and the commands that move onto the writer (step 4).

use std::path::Path;

/// How many before rows and how many after rows a batch record keeps. It comes from the FF-11 task text: "up to 3 before and 3 after sample rows".
pub const SAMPLE_LIMIT: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckStatus {
    Checked,
    Unchecked,
}

/// One batch: its id, how many batches were clean, and at most [`SAMPLE_LIMIT`] before and after rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRecord {
    pub batch_id: String,
    pub clean_count: u32,
    pub before: Vec<String>,
    pub after: Vec<String>,
    /// Why the batch was refused; `None` when the record has no `refusal` line.
    pub refusal: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckRecord {
    pub folder: String,
    pub status: CheckStatus,
    pub last_checked_at: Option<String>,
    pub unresolved: u32,
    pub ambiguous: u32,
    pub dangling: u32,
    pub old_link_callers: Vec<String>,
    pub batch: Option<BatchRecord>,
}

impl CheckRecord {
    /// The answer for anything malformed or unreadable: unchecked, no counts, no time, no callers, no batch.
    pub fn unchecked(folder: &str) -> CheckRecord {
        CheckRecord {
            folder: folder.to_string(),
            status: CheckStatus::Unchecked,
            last_checked_at: None,
            unresolved: 0,
            ambiguous: 0,
            dangling: 0,
            old_link_callers: Vec::new(),
            batch: None,
        }
    }
}

fn count(value: &Option<String>) -> Result<Option<u32>, ()> {
    match value {
        None => Ok(None),
        Some(v) => v.parse::<u32>().map(Some).map_err(|_| ()),
    }
}

fn set_once(slot: &mut Option<String>, value: &str) -> Result<(), ()> {
    if slot.is_some() {
        return Err(());
    }
    *slot = Some(value.to_string());
    Ok(())
}

/// Parse record text. Never fails: a record that cannot be trusted is returned as [`CheckRecord::unchecked`].
pub fn parse_check_record(text: &str) -> CheckRecord {
    let mut folder = None;
    let (mut status, mut at, mut unresolved, mut ambiguous, mut dangling) = (None, None, None, None, None);
    let (mut batch_id, mut clean_count, mut refusal) = (None, None, None);
    let (mut callers, mut before, mut after) = (Vec::new(), Vec::new(), Vec::new());
    let mut failed = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            failed = true;
            continue;
        };
        let value = value.trim();
        let r = match key.trim() {
            "folder" => set_once(&mut folder, value),
            "status" => set_once(&mut status, value),
            "last_checked_at" => set_once(&mut at, value),
            "unresolved" => set_once(&mut unresolved, value),
            "ambiguous" => set_once(&mut ambiguous, value),
            "dangling" => set_once(&mut dangling, value),
            "batch_id" => set_once(&mut batch_id, value),
            "clean_count" => set_once(&mut clean_count, value),
            "refusal" => set_once(&mut refusal, value),
            "old_link_caller" => {
                callers.push(value.to_string());
                Ok(())
            }
            "before" => {
                before.push(value.to_string());
                Ok(())
            }
            "after" => {
                after.push(value.to_string());
                Ok(())
            }
            _ => Ok(()),
        };
        failed |= r.is_err();
    }
    let folder = folder.filter(|f| !f.is_empty()).unwrap_or_default();
    let bad = CheckRecord::unchecked(&folder);
    if failed || folder.is_empty() {
        return bad;
    }
    let status = match status.as_deref() {
        Some("checked") => CheckStatus::Checked,
        Some("unchecked") => CheckStatus::Unchecked,
        _ => return bad,
    };
    let (Ok(unresolved), Ok(ambiguous), Ok(dangling)) = (count(&unresolved), count(&ambiguous), count(&dangling)) else {
        return bad;
    };
    let at = at.filter(|t| !t.is_empty());
    let refusal = refusal.filter(|t| !t.is_empty());
    if status == CheckStatus::Checked && (at.is_none() || unresolved.is_none() || ambiguous.is_none() || dangling.is_none()) {
        return bad;
    }
    let batch = if batch_id.is_some() || clean_count.is_some() || !before.is_empty() || !after.is_empty() || refusal.is_some() {
        let Some(id) = batch_id.filter(|b| !b.is_empty()) else { return bad };
        let Ok(Some(clean)) = count(&clean_count) else { return bad };
        before.truncate(SAMPLE_LIMIT);
        after.truncate(SAMPLE_LIMIT);
        Some(BatchRecord { batch_id: id, clean_count: clean, before, after, refusal })
    } else {
        None
    };
    CheckRecord {
        folder,
        status,
        last_checked_at: at,
        unresolved: unresolved.unwrap_or(0),
        ambiguous: ambiguous.unwrap_or(0),
        dangling: dangling.unwrap_or(0),
        old_link_callers: callers,
        batch,
    }
}

/// Read and parse a record file. A file that is missing, cannot be read or is not text is returned as an unchecked record with no folder name.
pub fn read_check_record(path: &Path) -> CheckRecord {
    match std::fs::read_to_string(path) {
        Ok(text) => parse_check_record(&text),
        Err(_) => CheckRecord::unchecked(""),
    }
}
