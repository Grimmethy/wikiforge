mod common;
use common::Tmp;
use std::path::PathBuf;
use wikilink::cli::run;
use wikilink::migrate::*;
use wikilink::propose::{propose, Proposals};
use wikilink::registry_build::build;
use wikilink::resolver::Roots;
use wikilink::{Kind, Registry};

/// Build a fixture that yields two due batches (one per basis) by writing two
/// batch files and seeding the ledger: three approved events per basis then a
/// proposed event for each batch. Basis "x" and "y" are independent so one
/// failure does not un-clean the other.
fn two_due_fixture() -> Fx {
    let f = fixture();
    // Two batch files, each with its own basis. The proposals reference pages
    // that exist in the fixture (docs/a.md and docs/b.md).
    // docs/a.md is "intro\nsee [[doc/guide|the guide]] and [[doc/guide]]\nend\n"
    // docs/b.md is "[[doc/guide#top]]\n"
    let b1 = Batch {
        id: "b1".into(),
        basis: "x".into(),
        proposals: vec![wikilink::propose::Proposal {
            page: "docs/a.md".into(),
            line: 2,
            link: "[[doc/guide]]".into(),
            reason: "only-page-of-that-name".into(),
            proposed: Some("doc/x/guide".into()),
            basis: "x".into(),
            alternatives: Vec::new(),
            before: Some("see [[doc/guide|the guide]] and [[doc/guide]]".into()),
            after: Some("see [[doc/x/guide|the guide]] and [[doc/x/guide]]".into()),
        }],
    };
    let b2 = Batch {
        id: "b2".into(),
        basis: "y".into(),
        proposals: vec![wikilink::propose::Proposal {
            page: "docs/b.md".into(),
            line: 1,
            link: "[[doc/guide#top]]".into(),
            reason: "only-page-of-that-name".into(),
            proposed: Some("doc/x/guide".into()),
            basis: "y".into(),
            alternatives: Vec::new(),
            before: Some("[[doc/guide#top]]".into()),
            after: Some("[[doc/x/guide#top]]".into()),
        }],
    };
    save_batch(&f.batches, &b1).unwrap();
    save_batch(&f.batches, &b2).unwrap();
    // Three clean approved events per basis, then a proposed event for each batch.
    for i in 0..3 {
        append_event(&f.ledger, &ev(10 + i, "approved", &format!("b1_old_{}", i), "x")).unwrap();
        append_event(&f.ledger, &ev(20 + i, "approved", &format!("b2_old_{}", i), "y")).unwrap();
    }
    append_event(&f.ledger, &ev(30, "proposed", "b1", "x")).unwrap();
    append_event(&f.ledger, &ev(30, "proposed", "b2", "y")).unwrap();
    f
}

struct Fx {
    t: Tmp,
    roots: Roots,
    reg: Registry,
    batches: PathBuf,
    ledger: PathBuf,
    copies: PathBuf,
}

fn fixture() -> Fx {
    let t = Tmp::new();
    t.write("docs/x/guide.md", "# G\n");
    t.write("docs/a.md", "intro\nsee [[doc/guide|the guide]] and [[doc/guide]]\nend\n");
    t.write("docs/b.md", "[[doc/guide#top]]\n");
    let mut roots = Roots::new();
    roots.add(Kind::Doc, t.0.join("docs"));
    let reg = build(&roots, None).registry;
    let (batches, ledger, copies) = (t.0.join("batches"), t.0.join("ledger.tsv"), t.0.join("copies"));
    Fx { t, roots, reg, batches, ledger, copies }
}

fn ev(at: u64, event: &str, batch: &str, basis: &str) -> Event {
    Event { at, event: event.into(), batch: batch.into(), basis: basis.into(), detail: String::new() }
}

fn propose_and_save(f: &Fx) -> Vec<Batch> {
    let p = propose(&f.reg, &f.roots);
    let (events, _) = read_events(&f.ledger);
    let (batches, _) = make_batches(&p, &events);
    for b in &batches {
        save_batch(&f.batches, b).unwrap();
        append_event(&f.ledger, &ev(1, "proposed", &b.id, &b.basis)).unwrap();
    }
    batches
}

fn read(f: &Fx, rel: &str) -> String {
    std::fs::read_to_string(f.t.0.join(rel)).unwrap()
}

#[test]
fn batches_are_one_per_basis_with_ids_that_continue_and_the_rest_apart() {
    let t = Tmp::new();
    t.write("docs/x/guide.md", "# G\n");
    t.write("docs/p/note.md", "# n\n");
    t.write("docs/q/note.md", "# n\n");
    t.write("docs/p/user.md", "[[doc/guide]] [[note]] [[nothing]]\n");
    t.write("docs/z/user.md", "[[note]]\n");
    let mut roots = Roots::new();
    roots.add(Kind::Doc, t.0.join("docs"));
    let reg = build(&roots, None).registry;
    let p: Proposals = propose(&reg, &roots);
    let (batches, rest) = make_batches(&p, &[]);
    let got: Vec<(&str, &str, usize)> = batches.iter().map(|b| (b.id.as_str(), b.basis.as_str(), b.proposals.len())).collect();
    assert_eq!(got, vec![("b1", "only-page-of-that-name", 1), ("b2", "same-folder", 1)]);
    assert_eq!(rest.len(), 2, "the no-page and the several-pages links need a person");
    let (more, _) = make_batches(&p, &[ev(1, "proposed", "b1", "x"), ev(1, "proposed", "b2", "x")]);
    assert_eq!(more[0].id, "b3");
}

#[test]
fn a_batch_file_reads_back_the_same_even_with_tabs_newlines_and_backslashes() {
    let f = fixture();
    let mut b = propose_and_save(&f).remove(0);
    b.proposals[0].before = Some("a\tb\\c\r".to_string());
    b.proposals[0].after = Some("x\ty\\n".to_string());
    save_batch(&f.batches, &b).unwrap();
    let back = load_batch(&f.batches, &b.id).unwrap();
    assert_eq!(back.id, b.id);
    assert_eq!(back.basis, b.basis);
    assert_eq!(back.proposals[0].before, b.proposals[0].before);
    assert_eq!(back.proposals[0].after, b.proposals[0].after);
    assert_eq!((back.proposals[0].page.as_str(), back.proposals[0].line), (b.proposals[0].page.as_str(), b.proposals[0].line));
}

#[test]
fn a_missing_a_traversing_or_a_broken_batch_is_refused() {
    let f = fixture();
    assert_eq!(load_batch(&f.batches, "b9").unwrap_err().code(), "batch-missing");
    assert_eq!(load_batch(&f.batches, "../x").unwrap_err().code(), "batch-missing");
    assert_eq!(load_batch(&f.batches, "").unwrap_err().exit_code(), 2);
    std::fs::create_dir_all(&f.batches).unwrap();
    std::fs::write(f.batches.join("bad.batch"), "nonsense\n").unwrap();
    let e = load_batch(&f.batches, "bad").unwrap_err();
    assert_eq!((e.code(), e.exit_code()), ("batch-unreadable", 1));
    std::fs::write(f.batches.join("bad2.batch"), "B\tbad2\tx\nP\tonly\tthree\n").unwrap();
    assert_eq!(load_batch(&f.batches, "bad2").unwrap_err().code(), "batch-unreadable");
}

#[test]
fn the_ledger_only_grows_and_skips_and_counts_a_bad_line() {
    let f = fixture();
    assert_eq!(read_events(&f.ledger), (vec![], 0));
    append_event(&f.ledger, &Event { at: 5, event: "proposed".into(), batch: "b1".into(), basis: "s".into(), detail: "a\tb\nc".into() }).unwrap();
    append_event(&f.ledger, &ev(6, "approved", "b1", "s")).unwrap();
    let mut text = std::fs::read_to_string(&f.ledger).unwrap();
    assert_eq!(text.lines().count(), 2);
    text.push_str("garbage line\n");
    std::fs::write(&f.ledger, &text).unwrap();
    append_event(&f.ledger, &ev(7, "applied", "b1", "s")).unwrap();
    let (events, bad) = read_events(&f.ledger);
    assert_eq!(bad, 1);
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].detail, "a\tb\nc");
    assert_eq!(std::fs::read_to_string(&f.ledger).unwrap().lines().count(), 4);
    assert_eq!(append_event(&f.t.0.join("no/such/dir/l.tsv"), &ev(1, "x", "b", "s")).unwrap_err().exit_code(), 1);
}

#[test]
fn clean_batches_count_in_a_row_per_basis_and_a_change_sets_it_back_to_zero() {
    let evs = vec![ev(1, "approved", "b1", "s"), ev(2, "approved", "b2", "s"), ev(3, "approved", "b3", "t"), ev(4, "applied", "b1", "s")];
    let c = clean_counts(&evs);
    assert_eq!((c["s"], c["t"]), (2, 1));
    let mut more = evs.clone();
    more.push(ev(5, "changed", "b4", "s"));
    more.push(ev(6, "approved", "b5", "s"));
    let c = clean_counts(&more);
    assert_eq!((c["s"], c["t"]), (1, 1));
}

#[test]
fn a_batch_is_not_applied_until_it_is_approved_and_nothing_is_written_before() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    let before_a = read(&f, "docs/a.md");
    let e = apply(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 10).unwrap_err();
    assert_eq!((e.code(), e.exit_code()), ("not-approved", 2));
    assert_eq!(read(&f, "docs/a.md"), before_a);
    assert!(!f.copies.exists());
    append_event(&f.ledger, &ev(2, "changed", &b.id, &b.basis)).unwrap();
    assert_eq!(apply(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 10).unwrap_err().code(), "not-approved");
}

#[test]
fn an_approved_batch_rewrites_only_its_lines_after_saving_the_originals_and_the_new_text() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    append_event(&f.ledger, &ev(2, "approved", &b.id, &b.basis)).unwrap();
    let out = apply(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 10).unwrap();
    assert_eq!((out.links, out.pages), (3, 2));
    assert!(out.stale.is_empty());
    assert_eq!(read(&f, "docs/a.md"), "intro\nsee [[doc/x/guide|the guide]] and [[doc/x/guide]]\nend\n");
    assert_eq!(read(&f, "docs/b.md"), "[[doc/x/guide#top]]\n");
    assert_eq!(read(&f, "copies/b1/before/doc/a.md"), "intro\nsee [[doc/guide|the guide]] and [[doc/guide]]\nend\n");
    assert_eq!(read(&f, "copies/b1/after/doc/a.md"), read(&f, "docs/a.md"));
    assert_eq!(read(&f, "docs/x/guide.md"), "# G\n");
    let (events, _) = read_events(&f.ledger);
    assert_eq!(events.last().unwrap().event, "applied");
    assert_eq!(apply(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 11).unwrap_err().code(), "already-applied");
}

#[test]
fn a_line_that_changed_since_the_proposal_is_left_alone_and_listed() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    append_event(&f.ledger, &ev(2, "approved", &b.id, &b.basis)).unwrap();
    std::fs::write(f.t.0.join("docs/a.md"), "intro\nsee [[doc/guide|the guide]] edited by hand\nend\n").unwrap();
    let out = apply(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 10).unwrap();
    assert_eq!(out.stale, vec![("doc/a.md".to_string(), 2)]);
    assert_eq!((out.links, out.pages), (1, 1));
    assert_eq!(read(&f, "docs/a.md"), "intro\nsee [[doc/guide|the guide]] edited by hand\nend\n");
    assert!(!f.t.0.join("copies/b1/before/doc/a.md").exists());
    assert_eq!(read(&f, "docs/b.md"), "[[doc/x/guide#top]]\n");
}

#[test]
fn when_a_copy_cannot_be_made_no_page_is_written() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    append_event(&f.ledger, &ev(2, "approved", &b.id, &b.basis)).unwrap();
    std::fs::write(&f.copies, "a file where the copy folder should go").unwrap();
    let before = (read(&f, "docs/a.md"), read(&f, "docs/b.md"));
    let e = apply(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 10).unwrap_err();
    assert_eq!((e.code(), e.exit_code()), ("copy-failed", 1));
    assert_eq!((read(&f, "docs/a.md"), read(&f, "docs/b.md")), before);
    assert_ne!(read_events(&f.ledger).0.last().unwrap().event, "applied");
}

#[test]
fn restore_puts_the_original_back_unless_the_page_was_edited_since() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    assert_eq!(restore(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 9).unwrap_err().code(), "not-applied");
    let (orig_a, orig_b) = (read(&f, "docs/a.md"), read(&f, "docs/b.md"));
    append_event(&f.ledger, &ev(2, "approved", &b.id, &b.basis)).unwrap();
    apply(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 10).unwrap();
    let applied_b = read(&f, "docs/b.md");
    std::fs::write(f.t.0.join("docs/b.md"), format!("{applied_b}added later\n")).unwrap();
    let r = restore(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 11).unwrap();
    assert_eq!(r.pages, 1);
    assert_eq!(r.changed_since, vec!["doc/b.md".to_string()]);
    assert_eq!(read(&f, "docs/a.md"), orig_a);
    assert_ne!(read(&f, "docs/b.md"), orig_b);
    assert_eq!(read_events(&f.ledger).0.last().unwrap().event, "restored");
}

#[test]
fn three_clean_batches_of_a_basis_let_the_next_one_apply_by_itself_and_a_change_stops_it() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    for i in 0..3 {
        append_event(&f.ledger, &ev(10 + i, "approved", &format!("old{i}"), &b.basis)).unwrap();
    }
    let (events, _) = read_events(&f.ledger);
    assert_eq!(due_batches(&f.batches, &events), vec![b.id.clone()]);
    let out = apply(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 20).unwrap();
    assert_eq!(out.links, 3);
    let (events, _) = read_events(&f.ledger);
    assert!(due_batches(&f.batches, &events).is_empty(), "an applied batch is not due again");
    let g = fixture();
    let b2 = propose_and_save(&g).remove(0);
    for i in 0..3 {
        append_event(&g.ledger, &ev(10 + i, "approved", &format!("old{i}"), &b2.basis)).unwrap();
    }
    append_event(&g.ledger, &ev(14, "changed", "old3", &b2.basis)).unwrap();
    let (events, _) = read_events(&g.ledger);
    assert!(due_batches(&g.batches, &events).is_empty());
    assert_eq!(apply(&g.roots, &g.batches, &g.ledger, &g.copies, &b2.id, 20).unwrap_err().code(), "not-approved");
}

#[test]
fn two_clean_batches_are_not_enough() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    for i in 0..2 {
        append_event(&f.ledger, &ev(10 + i, "approved", &format!("old{i}"), &b.basis)).unwrap();
    }
    let (events, _) = read_events(&f.ledger);
    assert!(due_batches(&f.batches, &events).is_empty());
    assert_eq!(apply(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 20).unwrap_err().code(), "not-approved");
}

#[test]
fn status_lists_the_counts_the_states_and_the_unreadable_lines() {
    let evs = vec![ev(1, "proposed", "b1", "s"), ev(2, "approved", "b1", "s"), ev(3, "proposed", "b2", "s"), ev(4, "approved", "b9", "s"), ev(5, "approved", "b8", "s")];
    let j = status_json(&evs, 2);
    assert!(j.contains("\"clean_batches\":[{\"basis\":\"s\",\"clean\":3,\"auto\":true}]"), "{j}");
    assert!(j.contains("{\"batch\":\"b1\",\"state\":\"approved\"}") && j.contains("{\"batch\":\"b2\",\"state\":\"proposed\"}"), "{j}");
    assert!(j.contains("\"unreadable_ledger_lines\":2"), "{j}");
}

fn args(f: &Fx, words: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = vec!["--batches".into(), f.batches.display().to_string(), "--ledger".into(), f.ledger.display().to_string(), "--copy-root".into(), f.copies.display().to_string(), "--root".into(), format!("doc={}", f.t.0.join("docs").display())];
    v.extend(words.iter().map(|s| s.to_string()));
    v
}

#[test]
fn the_whole_loop_runs_through_the_command_line() {
    let f = fixture();
    let reg = f.t.0.join("reg.txt").display().to_string();
    std::fs::write(&reg, f.reg.to_text()).unwrap();
    let (code, ans) = run(&args(&f, &["--registry", &reg, "propose"]));
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"batches\":[{\"id\":\"b1\",\"basis\":\"only-page-of-that-name\",\"links\":3}],\"needs_a_person\":0}"), "{ans}");
    let (code, ans) = run(&args(&f, &["--batch", "b1", "review"]));
    assert_eq!(code, 0);
    assert!(ans.contains("\"links\":3") && ans.contains("\"before\":\"see [[doc/guide|the guide]] and [[doc/guide]]\""), "{ans}");
    let (code, ans) = run(&args(&f, &["--batch", "b1", "apply"]));
    assert_eq!((code, ans.contains("\"error\":\"not-approved\"")), (2, true));
    let (code, ans) = run(&args(&f, &["--batch", "b1", "approve"]));
    assert_eq!((code, ans.contains("\"clean_in_a_row\":1")), (0, true), "{ans}");
    let (code, ans) = run(&args(&f, &["--batch", "b1", "apply"]));
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"links\":3,\"pages\":2,\"stale\":[]"), "{ans}");
    let (code, ans) = run(&args(&f, &["status"]));
    assert!(code == 0 && ans.contains("{\"batch\":\"b1\",\"state\":\"applied\"}"), "{ans}");
    let (code, ans) = run(&args(&f, &["--batch", "b1", "restore"]));
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"pages\":2"), "{ans}");
    assert_eq!(read(&f, "docs/b.md"), "[[doc/guide#top]]\n");
}

#[test]
fn change_resets_the_count_and_auto_apply_applies_the_due_batches() {
    let f = fixture();
    let reg = f.t.0.join("reg.txt").display().to_string();
    std::fs::write(&reg, f.reg.to_text()).unwrap();
    run(&args(&f, &["--registry", &reg, "propose"]));
    for i in 0..3 {
        append_event(&f.ledger, &ev(10 + i, "approved", &format!("old{i}"), "only-page-of-that-name")).unwrap();
    }
    let (code, ans) = run(&args(&f, &["auto-apply"]));
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"applied\":[{\"batch\":\"b1\",\"links\":3,\"pages\":2"), "{ans}");
    let (code, ans) = run(&args(&f, &["--batch", "b1", "change", "--note", "wrong\tpage"]));
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"clean_in_a_row\":0"), "{ans}");
    let (code, ans) = run(&args(&f, &["auto-apply"]));
    assert_eq!((code, ans), (0, "{\"ok\":true,\"applied\":[]}".to_string()));
}

#[test]
fn command_line_problems_have_their_codes() {
    let f = fixture();
    let reg = f.t.0.join("reg.txt").display().to_string();
    std::fs::write(&reg, f.reg.to_text()).unwrap();
    let docs = format!("doc={}", f.t.0.join("docs").display());
    let (code, ans) = run(&["--root".into(), docs.clone(), "--batches".into(), f.batches.display().to_string(), "status".into()]);
    assert_eq!((code, ans.contains("--ledger")), (2, true));
    let (code, ans) = run(&["--ledger".into(), f.ledger.display().to_string(), "approve".into()]);
    assert_eq!((code, ans.contains("--batches")), (2, true));
    let (code, ans) = run(&args(&f, &["approve"]));
    assert_eq!((code, ans.contains("--batch <id>")), (2, true));
    let (code, ans) = run(&args(&f, &["--batch", "b7", "approve"]));
    assert_eq!((code, ans.contains("batch-missing")), (2, true));
    let (code, ans) = run(&["--registry".into(), reg.clone(), "--root".into(), docs.clone(), "--batches".into(), f.batches.display().to_string(), "propose".into()]);
    assert_eq!((code, ans.contains("go together")), (2, true));
    run(&args(&f, &["--registry", &reg, "propose"]));
    let (code, ans) = run(&args(&f, &["--batch", "b1", "apply", "extra"]));
    assert_eq!((code, ans.contains("usage")), (2, true));
    let (code, _) = run(&["--ledger".into(), f.ledger.display().to_string(), "--batches".into(), f.batches.display().to_string(), "--batch".into(), "b1".into(), "apply".into()]);
    assert_eq!(code, 2);
}

#[test]
fn a_batch_a_person_marked_not_clean_is_not_applied_by_itself_even_when_the_basis_is_due() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    append_event(&f.ledger, &ev(5, "changed", &b.id, &b.basis)).unwrap();
    for i in 0..3 {
        append_event(&f.ledger, &ev(10 + i, "approved", &format!("later{i}"), &b.basis)).unwrap();
    }
    assert_eq!(apply(&f.roots, &f.batches, &f.ledger, &f.copies, &b.id, 20).unwrap_err().code(), "not-approved");
}

#[test]
fn a_batch_id_that_climbs_out_of_the_folder_is_refused_even_when_a_file_is_there() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    std::fs::copy(f.batches.join(format!("{}.batch", b.id)), f.t.0.join("outside.batch")).unwrap();
    assert_eq!(load_batch(&f.batches, "../outside").unwrap_err().code(), "batch-missing");
    assert_eq!(load_batch(&f.batches, "sub/../b1").unwrap_err().code(), "batch-missing");
}

#[test]
fn a_proposed_batch_whose_file_is_gone_is_not_due() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    for i in 0..3 {
        append_event(&f.ledger, &ev(10 + i, "approved", &format!("old{i}"), &b.basis)).unwrap();
    }
    std::fs::remove_file(f.batches.join(format!("{}.batch", b.id))).unwrap();
    let (events, _) = read_events(&f.ledger);
    assert!(due_batches(&f.batches, &events).is_empty());
}

#[test]
fn approving_a_batch_the_ledger_never_proposed_is_refused() {
    let f = fixture();
    let b = propose_and_save(&f).remove(0);
    let mut orphan = b.clone();
    orphan.id = "b77".to_string();
    save_batch(&f.batches, &orphan).unwrap();
    let (code, ans) = run(&args(&f, &["--batch", "b77", "approve"]));
    assert_eq!((code, ans.contains("not in the ledger")), (2, true), "{ans}");
    assert!(!read_events(&f.ledger).0.iter().any(|e| e.event == "approved"));
}

#[test]
fn auto_apply_returns_partial_results_when_a_later_batch_fails() {
    let f = two_due_fixture();
    // Corrupt the second batch file so the second apply fails with batch-unreadable.
    std::fs::write(f.batches.join("b2.batch"), "nonsense\n").unwrap();
    let (code, ans) = run(&args(&f, &["auto-apply"]));
    // Exit 1 because a batch failed.
    assert_eq!(code, 1, "{ans}");
    assert!(ans.contains("\"ok\":false"), "{ans}");
    // Both entries are inside the `applied` array: b1's success AND b2's error body.
    assert!(ans.contains("\"applied\":[{"), "{ans}");
    // b1's success entry is present.
    assert!(ans.contains("\"batch\":\"b1\""), "{ans}");
    assert!(ans.contains("\"pages\":1"), "{ans}");
    // b2's error body is also inside `applied`.
    assert!(ans.contains("\"batch\":\"b2\""), "{ans}");
    assert!(ans.contains("\"error\":\"batch-unreadable\""), "{ans}");
    // The ledger records b1 as applied (the side effect that happened before b2 failed).
    let (events, _) = read_events(&f.ledger);
    assert!(events.iter().any(|e| e.event == "applied" && e.batch == "b1"), "{:?}", events);
}

fn args(f: &Fx, words: &[&str]) -> Vec<String> {
    let mut a = vec![
        "--registry".into(),
        f.t.0.join("registry.tsv").display().to_string(),
        "--root".into(), format!("doc={}", f.t.0.join("docs").display()),
        "--batches".into(), f.batches.display().to_string(),
        "--ledger".into(), f.ledger.display().to_string(),
        "--copy-root".into(), f.copies.display().to_string(),
    ];
    a.extend(words.iter().map(|s| s.to_string()));
    a
}
