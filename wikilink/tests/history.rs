mod common;
use common::Tmp;
use wikilink::cli::run;
use wikilink::history::{note_ok, read, Kind};

struct World {
    t: Tmp,
}

impl World {
    /// docs: alpha (open), beta (closed), gamma; packages under packages/.
    fn new() -> World {
        let t = Tmp::new();
        t.write("docs/alpha.md", "---\ntrust: open\n---\n# Alpha\nalpha body\n");
        t.write("docs/beta.md", "# Beta\nbeta body\n");
        t.write("docs/gamma.md", "# Gamma\ngamma body\n");
        let w = World { t };
        let (code, ans) = w.run(&["--out", &w.reg(), "registry-build"]);
        assert_eq!(code, 0, "{ans}");
        w
    }

    fn reg(&self) -> String {
        self.t.0.join("reg.txt").display().to_string()
    }

    fn run(&self, tail: &[&str]) -> (i32, String) {
        let mut args = vec!["--root".to_string(), format!("doc={}", self.t.0.join("docs").display())];
        args.extend(tail.iter().map(|s| s.to_string()));
        run(&args)
    }

    fn call(&self, tail: &[&str]) -> (i32, String) {
        let (reg, folder) = (self.reg(), self.t.0.join("packages").display().to_string());
        let mut args = vec!["--registry", reg.as_str(), "--packages", folder.as_str(), "--profession", "developer"];
        args.extend_from_slice(tail);
        self.run(&args)
    }

    fn ok(&self, tail: &[&str]) -> String {
        let (code, ans) = self.call(tail);
        assert_eq!(code, 0, "{tail:?}: {ans}");
        ans
    }

    fn add(&self, slug: &str) -> String {
        self.ok(&["--by", "system", "--reason", "needed-for-work", "--note", "The task named it.", "package-add", slug])
    }

    fn history(&self) -> String {
        std::fs::read_to_string(self.t.0.join("packages/developer.history")).unwrap_or_default()
    }

    /// (event, slug, who, reason, note) of every line.
    fn events(&self) -> Vec<(Kind, String, String, String, String)> {
        let (events, bad) = read(&self.t.0.join("packages/developer.history")).unwrap();
        assert_eq!(bad, 0);
        assert!(events.iter().all(|e| e.at > 1_700_000_000), "{events:?}");
        events.into_iter().map(|e| (e.kind, e.slug.to_string(), e.who, e.reason, e.note)).collect()
    }
}

fn row(kind: Kind, slug: &str, who: &str, reason: &str, note: &str) -> (Kind, String, String, String, String) {
    (kind, slug.to_string(), who.to_string(), reason.to_string(), note.to_string())
}

#[test]
fn every_kind_of_event_is_appended_with_who_and_why() {
    let w = World::new();
    w.add("doc/alpha");
    w.ok(&["--source", "chat", "package-load"]);
    let opened = w.ok(&["--source", "worker", "package-open", "doc/gamma"]);
    assert!(opened.contains("gamma body") && opened.ends_with(",\"recorded\":true}"), "{opened}");
    w.ok(&["--source", "terminal", "package-cite", "doc/alpha"]);
    w.ok(&["--by", "person", "--note", "Out of date.", "package-remove", "doc/alpha"]);
    assert_eq!(
        w.events(),
        vec![
            row(Kind::Added, "doc/alpha", "system", "needed-for-work", "The task named it."),
            row(Kind::Listed, "doc/alpha", "chat", "", ""),
            row(Kind::Opened, "doc/gamma", "worker", "", ""),
            row(Kind::Cited, "doc/alpha", "terminal", "", ""),
            row(Kind::Removed, "doc/alpha", "person", "", "Out of date."),
        ]
    );
}

#[test]
fn an_add_without_who_why_or_a_sentence_is_refused_and_nothing_is_written() {
    let w = World::new();
    let full = [("--by", "person"), ("--reason", "owner-request"), ("--note", "Because.")];
    for missing in ["--by", "--reason", "--note"] {
        let mut args: Vec<&str> = full.iter().filter(|(f, _)| *f != missing).flat_map(|(f, v)| [*f, *v]).collect();
        args.extend(["package-add", "doc/alpha"]);
        let (code, ans) = w.call(&args);
        assert_eq!(code, 2, "{missing}: {ans}");
        assert!(ans.contains(missing), "{ans}");
    }
    for (flag, bad) in [("--by", "robot"), ("--reason", "because"), ("--note", "  "), ("--note", "two\nlines"), ("--note", "a\tb")] {
        let mut args: Vec<&str> = full.iter().filter(|(f, _)| *f != flag).flat_map(|(f, v)| [*f, *v]).collect();
        args.extend([flag, bad, "package-add", "doc/alpha"]);
        let (code, ans) = w.call(&args);
        assert_eq!(code, 2, "{flag} {bad:?}: {ans}");
    }
    assert!(!w.t.0.join("packages").exists());
}

#[test]
fn a_load_open_or_cite_needs_to_say_where_it_comes_from() {
    let w = World::new();
    w.add("doc/alpha");
    for tail in [&["package-load"][..], &["package-open", "doc/alpha"], &["package-cite", "doc/alpha"]] {
        let (code, ans) = w.call(tail);
        assert_eq!(code, 2, "{tail:?}: {ans}");
        assert!(ans.contains("--source is required"), "{ans}");
        let mut args = vec!["--source", "email"];
        args.extend_from_slice(tail);
        assert_eq!(w.call(&args).0, 2);
    }
    assert_eq!(w.events().len(), 1);
}

#[test]
fn an_add_that_cannot_be_recorded_is_refused_with_the_reason() {
    let w = World::new();
    w.add("doc/beta");
    std::fs::remove_file(w.t.0.join("packages/developer.history")).unwrap();
    std::fs::create_dir(w.t.0.join("packages/developer.history")).unwrap();
    let (code, ans) = w.call(&["--by", "person", "--reason", "owner-request", "--note", "Because.", "package-add", "doc/alpha"]);
    assert_eq!(code, 1, "{ans}");
    assert!(ans.contains("\"error\":\"write-failed\"") && ans.contains("developer.history") && ans.contains("\"detail\":"), "{ans}");
    assert_eq!(std::fs::read_to_string(w.t.0.join("packages/developer.package")).unwrap(), "page\tdoc/beta\n");
    // A removal is refused the same way; no temporary file is left.
    assert_eq!(w.call(&["package-remove", "doc/beta"]).0, 1);
    let left: Vec<String> = std::fs::read_dir(w.t.0.join("packages")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).filter(|n| n.contains("tmp")).collect();
    assert!(left.is_empty(), "{left:?}");
    // A chat still gets its pages, and is told the listing was not recorded.
    let loaded = w.ok(&["--source", "chat", "package-load"]);
    assert!(loaded.contains("\"title\":\"Beta\"") && loaded.contains("\"recorded\":false,\"record_error\":{\"ok\":false,\"error\":\"write-failed\""), "{loaded}");
    let opened = w.ok(&["--source", "chat", "package-open", "doc/beta"]);
    assert!(opened.contains("beta body") && opened.contains("\"recorded\":false"), "{opened}");
    assert_eq!(w.call(&["--source", "chat", "package-cite", "doc/beta"]).0, 1);
}

#[test]
fn what_did_not_happen_is_not_recorded() {
    let w = World::new();
    // A load of a profession with no pages creates nothing.
    w.ok(&["--source", "chat", "package-load"]);
    assert!(!w.t.0.join("packages").exists());
    w.add("doc/alpha");
    w.add("doc/alpha");
    w.ok(&["package-remove", "doc/beta"]);
    assert_eq!(w.call(&["--source", "chat", "package-open", "doc/nope"]).0, 1);
    assert_eq!(w.call(&["--source", "chat", "package-cite", "doc/nope"]).0, 1);
    std::fs::remove_file(w.t.0.join("docs/alpha.md")).unwrap();
    w.ok(&["--source", "chat", "package-load"]);
    assert_eq!(w.events().len(), 1, "{:?}", w.events());
}

#[test]
fn a_reader_without_access_opens_no_text() {
    let w = World::new();
    let ans = w.ok(&["--source", "chat", "--reader", "none", "package-open", "doc/beta"]);
    assert!(!ans.contains("beta body") && ans.contains("\"restricted\":true"), "{ans}");
}

#[test]
fn no_load_carries_the_history() {
    let w = World::new();
    w.add("doc/alpha");
    let loaded = w.ok(&["--source", "chat", "package-load"]);
    assert!(!loaded.contains("The task named it.") && !loaded.contains("needed-for-work"), "{loaded}");
    assert!(!w.history().is_empty());
}

#[test]
fn the_report_counts_each_page_and_names_the_unused_and_the_missing_without_changing_anything() {
    let w = World::new();
    w.add("doc/alpha");
    w.add("doc/beta");
    w.ok(&["--source", "chat", "package-load"]);
    w.ok(&["--source", "chat", "package-load"]);
    w.ok(&["--source", "chat", "package-open", "doc/alpha"]);
    w.ok(&["--source", "chat", "package-cite", "doc/alpha"]);
    w.ok(&["--source", "chat", "package-open", "doc/gamma"]);
    let mut history = w.history();
    history.push_str("not an event\n");
    w.t.write("packages/developer.history", &history);
    let at = read(&w.t.0.join("packages/developer.history")).unwrap().0[1].at;
    let report = w.ok(&["package-report"]);
    let added = |n: &str| format!("\"slug\":\"doc/{n}\",\"in_package\":true,\"added\":1,\"removed\":0,\"listed\":2");
    assert!(report.starts_with("{\"ok\":true,\"profession\":\"developer\",\"unreadable_lines\":1,"), "{report}");
    assert!(report.contains(&format!("{},\"opened\":1,\"cited\":1", added("alpha"))), "{report}");
    assert!(report.contains(&format!("{},\"opened\":0,\"cited\":0,\"last_added\":{{\"at\":{at},\"by\":\"system\",\"reason\":\"needed-for-work\",\"note\":\"The task named it.\"}}", added("beta"))), "{report}");
    assert!(report.contains("\"slug\":\"doc/gamma\",\"in_package\":false,\"added\":0,\"removed\":0,\"listed\":0,\"opened\":1,\"cited\":0,\"last_added\":null"), "{report}");
    assert!(report.ends_with("\"unused\":[\"doc/beta\"],\"missing\":[\"doc/gamma\"]}"), "{report}");
    assert_eq!(w.history(), history);
    // Removing keeps the history.
    w.ok(&["package-remove", "doc/beta"]);
    let report = w.ok(&["package-report"]);
    assert!(report.contains("\"slug\":\"doc/beta\",\"in_package\":false,\"added\":1,\"removed\":1,\"listed\":2"), "{report}");
    assert!(report.contains("\"unused\":[],"), "{report}");
}

#[test]
fn a_cut_off_last_line_does_not_swallow_the_next_event() {
    let w = World::new();
    w.add("doc/alpha");
    let mut history = w.history();
    history.push_str("123\tadded\tdoc/b");
    w.t.write("packages/developer.history", &history);
    w.ok(&["--source", "chat", "package-cite", "doc/alpha"]);
    let (events, bad) = read(&w.t.0.join("packages/developer.history")).unwrap();
    assert_eq!((events.len(), bad), (2, 1));
}

#[test]
fn a_note_is_one_line_of_text() {
    assert!(note_ok("One sentence."));
    for bad in ["", " ", "a\rb", "a\nb", "a\tb"] {
        assert!(!note_ok(bad), "{bad:?}");
    }
}
