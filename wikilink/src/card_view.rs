//! The view model of the phone link card (wikiforge FF-11, step 3 of 4): what the one-column dashboard card shows at 375 px.
//!
//! It is built from the step 1 check records ([`crate::check_record`]). There is one row per folder, in the order given,
//! and at most one batch: the first record that has one. This module draws nothing and runs no command.

use std::path::{Path, PathBuf};

use crate::check_record::{CheckRecord, CheckStatus, SAMPLE_LIMIT};

/// The three link counts of a checked folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub unresolved: u32,
    pub ambiguous: u32,
    pub dangling: u32,
}

/// Whether a folder's last check read it, and if not, since when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderState {
    Checked(Counts),
    /// Not read by the last check; the text is the time of the last check that did read it.
    UncheckedSince(String),
    NeverChecked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderRow {
    pub folder: String,
    pub state: FolderState,
    pub old_link_callers: usize,
}

/// The one batch on the card: sample rows, the clean-batch count shown beside the buttons and the refusal, if it was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchView {
    pub folder: String,
    pub batch_id: String,
    pub before: Vec<String>,
    pub after: Vec<String>,
    pub clean_count: u32,
    pub refusal: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardView {
    pub folders: Vec<FolderRow>,
    pub batch: Option<BatchView>,
}

fn folder_row(r: &CheckRecord) -> FolderRow {
    let state = match (r.status, &r.last_checked_at) {
        (CheckStatus::Checked, _) => {
            FolderState::Checked(Counts { unresolved: r.unresolved, ambiguous: r.ambiguous, dangling: r.dangling })
        }
        (CheckStatus::Unchecked, Some(at)) => FolderState::UncheckedSince(at.clone()),
        (CheckStatus::Unchecked, None) => FolderState::NeverChecked,
    };
    FolderRow { folder: r.folder.clone(), state, old_link_callers: r.old_link_callers.len() }
}

fn batch_view(r: &CheckRecord) -> Option<BatchView> {
    r.batch.as_ref().map(|b| BatchView {
        folder: r.folder.clone(),
        batch_id: b.batch_id.clone(),
        before: b.before.iter().take(SAMPLE_LIMIT).cloned().collect(),
        after: b.after.iter().take(SAMPLE_LIMIT).cloned().collect(),
        clean_count: b.clean_count,
        refusal: b.refusal.clone(),
    })
}

/// The card for these check records.
pub fn card_view(records: &[CheckRecord]) -> CardView {
    CardView { folders: records.iter().map(folder_row).collect(), batch: records.iter().find_map(batch_view) }
}

/// The card for these `(folder name, record path)` pairs, each read with `read` (normally
/// [`crate::check_record::read_check_record`]). A record that comes back with no folder name (missing, unreadable or
/// malformed) still gets a row under the name given here.
pub fn load_card_view(sources: &[(String, PathBuf)], read: impl Fn(&Path) -> CheckRecord) -> CardView {
    let records: Vec<CheckRecord> = sources
        .iter()
        .map(|(folder, path)| {
            let mut record = read(path);
            if record.folder.is_empty() {
                record.folder = folder.clone();
            }
            record
        })
        .collect();
    card_view(&records)
}
