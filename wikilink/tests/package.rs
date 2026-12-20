mod common;
use common::Tmp;
use wikilink::cli::run;
use wikilink::package::{summary_of, Package};

struct World {
    t: Tmp,
}

impl World {
    fn new() -> World {
        let t = Tmp::new();
        t.write("docs/alpha.md", "---\nsummary: \"What alpha is\"\ntrust: open\n---\n# Alpha\nbody text of alpha\n");
        t.write("docs/beta.md", "# Beta\n\n```\ncode first\n```\n<!-- note -->\nThe first plain line of beta.\nsecond line\n");
        let w = World { t };
        let (code, ans) = w.call(&["--out", &w.reg(), "registry-build"], false);
        assert_eq!(code, 0, "{ans}");
        w
    }

    fn reg(&self) -> String {
        self.t.0.join("reg.txt").display().to_string()
    }

    fn call(&self, tail: &[&str], registry: bool) -> (i32, String) {
        let mut args = vec!["--root".to_string(), format!("doc={}", self.t.0.join("docs").display())];
        if registry {
            args.extend(["--registry".to_string(), self.reg()]);
        }
        args.extend(tail.iter().map(|s| s.to_string()));
        run(&args)
    }

    fn package(&self, profession: &str, tail: &[&str]) -> (i32, String) {
        let folder = self.t.0.join("packages").display().to_string();
        let mut args = vec!["--packages", folder.as_str(), "--profession", profession];
        args.extend_from_slice(tail);
        // These tests are about the package, not who asked: an addition says a person did, a load that it was a chat.
        if tail.contains(&"package-add") {
            args.extend(["--by", "person", "--reason", "owner-request", "--note", "For the work."]);
        }
        if tail.contains(&"package-load") {
            args.extend(["--source", "chat"]);
        }
        self.call(&args, true)
    }

    fn file(&self, profession: &str) -> String {
        std::fs::read_to_string(self.t.0.join(format!("packages/{profession}.package"))).unwrap()
    }
}

#[test]
fn a_load_gives_titles_and_summaries_of_the_added_pages_and_no_text() {
    let w = World::new();
    for slug in ["doc/beta", "doc/alpha"] {
        let (code, ans) = w.package("developer", &["package-add", slug]);
        assert_eq!(code, 0, "{ans}");
        assert!(ans.contains("\"added\":true"), "{ans}");
    }
    let (code, ans) = w.package("developer", &["package-load"]);
    assert_eq!(code, 0, "{ans}");
    assert_eq!(
        ans,
        "{\"ok\":true,\"profession\":\"developer\",\"skill\":null,\"rules\":[],\"unreadable\":0,\"recorded\":true,\"pages\":[\
{\"slug\":\"doc/beta\",\"readable\":true,\"title\":\"Beta\",\"summary\":\"The first plain line of beta.\",\"trust\":\"closed\",\"restricted\":false},\
{\"slug\":\"doc/alpha\",\"readable\":true,\"title\":\"Alpha\",\"summary\":\"What alpha is\",\"trust\":\"open\",\"restricted\":false}]}"
    );
}

#[test]
fn a_reader_without_access_gets_no_summary_of_a_closed_page() {
    let w = World::new();
    w.package("developer", &["package-add", "doc/beta"]);
    w.package("developer", &["package-add", "doc/alpha"]);
    let (code, ans) = w.package("developer", &["--reader", "none", "package-load"]);
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"title\":\"Beta\",\"summary\":\"\",\"trust\":\"closed\",\"restricted\":true"), "{ans}");
    assert!(ans.contains("\"summary\":\"What alpha is\""), "{ans}");
    assert!(!ans.contains("plain line of beta"), "{ans}");
}

#[test]
fn adding_twice_keeps_one_entry_and_remove_takes_only_that_page() {
    let w = World::new();
    w.package("developer", &["package-add", "doc/alpha"]);
    w.package("developer", &["package-add", "doc/beta"]);
    let (_, again) = w.package("developer", &["package-add", "doc/alpha"]);
    assert!(again.contains("\"added\":false,\"pages\":2"), "{again}");
    let (code, gone) = w.package("developer", &["package-remove", "doc/alpha"]);
    assert_eq!(code, 0);
    assert!(gone.contains("\"removed\":true,\"pages\":1"), "{gone}");
    assert_eq!(w.file("developer"), "page\tdoc/beta\n");
    let (code, none) = w.package("developer", &["package-remove", "doc/alpha"]);
    assert_eq!(code, 0);
    assert!(none.contains("\"removed\":false,\"pages\":1"), "{none}");
}

#[test]
fn an_alias_counts_as_its_page() {
    let w = World::new();
    let mut reg = std::fs::read_to_string(w.reg()).unwrap();
    reg.push_str("A\tdoc/old-alpha\tdoc/alpha\n");
    std::fs::write(w.reg(), reg).unwrap();
    w.package("developer", &["package-add", "doc/old-alpha"]);
    assert_eq!(w.file("developer"), "page\tdoc/alpha\n");
    let (_, again) = w.package("developer", &["package-add", "doc/alpha"]);
    assert!(again.contains("\"added\":false"), "{again}");
    let (_, gone) = w.package("developer", &["package-remove", "doc/old-alpha"]);
    assert!(gone.contains("\"removed\":true,\"pages\":0"), "{gone}");
}

#[test]
fn a_listed_page_that_cannot_be_read_shows_as_unreadable_and_can_be_removed() {
    let w = World::new();
    w.package("developer", &["package-add", "doc/alpha"]);
    w.package("developer", &["package-add", "doc/beta"]);
    std::fs::remove_file(w.t.0.join("docs/alpha.md")).unwrap();
    let (code, ans) = w.package("developer", &["package-load"]);
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"unreadable\":1,"), "{ans}");
    assert!(ans.contains("{\"slug\":\"doc/alpha\",\"readable\":false,\"error\":\"page-missing\"}"), "{ans}");
    assert!(ans.contains("\"title\":\"Beta\""), "{ans}");
    // It reads again once the page is back.
    w.t.write("docs/alpha.md", "# Alpha back\n");
    let (_, ans) = w.package("developer", &["package-load"]);
    assert!(ans.contains("\"unreadable\":0,") && ans.contains("Alpha back"), "{ans}");
    std::fs::remove_file(w.t.0.join("docs/alpha.md")).unwrap();
    let (_, gone) = w.package("developer", &["package-remove", "doc/alpha"]);
    assert!(gone.contains("\"removed\":true"), "{gone}");
}

#[test]
fn a_page_that_cannot_be_read_is_not_added() {
    let w = World::new();
    let (code, ans) = w.package("developer", &["package-add", "doc/nope"]);
    assert_eq!(code, 1);
    assert!(ans.contains("\"error\":\"unknown-slug\""), "{ans}");
    std::fs::remove_file(w.t.0.join("docs/alpha.md")).unwrap();
    let (code, ans) = w.package("developer", &["package-add", "doc/alpha"]);
    assert_eq!(code, 1);
    assert!(ans.contains("\"error\":\"page-missing\""), "{ans}");
    assert!(!w.t.0.join("packages/developer.package").exists());
    // Removing from a package that does not exist creates nothing.
    let (code, ans) = w.package("developer", &["package-remove", "doc/alpha"]);
    assert_eq!(code, 0, "{ans}");
    assert!(!w.t.0.join("packages").exists());
}

#[test]
fn the_skill_and_rules_are_loaded_and_kept_through_add_and_remove() {
    let w = World::new();
    w.t.write("packages/ceo.package", "skill\tceo\nrule\tSay the goal first.\nrule\tOne \"quote\"\n");
    w.package("ceo", &["package-add", "doc/alpha"]);
    let (_, ans) = w.package("ceo", &["package-load"]);
    assert!(ans.contains("\"skill\":\"ceo\",\"rules\":[\"Say the goal first.\",\"One \\\"quote\\\"\"]"), "{ans}");
    w.package("ceo", &["package-remove", "doc/alpha"]);
    assert_eq!(w.file("ceo"), "skill\tceo\nrule\tSay the goal first.\nrule\tOne \"quote\"\n");
}

#[test]
fn a_package_file_with_a_bad_line_is_refused_and_left_as_it_is() {
    let w = World::new();
    for bad in ["page\tnot-a-slug\n", "colour\tred\n", "skill\ta\nskill\tb\n", "junk\n"] {
        w.t.write("packages/developer.package", bad);
        for tail in [&["package-load"][..], &["package-add", "doc/alpha"], &["package-remove", "doc/alpha"]] {
            let (code, ans) = w.package("developer", tail);
            assert_eq!(code, 2, "{bad:?} {tail:?}: {ans}");
            assert!(ans.contains("\"error\":\"package-invalid\""), "{ans}");
        }
        assert_eq!(w.file("developer"), bad);
    }
    assert_eq!(Package::from_text("\npage\tdoc/a\njunk\n"), Err(3));
}

#[test]
fn a_profession_id_cannot_leave_the_folder_and_bad_calls_are_usage_errors() {
    let w = World::new();
    for bad in ["../x", "a/b", ".hidden", "Developer", ""] {
        let (code, ans) = w.package(bad, &["package-add", "doc/alpha"]);
        assert_eq!(code, 2, "{bad}: {ans}");
        assert!(ans.contains("\"error\":\"bad-profession\""), "{ans}");
    }
    let (code, ans) = w.call(&["--profession", "developer", "package-load"], true);
    assert_eq!(code, 2, "{ans}");
    assert!(ans.contains("--packages"), "{ans}");
    let (code, ans) = w.package("developer", &["package-add", "not a slug"]);
    assert_eq!(code, 2, "{ans}");
    assert!(ans.contains("\"error\":\"bad-link\""), "{ans}");
    let (code, _) = w.package("developer", &["package-load", "extra"]);
    assert_eq!(code, 2);
}

#[test]
fn additions_at_the_same_time_are_all_kept() {
    let w = World::new();
    for n in 0..24 {
        w.t.write(&format!("docs/p{n}.md"), "# P\n");
    }
    let (code, ans) = w.call(&["--registry", &w.reg(), "--out", &w.reg(), "registry-build"], false);
    assert_eq!(code, 0, "{ans}");
    std::thread::scope(|s| {
        for n in 0..24 {
            let w = &w;
            s.spawn(move || assert_eq!(w.package("developer", &["package-add", &format!("doc/p{n}")]).0, 0));
        }
    });
    assert_eq!(w.file("developer").lines().count(), 24);
}

#[test]
fn a_page_with_no_plain_line_has_an_empty_summary() {
    assert_eq!(summary_of("# Only a heading\n"), "");
    assert_eq!(summary_of("---\ntitle: x\n---\n# H\n~~~\nin code\n~~~\nAfter.\n"), "After.");
}

#[test]
fn a_package_that_cannot_be_read_is_not_taken_for_an_empty_one() {
    let w = World::new();
    std::fs::create_dir_all(w.t.0.join("packages/developer.package")).unwrap();
    for tail in [&["package-load"][..], &["package-add", "doc/alpha"], &["package-remove", "doc/alpha"]] {
        let (code, ans) = w.package("developer", tail);
        assert_eq!(code, 2, "{tail:?}: {ans}");
        assert!(ans.contains("\"error\":\"package-unreadable\""), "{ans}");
    }
}

#[test]
fn a_command_that_changes_nothing_leaves_the_file_as_it_is() {
    let w = World::new();
    w.t.write("packages/developer.package", "\npage\tdoc/alpha\n\n");
    w.package("developer", &["package-add", "doc/alpha"]);
    w.package("developer", &["package-remove", "doc/beta"]);
    assert_eq!(w.file("developer"), "\npage\tdoc/alpha\n\n");
}

#[test]
fn a_packages_folder_that_cannot_be_written_refuses_the_add_with_the_reason() {
    let w = World::new();
    w.t.write("packages", "a file where the folder goes\n");
    let (code, ans) = w.package("developer", &["package-add", "doc/alpha"]);
    assert_eq!(code, 1, "{ans}");
    assert!(ans.contains("\"error\":\"write-failed\"") && ans.contains("\"detail\":"), "{ans}");
}
