// The per-folder check record writer (FF-11 step 2): an unreadable folder is written unchecked and keeps its previous time.
// Every folder here is a temporary one made by `Tmp`; no test touches a real project path.
mod common;
use common::Tmp;
use wikilink::check_record::{read_check_record, BatchRecord, CheckStatus, SAMPLE_LIMIT};
use wikilink::record_writer::{write_check_record, Findings};

const NOW: &str = "2026-12-19T00:00:00Z";
const PRIOR: &str = "2026-12-01T00:00:00Z";

#[test]
fn an_unreadable_folder_is_written_unchecked_and_keeps_the_previous_time() {
    let tmp = Tmp::new();
    let record = tmp.write(
        "records/docs-x.txt",
        &format!("folder: docs/x\nstatus: checked\nlast_checked_at: {PRIOR}\nunresolved: 2\nambiguous: 0\ndangling: 0\n"),
    );
    // This folder does not exist, so it cannot be read.
    let folder = tmp.0.join("docs/x-missing");
    let r = write_check_record("docs/x", &folder, &record, NOW, &Findings::default()).unwrap();
    assert_eq!(r.status, CheckStatus::Unchecked);
    assert_eq!(r.last_checked_at.as_deref(), Some(PRIOR));
    let on_disk = read_check_record(&record);
    assert_eq!(on_disk.status, CheckStatus::Unchecked);
    assert_eq!(on_disk.last_checked_at.as_deref(), Some(PRIOR));
}

#[test]
fn an_unreadable_folder_with_no_prior_record_has_no_time() {
    let tmp = Tmp::new();
    let record = tmp.0.join("records/none.txt");
    let folder = tmp.0.join("docs/none-missing");
    let r = write_check_record("docs/none", &folder, &record, NOW, &Findings::default()).unwrap();
    assert_eq!(r.status, CheckStatus::Unchecked);
    assert!(r.last_checked_at.is_none());
    assert_eq!(read_check_record(&record).status, CheckStatus::Unchecked);
}

#[test]
fn a_readable_folder_is_written_checked_with_the_new_time() {
    let tmp = Tmp::new();
    let record = tmp.0.join("records/ok.txt");
    let folder = tmp.write("docs/ok/readme.md", "x");
    let folder = folder.parent().unwrap().to_path_buf();
    let findings = Findings { unresolved: 3, ambiguous: 1, dangling: 0, ..Findings::default() };
    let r = write_check_record("docs/ok", &folder, &record, NOW, &findings).unwrap();
    assert_eq!(r.status, CheckStatus::Checked);
    assert_eq!(r.last_checked_at.as_deref(), Some(NOW));
    let on_disk = read_check_record(&record);
    assert_eq!(on_disk.status, CheckStatus::Checked);
    assert_eq!((on_disk.unresolved, on_disk.ambiguous, on_disk.dangling), (3, 1, 0));
}

fn checked_record(at: &str) -> String {
    format!("folder: docs/x\nstatus: checked\nlast_checked_at: {at}\nunresolved: 2\nambiguous: 0\ndangling: 0\n")
}

#[cfg(unix)]
#[test]
fn a_folder_without_read_permission_is_unchecked() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = Tmp::new();
    let record = tmp.write("records/locked.txt", &checked_record(PRIOR));
    let folder = tmp.0.join("locked");
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o000)).unwrap();
    let still_readable = std::fs::read_dir(&folder).is_ok(); // true for root, which ignores permissions
    let r = write_check_record("docs/x", &folder, &record, NOW, &Findings::default());
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    if !still_readable {
        let r = r.unwrap();
        assert_eq!((r.status, r.last_checked_at.as_deref()), (CheckStatus::Unchecked, Some(PRIOR)));
    }
}

#[test]
fn the_time_survives_two_unreadable_checks_in_a_row() {
    let tmp = Tmp::new();
    let record = tmp.write("records/x.txt", &checked_record(PRIOR));
    let folder = tmp.0.join("missing");
    for _ in 0..2 {
        write_check_record("docs/x", &folder, &record, NOW, &Findings::default()).unwrap();
    }
    assert_eq!(read_check_record(&record).last_checked_at.as_deref(), Some(PRIOR));
}

#[test]
fn a_malformed_prior_record_gives_no_time_and_does_not_fail() {
    let tmp = Tmp::new();
    let record = tmp.write("records/x.txt", "not a record\n");
    let r = write_check_record("docs/x", &tmp.0.join("missing"), &record, NOW, &Findings::default()).unwrap();
    assert_eq!((r.status, r.last_checked_at), (CheckStatus::Unchecked, None));
}

#[test]
fn callers_and_a_batch_are_read_back_with_capped_rows() {
    let tmp = Tmp::new();
    let record = tmp.0.join("records/x.txt");
    let rows = |p: &str| (0..SAMPLE_LIMIT + 2).map(|n| format!("{p}{n}")).collect::<Vec<_>>();
    let findings = Findings {
        old_link_callers: vec!["a.md".into(), "b.md".into()],
        batch: Some(BatchRecord { batch_id: "b1".into(), clean_count: 7, before: rows("old"), after: rows("new"), refusal: None }),
        ..Findings::default()
    };
    let r = write_check_record("docs/x", &tmp.0, &record, NOW, &findings).unwrap();
    assert_eq!(r, read_check_record(&record));
    assert_eq!(r.old_link_callers, findings.old_link_callers);
    let batch = r.batch.unwrap();
    assert_eq!((batch.batch_id.as_str(), batch.clean_count), ("b1", 7));
    assert_eq!(batch.before, rows("old")[..SAMPLE_LIMIT]);
    assert_eq!(batch.after, rows("new")[..SAMPLE_LIMIT]);
}

#[test]
fn values_that_would_corrupt_the_record_are_refused_and_the_old_record_stays() {
    let tmp = Tmp::new();
    let record = tmp.write("records/x.txt", &checked_record(PRIOR));
    let ok = Findings::default();
    let batch = |id: &str, row: &str| Findings {
        batch: Some(BatchRecord { batch_id: id.into(), clean_count: 1, before: vec![row.into()], after: vec![], refusal: None }),
        ..Findings::default()
    };
    let caller = Findings { old_link_callers: vec!["a\nstatus: x".into()], ..Findings::default() };
    let cases: [(&str, &str, Findings); 7] = [
        ("  ", NOW, ok.clone()),
        ("docs\nx", NOW, ok.clone()),
        ("docs/x", "  ", ok.clone()),
        ("docs/x", "a\rb", ok.clone()),
        ("docs/x", NOW, caller),
        ("docs/x", NOW, batch("  ", "r")),
        ("docs/x", NOW, batch("b1", "r\nstatus: x")),
    ];
    for (name, at, findings) in cases {
        let e = write_check_record(name, &tmp.0, &record, at, &findings).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::InvalidInput, "{name:?} {at:?} {findings:?}");
    }
    assert_eq!(std::fs::read_to_string(&record).unwrap(), checked_record(PRIOR));
}

#[test]
fn the_record_is_replaced_in_one_step() {
    let tmp = Tmp::new();
    let record = tmp.write("records/x.txt", &checked_record(PRIOR));
    // A second name for the old file: writing into it in place would change this one too.
    let old = tmp.0.join("old-record");
    std::fs::hard_link(&record, &old).unwrap();
    write_check_record("docs/x", &tmp.0, &record, NOW, &Findings::default()).unwrap();
    assert_eq!(std::fs::read_to_string(&old).unwrap(), checked_record(PRIOR));
    assert_eq!(read_check_record(&record).last_checked_at.as_deref(), Some(NOW));
}

#[test]
fn a_write_that_fails_returns_the_error_and_leaves_no_temporary_file() {
    let tmp = Tmp::new();
    // The record path is a folder, so the new file cannot be renamed over it.
    let record = tmp.0.join("records/x.txt");
    std::fs::create_dir_all(&record).unwrap();
    assert!(write_check_record("docs/x", &tmp.0, &record, NOW, &Findings::default()).is_err());
    let names: Vec<_> = std::fs::read_dir(tmp.0.join("records")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["x.txt"]);
}

#[test]
fn the_returned_record_is_the_one_read_back() {
    let tmp = Tmp::new();
    let record = tmp.0.join("records/x.txt");
    // The parser trims every value, so padded input must come back trimmed.
    let r = write_check_record(" docs/x ", &tmp.0, &record, " 2026-12-19T00:00:00Z ", &Findings::default()).unwrap();
    assert_eq!((r.folder.as_str(), r.last_checked_at.as_deref()), ("docs/x", Some(NOW)));
    assert_eq!(r, read_check_record(&record));
}
