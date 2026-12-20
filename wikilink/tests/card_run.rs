// The records a run keeps and the card read back from them. Everything happens in a temporary folder.
mod common;

use common::Tmp;
use wikilink::card_run::{detail_of, time_utc};
use wikilink::check_record::{read_check_record, CheckStatus};
use wikilink::cli::run;

fn call(args: &[&str]) -> (i32, String) {
    run(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

struct World {
    t: Tmp,
}

impl World {
    fn new() -> World {
        let t = Tmp::new();
        // Two pages named `target` in different folders give a bare link one choice by folder; `[[gone]]` has none.
        t.write("maps/a/target.md", "# Target\n");
        t.write("maps/a/from.md", "see [[target]]\n[[doc/nowhere]] and [[missing name]]\n");
        t.write("maps/b/target.md", "# Target\n");
        let w = World { t };
        let (code, out) = call(&["--root", &w.root(), "--out", &w.p("registry.txt"), "registry-build"]);
        assert_eq!(code, 0, "{out}");
        w
    }
    fn p(&self, rel: &str) -> String {
        self.t.0.join(rel).display().to_string()
    }
    fn root(&self) -> String {
        format!("doc={}", self.p("maps"))
    }
    fn check(&self, command: &str, extra: &[&str]) -> (i32, String) {
        let (registry, root, records) = (self.p("registry.txt"), self.root(), self.p("records"));
        let mut args = vec!["--registry", &registry, "--root", &root, "--records", &records];
        args.extend_from_slice(extra);
        args.push(command);
        call(&args)
    }
    fn propose(&self) -> (i32, String) {
        self.check("propose", &["--batches", &self.p("batches"), "--ledger", &self.p("ledger")])
    }
    /// `validate` told where the batches' ledger is.
    fn validate(&self) -> (i32, String) {
        self.check("validate", &["--ledger", &self.p("ledger")])
    }
    fn batch(&self, command: &str, id: &str) -> (i32, String) {
        let (root, records, batches, ledger) = (self.root(), self.p("records"), self.p("batches"), self.p("ledger"));
        call(&["--root", &root, "--records", &records, "--batches", &batches, "--ledger", &ledger, "--batch", id, command])
    }
    fn record(&self) -> wikilink::check_record::CheckRecord {
        read_check_record(&self.t.0.join("records/doc.record"))
    }
    fn card(&self) -> String {
        let (code, out) = call(&["--records", &self.p("records"), "--root", &self.root(), "card"]);
        assert_eq!(code, 0, "{out}");
        out
    }
}

#[test]
fn a_folder_never_checked_says_so() {
    let w = World::new();
    assert_eq!(w.card(), "{\"ok\":true,\"folders\":[{\"folder\":\"doc:maps\",\"state\":\"never\",\"old_link_callers\":0}],\"callers\":[],\"batch\":null}");
}

#[test]
fn a_validate_run_writes_the_counts_and_the_card_shows_them() {
    let w = World::new();
    let (code, out) = w.check("validate", &["--old-callers", "note graph, map grounding"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("record_errors"), "{out}");
    let r = w.record();
    assert_eq!((r.status, r.folder.as_str()), (CheckStatus::Checked, "doc:maps"));
    assert_eq!((r.dangling, r.unresolved, r.ambiguous), (1, 1, 1), "{out}");
    let at = r.last_checked_at.unwrap();
    assert_eq!(at.len(), 20, "{at}");
    let card = w.card();
    assert!(card.contains(&format!("\"state\":\"checked\",\"at\":\"{at}\",\"unresolved\":1,\"ambiguous\":1,\"dangling\":1,\"old_link_callers\":2")), "{card}");
    assert!(card.contains("\"callers\":[\"map grounding\",\"note graph\"]"), "{card}");
    // Without the option the callers stay; an empty value clears them.
    w.check("validate", &[]);
    assert_eq!(w.record().old_link_callers.len(), 2);
    w.check("validate", &["--old-callers", ""]);
    assert!(w.record().old_link_callers.is_empty());
}

#[test]
fn a_propose_run_shows_its_batch_and_approve_takes_it_away() {
    let w = World::new();
    let (code, out) = w.propose();
    assert_eq!(code, 0, "{out}");
    let r = w.record();
    assert_eq!((r.dangling, r.unresolved, r.ambiguous), (1, 1, 1));
    let batch = r.batch.expect("a batch waits");
    assert_eq!(batch.before, vec!["see [[target]]".to_string()]);
    assert!(batch.after[0].contains("[[doc/a/target]]"), "{:?}", batch.after);
    assert!(w.card().contains(&format!("\"batch\":{{\"folder\":\"doc:maps\",\"id\":\"{}\",\"clean_count\":0", batch.batch_id)));
    // A check afterwards keeps the waiting batch.
    w.check("validate", &[]);
    assert_eq!(w.record().batch.as_ref().map(|b| b.batch_id.clone()), Some(batch.batch_id.clone()));
    let before = w.record();
    let (code, out) = w.batch("approve", &batch.batch_id);
    assert_eq!(code, 0, "{out}");
    let after = w.record();
    assert_eq!(after.batch, None);
    assert_eq!((after.last_checked_at, after.dangling), (before.last_checked_at, before.dangling), "answering is not a check");
}

#[test]
fn an_answered_batch_is_followed_by_the_next_one_of_the_same_run() {
    let w = World::new();
    // A second basis: a name only one page has.
    w.t.write("maps/a/only.md", "# Only\n");
    w.t.write("maps/b/more.md", "[[doc/only]]\n");
    assert_eq!(call(&["--root", &w.root(), "--registry", &w.p("registry.txt"), "--out", &w.p("registry.txt"), "registry-build"]).0, 0);
    let (code, out) = w.propose();
    assert_eq!(code, 0, "{out}");
    let first = w.record().batch.expect("first").batch_id;
    let (code, out) = w.batch("change", &first);
    assert_eq!(code, 0, "{out}");
    let second = w.record().batch.expect("second").batch_id;
    assert_ne!(first, second);
    // A check after that answer keeps the second, and answering it leaves nothing.
    w.validate();
    assert_eq!(w.record().batch.map(|b| b.batch_id), Some(second.clone()));
    assert_eq!(w.batch("approve", &second).0, 0);
    assert_eq!(w.record().batch, None);
}

#[test]
fn a_check_drops_a_batch_answered_without_the_records() {
    let w = World::new();
    w.propose();
    let id = w.record().batch.expect("a batch").batch_id;
    assert_eq!(call(&["--ledger", &w.p("ledger"), "--batches", &w.p("batches"), "--batch", &id, "approve"]).0, 0);
    w.validate();
    assert_eq!(w.record().batch, None);
}

#[test]
fn a_refused_approve_is_written_beside_its_batch_and_only_there() {
    let w = World::new();
    w.propose();
    let id = w.record().batch.expect("a batch").batch_id;
    std::fs::remove_file(w.t.0.join(format!("batches/{id}.batch"))).unwrap();
    // Another batch's refusal is not this one's.
    let (code, _) = w.batch("approve", "b99");
    assert_ne!(code, 0);
    assert_eq!(w.record().batch.unwrap().refusal, None);
    let (code, out) = w.batch("approve", &id);
    assert_ne!(code, 0);
    let why = w.record().batch.unwrap().refusal.expect("the refusal is kept");
    assert!(why.starts_with("no batch ") && !why.contains('{'), "{why} / {out}");
    assert!(w.card().contains("\"refusal\":\"no batch "), "{}", w.card());
}

#[test]
fn review_and_status_write_no_record() {
    let w = World::new();
    w.propose();
    let id = w.record().batch.expect("a batch").batch_id;
    let before = std::fs::read_to_string(w.t.0.join("records/doc.record")).unwrap();
    std::fs::remove_file(w.t.0.join(format!("batches/{id}.batch"))).unwrap();
    assert_ne!(w.batch("review", &id).0, 0);
    assert_eq!(std::fs::read_to_string(w.t.0.join("records/doc.record")).unwrap(), before);
    // Nor do they when the batch was answered somewhere else.
    w.propose();
    let id = w.record().batch.expect("a batch").batch_id;
    assert_eq!(call(&["--ledger", &w.p("ledger"), "--batches", &w.p("batches"), "--batch", &id, "approve"]).0, 0);
    let before = std::fs::read_to_string(w.t.0.join("records/doc.record")).unwrap();
    assert_eq!(w.batch("review", &id).0, 0);
    assert_eq!(w.batch("status", &id).0, 0);
    assert_eq!(std::fs::read_to_string(w.t.0.join("records/doc.record")).unwrap(), before);
}

#[test]
fn a_check_that_cannot_load_the_registry_leaves_the_folder_unchecked_since_the_last_one() {
    let w = World::new();
    w.check("validate", &[]);
    let at = w.record().last_checked_at.unwrap();
    std::fs::write(w.t.0.join("registry.txt"), "nonsense\n").unwrap();
    let (code, out) = w.check("validate", &[]);
    assert_eq!(code, 2, "{out}");
    let r = w.record();
    assert_eq!((r.status, r.last_checked_at.as_deref(), r.dangling), (CheckStatus::Unchecked, Some(at.as_str()), 0));
    assert!(w.card().contains(&format!("\"state\":\"unchecked\",\"since\":\"{at}\"")));
    // A command that is not a check changes nothing.
    std::fs::remove_file(w.t.0.join("records/doc.record")).unwrap();
    let (code, _) = w.check("backlinks", &["--all"]);
    assert_eq!(code, 2);
    assert!(!w.t.0.join("records/doc.record").exists());
}

#[test]
fn a_folder_that_cannot_be_read_is_unchecked() {
    let w = World::new();
    w.check("validate", &[]);
    std::fs::rename(w.t.0.join("maps"), w.t.0.join("moved")).unwrap();
    let (code, out) = w.check("validate", &[]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(w.record().status, CheckStatus::Unchecked);
}

#[test]
fn a_record_that_cannot_be_written_is_said_in_the_answer() {
    let w = World::new();
    w.t.write("records", "a file where the folder should be\n");
    let (code, out) = w.check("validate", &[]);
    assert_eq!(code, 0);
    assert!(out.contains("\"record_errors\":[\"doc:maps: "), "{out}");
}

#[test]
fn without_records_nothing_is_written_and_card_needs_both_options() {
    let w = World::new();
    assert_eq!(call(&["--registry", &w.p("registry.txt"), "--root", &w.root(), "validate"]).0, 0);
    assert!(!w.t.0.join("records").exists());
    assert_eq!(call(&["--root", &w.root(), "card"]).0, 2);
    assert_eq!(call(&["--records", &w.p("records"), "card"]).0, 2);
}

#[test]
fn times_and_details_are_written_as_read() {
    assert_eq!(time_utc(0), "1970-01-01T00:00:00Z");
    assert_eq!(time_utc(86_400 + 3_600 + 2 * 60 + 3), "1970-01-02T01:02:03Z");
    assert_eq!(detail_of("{\"ok\":false,\"error\":\"x\",\"detail\":\"a \\\"b\\\" c\\\\d\"}"), "a \"b\" c\\d");
    assert_eq!(detail_of("plain"), "plain");
}

#[test]
fn folders_of_one_kind_are_counted_together_unless_named() {
    let w = World::new();
    w.t.write("more/x.md", "[[doc/absent]]\n");
    w.t.write("named/y.md", "[[doc/absent-too]] [[doc/absent-three]]\n");
    let (registry, records, maps) = (w.p("registry.txt"), w.p("records"), w.root());
    let (more, named) = (format!("doc={}", w.p("more")), format!("doc/extra={}", w.p("named")));
    let args = ["--registry", &registry, "--records", &records, "--root", &maps, "--root", &more, "--root", &named];
    assert_eq!(call(&[&args[..], &["--out", &registry, "registry-build"]].concat()).0, 0);
    let (code, out) = call(&[&args[..], &["validate"]].concat());
    assert_eq!(code, 0, "{out}");
    assert_eq!(read_check_record(&w.t.0.join("records/doc.record")).dangling, 2, "{out}");
    let extra = read_check_record(&w.t.0.join("records/doc-extra.record"));
    assert_eq!((extra.folder.as_str(), extra.dangling), ("doc:extra", 2), "{out}");
    let (_, card) = call(&["--records", &records, "--root", &maps, "--root", &more, "--root", &named, "card"]);
    assert!(card.contains("\"folder\":\"doc:maps\"") && card.contains("\"folder\":\"doc:extra\""), "{card}");
    // One of the merged folders gone: that record is unchecked.
    std::fs::rename(w.t.0.join("more"), w.t.0.join("gone")).unwrap();
    assert_eq!(call(&[&args[..], &["validate"]].concat()).0, 0);
    assert_eq!(read_check_record(&w.t.0.join("records/doc.record")).status, CheckStatus::Unchecked);
}

#[test]
fn answering_a_batch_the_card_does_not_show_leaves_the_shown_one() {
    let w = World::new();
    w.t.write("maps/a/only.md", "# Only\n");
    w.t.write("maps/b/more.md", "[[doc/only]]\n");
    assert_eq!(call(&["--root", &w.root(), "--registry", &w.p("registry.txt"), "--out", &w.p("registry.txt"), "registry-build"]).0, 0);
    let (_, out) = w.propose();
    let shown = w.record().batch.expect("a batch").batch_id;
    let other = if shown == "b1" { "b2" } else { "b1" };
    assert!(out.contains(&format!("\"id\":\"{other}\"")), "{out}");
    assert_eq!(w.batch("approve", other).0, 0);
    assert_eq!(w.record().batch.map(|b| b.batch_id), Some(shown));
}

#[test]
fn a_refused_change_is_written_too() {
    let w = World::new();
    w.propose();
    let id = w.record().batch.expect("a batch").batch_id;
    std::fs::remove_file(w.t.0.join(format!("batches/{id}.batch"))).unwrap();
    assert_ne!(w.batch("change", &id).0, 0);
    assert!(w.record().batch.unwrap().refusal.is_some());
}

#[test]
fn a_page_that_cannot_be_read_leaves_its_folder_unchecked() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::new();
    let page = w.t.0.join("maps/a/from.md");
    std::fs::set_permissions(&page, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&page).is_ok() {
        return; // a user that can read anything (root): there is nothing unreadable to show
    }
    w.check("validate", &[]);
    assert_eq!(w.record().status, CheckStatus::Unchecked);
    w.propose();
    assert_eq!(w.record().status, CheckStatus::Unchecked);
}

#[test]
fn a_caller_named_twice_is_listed_once() {
    let w = World::new();
    w.check("validate", &["--old-callers", "note graph,note graph"]);
    assert!(w.card().contains("\"callers\":[\"note graph\"]"), "{}", w.card());
}

#[test]
fn a_batch_answer_leaves_a_folder_that_has_gone_since_the_check_unchecked() {
    let w = World::new();
    w.t.write("more/x.md", "[[doc/absent]]\n");
    let (registry, records, maps) = (w.p("registry.txt"), w.p("records"), w.root());
    let more = format!("doc={}", w.p("more"));
    let (batches, ledger) = (w.p("batches"), w.p("ledger.tsv"));
    let args = ["--registry", &registry, "--records", &records, "--batches", &batches, "--ledger", &ledger, "--root", &maps, "--root", &more];
    assert_eq!(call(&[&args[..], &["--out", &registry, "registry-build"]].concat()).0, 0);
    assert_eq!(call(&[&args[..], &["propose"]].concat()).0, 0);
    let id = w.record().batch.expect("a batch").batch_id;
    std::fs::rename(w.t.0.join("more"), w.t.0.join("gone")).unwrap();
    call(&[&args[..], &["--batch", &id, "change"]].concat());
    assert_eq!(w.record().status, CheckStatus::Unchecked);
}
