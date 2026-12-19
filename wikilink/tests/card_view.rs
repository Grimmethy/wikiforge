// The phone link card's view model (FF-11 step 3) and the batch refusal line. Records are fixtures; readers are stubs.
mod common;
use common::Tmp;
use std::path::{Path, PathBuf};
use wikilink::card_view::{card_view, load_card_view, Counts, FolderState};
use wikilink::check_record::{parse_check_record, read_check_record, BatchRecord, CheckRecord, CheckStatus};
use wikilink::record_writer::{write_check_record, Findings};

const AT: &str = "2026-12-01T00:00:00Z";

fn checked(folder: &str, batch: &str) -> CheckRecord {
    parse_check_record(&format!(
        "folder: {folder}\nstatus: checked\nlast_checked_at: {AT}\nunresolved: 4\nambiguous: 2\ndangling: 1\nold_link_caller: a.md\nold_link_caller: b.md\n{batch}"
    ))
}

fn rows(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix}{i}")).collect()
}

#[test]
fn each_folder_has_its_counts_and_old_link_caller_count() {
    let other = parse_check_record(&format!("folder: docs/b\nstatus: checked\nlast_checked_at: {AT}\nunresolved: 0\nambiguous: 0\ndangling: 7\n"));
    let card = card_view(&[checked("docs/a", ""), other]);
    assert_eq!(card.folders.len(), 2);
    assert_eq!(card.folders[0].folder, "docs/a");
    assert_eq!(card.folders[0].state, FolderState::Checked(Counts { unresolved: 4, ambiguous: 2, dangling: 1 }));
    assert_eq!(card.folders[0].old_link_callers, 2);
    assert_eq!(card.folders[1].folder, "docs/b");
    assert_eq!(card.folders[1].state, FolderState::Checked(Counts { unresolved: 0, ambiguous: 0, dangling: 7 }));
    assert_eq!(card.folders[1].old_link_callers, 0);
    assert!(card.batch.is_none());
}

#[test]
fn an_unchecked_folder_shows_since_when_or_never_checked() {
    let since = parse_check_record(&format!("folder: docs/a\nstatus: unchecked\nlast_checked_at: {AT}\n"));
    let card = card_view(&[since, CheckRecord::unchecked("docs/b")]);
    assert_eq!(card.folders[0].state, FolderState::UncheckedSince(AT.to_string()));
    assert_eq!(card.folders[1].state, FolderState::NeverChecked);
}

#[test]
fn one_batch_at_a_time_with_at_most_three_rows_each_side() {
    let mut first = checked("docs/b", "batch_id: b1\nclean_count: 7\n");
    // Built in memory with more rows than the parser would keep.
    first.batch = Some(BatchRecord { batch_id: "b1".into(), clean_count: 7, before: rows("old", 5), after: rows("new", 5), refusal: None });
    let second = checked("docs/c", "batch_id: b2\nclean_count: 9\n");
    let batch = card_view(&[checked("docs/a", ""), first, second]).batch.unwrap();
    assert_eq!((batch.folder.as_str(), batch.batch_id.as_str(), batch.clean_count), ("docs/b", "b1", 7));
    assert_eq!(batch.before, ["old0", "old1", "old2"]);
    assert_eq!(batch.after, ["new0", "new1", "new2"]);
    assert_eq!(batch.refusal, None);
}

#[test]
fn a_refused_batch_carries_its_refusal_text() {
    let refused = checked("docs/a", "batch_id: b1\nclean_count: 0\nrefusal: page changed: see a.md\n");
    let batch = card_view(&[refused]).batch.unwrap();
    assert_eq!(batch.refusal.as_deref(), Some("page changed: see a.md"));
}

#[test]
fn records_are_read_through_the_given_reader_and_keep_their_folder_name() {
    let sources = [("docs/a".to_string(), PathBuf::from("a")), ("docs/gone".to_string(), PathBuf::from("gone"))];
    let card = load_card_view(&sources, |path: &Path| {
        if path == Path::new("a") {
            checked("docs/a-as-written", "")
        } else {
            CheckRecord::unchecked("")
        }
    });
    let names: Vec<&str> = card.folders.iter().map(|f| f.folder.as_str()).collect();
    assert_eq!(names, ["docs/a-as-written", "docs/gone"]);
    assert_eq!(card.folders[1].state, FolderState::NeverChecked);
}

fn round_trip(tmp: &Tmp, name: &str, refusal: Option<&str>) -> (String, CheckRecord) {
    let path = tmp.0.join(name);
    let batch = BatchRecord {
        batch_id: "b1".into(),
        clean_count: 3,
        before: vec!["old".into()],
        after: vec!["new".into()],
        refusal: refusal.map(str::to_string),
    };
    let findings = Findings { batch: Some(batch.clone()), ..Findings::default() };
    let written = write_check_record("docs/a", &tmp.0, &path, AT, &findings).unwrap();
    let read = read_check_record(&path);
    assert_eq!(written, read);
    assert_eq!((read.status, read.batch.as_ref()), (CheckStatus::Checked, Some(&batch)));
    (std::fs::read_to_string(&path).unwrap(), read)
}

#[test]
fn a_record_with_and_without_a_refusal_line_round_trips() {
    let tmp = Tmp::new();
    let (with, _) = round_trip(&tmp, "with.txt", Some("not clean: 2 pages"));
    assert_eq!(with.matches("refusal: not clean: 2 pages\n").count(), 1);
    let (without, record) = round_trip(&tmp, "without.txt", None);
    assert!(!without.contains("refusal"));
    assert_eq!(with.replace("refusal: not clean: 2 pages\n", ""), without);
    assert_eq!(record.batch.unwrap().refusal, None);
}

#[test]
fn an_empty_refusal_line_is_no_refusal_and_a_bad_one_is_not_trusted() {
    assert_eq!(checked("docs/a", "batch_id: b1\nclean_count: 1\nrefusal:\n").batch.unwrap().refusal, None);
    assert!(checked("docs/a", "refusal:\n").batch.is_none());
    // Repeated, or with no batch to belong to: the record is unchecked, as for any other broken batch key.
    for bad in ["batch_id: b1\nclean_count: 1\nrefusal: x\nrefusal: y\n", "refusal: x\n"] {
        assert_eq!(checked("docs/a", bad), CheckRecord::unchecked("docs/a"), "{bad:?}");
    }
}

#[test]
fn a_refusal_of_more_than_one_line_is_not_written() {
    let tmp = Tmp::new();
    let path = tmp.0.join("x.txt");
    let batch = BatchRecord { batch_id: "b1".into(), clean_count: 1, before: vec![], after: vec![], refusal: Some("no\nstatus: x".into()) };
    let findings = Findings { batch: Some(batch), ..Findings::default() };
    let error = write_check_record("docs/a", &tmp.0, &path, AT, &findings).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert!(!path.exists());
}
