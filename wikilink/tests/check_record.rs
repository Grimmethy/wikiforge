mod common;
use common::Tmp;
use wikilink::check_record::{parse_check_record, read_check_record, CheckRecord, CheckStatus, SAMPLE_LIMIT};

const FULL: &str = "folder: docs/skills\nstatus: checked\nlast_checked_at: 2026-12-18T10:00:00Z\nunresolved: 4\nambiguous: 2\ndangling: 1\n\
old_link_caller: validate\nold_link_caller: propose\nbatch_id: b-7\nclean_count: 12\n\
before: [[old-a]] -> bare\nbefore: [[old-b]] -> bare\nafter: [[doc/a]]\n";

fn assert_unchecked_bare(r: &CheckRecord) {
    assert_eq!(r.status, CheckStatus::Unchecked);
    assert!(r.batch.is_none());
    assert_eq!((r.unresolved, r.ambiguous, r.dangling), (0, 0, 0));
    assert!(r.last_checked_at.is_none());
    assert!(r.old_link_callers.is_empty());
}

#[test]
fn a_valid_checked_record_with_a_batch_is_read_in_full() {
    let r = parse_check_record(FULL);
    assert_eq!(r.folder, "docs/skills");
    assert_eq!(r.status, CheckStatus::Checked);
    assert_eq!(r.last_checked_at.as_deref(), Some("2026-12-18T10:00:00Z"));
    assert_eq!((r.unresolved, r.ambiguous, r.dangling), (4, 2, 1));
    assert_eq!(r.old_link_callers, vec!["validate", "propose"]);
    let b = r.batch.unwrap();
    assert_eq!((b.batch_id.as_str(), b.clean_count), ("b-7", 12));
    assert_eq!(b.before, vec!["[[old-a]] -> bare", "[[old-b]] -> bare"]);
    assert_eq!(b.after, vec!["[[doc/a]]"]);
}

#[test]
fn a_valid_unchecked_record_without_counts_or_time_is_kept_as_written() {
    let r = parse_check_record("folder: docs/x\nstatus: unchecked\n");
    assert_eq!(r.folder, "docs/x");
    assert_unchecked_bare(&r);
}

#[test]
fn an_unchecked_record_keeps_its_previous_time() {
    let r = parse_check_record("folder: docs/x\nstatus: unchecked\nlast_checked_at: 2026-12-01T00:00:00Z\n");
    assert_eq!(r.status, CheckStatus::Unchecked);
    assert_eq!(r.last_checked_at.as_deref(), Some("2026-12-01T00:00:00Z"));
}

#[test]
fn a_batch_keeps_at_most_three_before_and_three_after_rows() {
    let mut text = String::from("folder: f\nstatus: checked\nlast_checked_at: t\nunresolved: 0\nambiguous: 0\ndangling: 0\nbatch_id: b\nclean_count: 1\n");
    for i in 1..=5 {
        text.push_str(&format!("before: b{i}\n"));
    }
    for i in 1..=4 {
        text.push_str(&format!("after: a{i}\n"));
    }
    let b = parse_check_record(&text).batch.unwrap();
    assert_eq!(SAMPLE_LIMIT, 3);
    assert_eq!(b.before, vec!["b1", "b2", "b3"]);
    assert_eq!(b.after, vec!["a1", "a2", "a3"]);
}

#[test]
fn exactly_three_rows_are_all_kept() {
    let r = parse_check_record("folder: f\nstatus: unchecked\nbatch_id: b\nclean_count: 0\nbefore: 1\nbefore: 2\nbefore: 3\nafter: 1\n");
    let b = r.batch.unwrap();
    assert_eq!((b.before.len(), b.after.len()), (3, 1));
}

#[test]
fn malformed_records_are_unchecked_with_no_batch_and_nothing_applied() {
    let cases = [
        "this is not a record",
        "folder: f\nstatus: checked\nunresolved: many\nambiguous: 0\ndangling: 0\nlast_checked_at: t\nbatch_id: b\nclean_count: 1\nbefore: x\n",
        "folder: f\nstatus: maybe\nunresolved: 3\nbatch_id: b\nclean_count: 1\n",
        "folder: f\nfolder: g\nstatus: unchecked\nunresolved: 3\nbatch_id: b\nclean_count: 1\n",
        "folder: f\nstatus: unchecked\nunresolved: 3\nbatch_id: b\nclean_count: lots\nbefore: x\n",
        "folder: f\nstatus: unchecked\nunresolved: -1\nbatch_id: b\nclean_count: 1\n",
        "folder: f\nstatus: maybe\nlast_checked_at: t\nunresolved: 1\nambiguous: 0\ndangling: 0\n",
        "folder: f\nstatus: checked\nlast_checked_at: t\nunresolved: 1\nambiguous: 0\ndangling: 0\nthis line has no colon\n",
        "\u{0}\u{1}garbage\n",
        "",
    ];
    for c in cases {
        assert_unchecked_bare(&parse_check_record(c));
    }
}

#[test]
fn a_malformed_record_still_names_its_folder_when_it_can_be_read() {
    let r = parse_check_record("folder: docs/y\nstatus: checked\nunresolved: x\n");
    assert_eq!(r.folder, "docs/y");
    assert_unchecked_bare(&r);
}

#[test]
fn missing_fields_make_the_record_unchecked() {
    // no folder
    assert_unchecked_bare(&parse_check_record("status: checked\nlast_checked_at: t\nunresolved: 1\nambiguous: 0\ndangling: 0\n"));
    // no status
    assert_unchecked_bare(&parse_check_record("folder: f\nunresolved: 1\n"));
    // checked, but no time
    assert_unchecked_bare(&parse_check_record("folder: f\nstatus: checked\nunresolved: 1\nambiguous: 0\ndangling: 0\n"));
    // checked, but a count is missing
    assert_unchecked_bare(&parse_check_record("folder: f\nstatus: checked\nlast_checked_at: t\nunresolved: 1\nambiguous: 0\n"));
    // a batch with no id, and a batch with no clean count
    assert_unchecked_bare(&parse_check_record("folder: f\nstatus: unchecked\nclean_count: 1\nbefore: x\n"));
    assert_unchecked_bare(&parse_check_record("folder: f\nstatus: unchecked\nbatch_id: b\nbefore: x\n"));
    // sample rows with no batch header at all
    assert_unchecked_bare(&parse_check_record("folder: f\nstatus: unchecked\nafter: x\n"));
}

#[test]
fn comments_blank_lines_and_unknown_keys_are_ignored() {
    let r = parse_check_record("# written by a later writer\n\nfolder: f\nstatus: unchecked\nnote: extra\n");
    assert_eq!(r.folder, "f");
    assert_eq!(r.status, CheckStatus::Unchecked);
}

#[test]
fn a_file_is_read_and_a_missing_or_non_text_file_is_unchecked() {
    let t = Tmp::new();
    let ok = t.write("a.check", FULL);
    assert_eq!(read_check_record(&ok), parse_check_record(FULL));
    assert_unchecked_bare(&read_check_record(&t.0.join("missing.check")));
    let bin = t.0.join("bin.check");
    std::fs::write(&bin, [0xff, 0xfe, 0x00]).unwrap();
    let r = read_check_record(&bin);
    assert_unchecked_bare(&r);
    assert_eq!(r.folder, "");
    // a folder in place of a file cannot be read
    assert_unchecked_bare(&read_check_record(&t.0));
}
