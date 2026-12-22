mod common;
use common::Tmp;
use wikilink::cli::run;
use wikilink::registry_build::build;
use wikilink::resolver::Roots;
use wikilink::trust::Reader;
use wikilink::unlinked::unlinked;
use wikilink::{Kind, Registry, Slug};

fn slug(s: &str) -> Slug {
    Slug::parse(s).unwrap()
}

fn roots(t: &Tmp) -> Roots {
    let mut r = Roots::new();
    r.add(Kind::Doc, t.0.join("docs"));
    r.add(Kind::Mem, t.0.join("memory"));
    r
}

fn registry(t: &Tmp) -> Registry {
    build(&roots(t), None).registry
}

fn mentions_of(t: &Tmp, target: &str, reader: Reader) -> wikilink::unlinked::Subject {
    let reg = registry(t);
    let u = unlinked(&reg, &roots(t), Some(&slug(target)), reader);
    u.subjects.into_iter().find(|s| s.slug == target).expect("subject")
}

#[test]
fn a_plain_mention_by_title_slug_name_or_alias_is_listed_with_its_page_and_line() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\naliases: [Handbook]\n---\n# The Long Guide\n");
    t.write("docs/a.md", "first line\nsee the long guide here\n");
    t.write("docs/b.md", "read the Handbook, it helps\n");
    t.write("memory/c.md", "# C\nthe long-guide again\n");
    let s = mentions_of(&t, "doc/long-guide", Reader::Owner);
    let got: Vec<(&str, usize, &str)> = s.mentions.iter().map(|m| (m.page.as_str(), m.line, m.written.as_str())).collect();
    assert_eq!(got, vec![("doc/a.md", 2, "the long guide"), ("doc/b.md", 1, "Handbook"), ("mem/c.md", 2, "the long-guide")]);
    assert_eq!(s.title, "The Long Guide");
    assert_eq!(s.closed_mentions, 0);
}

#[test]
fn a_mention_carries_the_line_as_it_is_and_with_the_link_a_person_would_review() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "# Long guide\n");
    t.write("docs/a.md", "x\nsee the Long Guide here.\n");
    let m = &mentions_of(&t, "doc/long-guide", Reader::Owner).mentions[0];
    assert_eq!(m.before, "see the Long Guide here.");
    assert_eq!(m.after, "see the [[doc/long-guide|Long Guide]] here.");
    assert_eq!(m.slug.as_deref(), Some("doc/a"));
}

#[test]
fn words_inside_a_link_a_code_span_a_code_block_or_front_matter_are_not_mentions() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "# Long guide\n");
    t.write(
        "docs/a.md",
        "---\ntitle: Long guide\nnote: the long guide\n---\n[[doc/long-guide]] and [[doc/long-guide|the long guide]] and [[Long Guide]]\n`long guide` in code\n```\nlong guide in a block\n```\n~~~\nlong guide in tildes\n~~~\n",
    );
    assert!(mentions_of(&t, "doc/long-guide", Reader::Owner).mentions.is_empty());
}

#[test]
fn a_mention_next_to_a_link_on_the_same_line_is_still_listed() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "# Long guide\n");
    t.write("docs/a.md", "[[doc/long-guide]] then the long guide in words\n");
    let s = mentions_of(&t, "doc/long-guide", Reader::Owner);
    assert_eq!(s.mentions.len(), 1);
    assert_eq!(s.mentions[0].after, "[[doc/long-guide]] then the [[doc/long-guide|long guide]] in words");
}

#[test]
fn the_page_itself_is_never_its_own_mention() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "# Long guide\nthis long guide explains the long guide\n");
    assert!(mentions_of(&t, "doc/long-guide", Reader::Owner).mentions.is_empty());
}

#[test]
fn words_must_match_whole_words_in_order_and_on_one_line() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "# Long guide\n");
    t.write("docs/a.md", "belong guide, long guided, guide long, long\nguide\nthe long   guide!\n");
    let s = mentions_of(&t, "doc/long-guide", Reader::Owner);
    assert_eq!(s.mentions.len(), 1, "{:?}", s.mentions);
    assert_eq!((s.mentions[0].line, s.mentions[0].written.as_str()), (3, "long   guide"));
    assert_eq!(s.mentions[0].after, "the [[doc/long-guide|long   guide]]!");
}

#[test]
fn the_same_words_twice_on_a_line_are_two_mentions_and_two_names_at_one_spot_are_one() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "# Long guide\n");
    t.write("docs/a.md", "long guide and long guide\n");
    assert_eq!(mentions_of(&t, "doc/long-guide", Reader::Owner).mentions.len(), 2);
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\naliases: [long guide]\n---\n# Long guide\n");
    t.write("docs/a.md", "the long guide\n");
    assert_eq!(mentions_of(&t, "doc/long-guide", Reader::Owner).mentions.len(), 1);
}

#[test]
fn the_longest_name_at_one_spot_is_the_one_listed() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\naliases: [Long Guide To Everything]\n---\n# Long guide\n");
    t.write("docs/a.md", "the long guide to everything\n");
    let s = mentions_of(&t, "doc/long-guide", Reader::Owner);
    assert_eq!(s.mentions.len(), 1);
    assert_eq!(s.mentions[0].written, "long guide to everything");
}

#[test]
fn a_mention_in_a_closed_page_is_counted_not_shown_for_a_reader_without_access() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\ntrust: open\n---\n# Long guide\n");
    t.write("docs/open.md", "---\ntrust: open\n---\nlong guide\n");
    t.write("docs/secret.md", "---\ntrust: closed\n---\nlong guide\nlong guide again\n");
    t.write("docs/unmarked.md", "long guide\n");
    t.write("docs/invited.md", "---\ntrust: invite\n---\nlong guide\n");
    let none = mentions_of(&t, "doc/long-guide", Reader::None);
    assert_eq!(none.mentions.iter().map(|m| m.page.as_str()).collect::<Vec<_>>(), vec!["doc/open.md"]);
    assert_eq!(none.closed_mentions, 4, "closed 2, unmarked 1, invite 1");
    let invited = mentions_of(&t, "doc/long-guide", Reader::Invited);
    assert_eq!(invited.mentions.len(), 2);
    assert_eq!(invited.closed_mentions, 3);
    let owner = mentions_of(&t, "doc/long-guide", Reader::Owner);
    assert_eq!((owner.mentions.len(), owner.closed_mentions), (5, 0));
    assert!(!none.mentions.iter().any(|m| m.before.contains("again")));
}

#[test]
fn a_closed_page_gives_a_reader_without_access_only_its_title_and_no_mention() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\ntrust: closed\n---\n# Long guide\n");
    t.write("docs/open.md", "---\ntrust: open\n---\nlong guide\n");
    let s = mentions_of(&t, "doc/long-guide", Reader::None);
    assert!(s.restricted && s.mentions.is_empty() && s.closed_mentions == 0);
    assert_eq!(s.title, "Long guide");
    let owner = mentions_of(&t, "doc/long-guide", Reader::Owner);
    assert!(!owner.restricted && owner.mentions.len() == 1);
}

#[test]
fn a_page_that_cannot_be_read_is_listed_unchecked_and_the_rest_is_answered() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "# Long guide\n");
    t.write("docs/a.md", "long guide\n");
    let reg = registry(&t);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = t.write("docs/locked.md", "long guide\n");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&locked).is_ok() {
            return;
        }
        let u = unlinked(&reg, &roots(&t), Some(&slug("doc/long-guide")), Reader::Owner);
        assert!(u.unchecked.iter().any(|p| p.ends_with("locked.md")), "{:?}", u.unchecked);
        assert_eq!(u.subjects[0].mentions.len(), 1);
    }
}

#[test]
fn nothing_on_disk_changes() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "# Long guide\n");
    let a = t.write("docs/a.md", "long guide\n");
    let before = std::fs::read_to_string(&a).unwrap();
    let _ = mentions_of(&t, "doc/long-guide", Reader::Owner);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), before);
}

#[test]
fn every_page_in_one_scan_with_counts_per_kind() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "# Long guide\n");
    t.write("docs/quick-start.md", "# Quick start\nsee the long guide\n");
    t.write("memory/n.md", "the long guide and the quick start\n");
    let reg = registry(&t);
    let u = unlinked(&reg, &roots(&t), None, Reader::Owner);
    assert_eq!(u.subjects.len(), 3);
    let total: usize = u.subjects.iter().map(|s| s.mentions.len()).sum();
    assert_eq!(total, 3);
    assert_eq!(u.per_kind.get("doc"), Some(&1));
    assert_eq!(u.per_kind.get("mem"), Some(&2));
}

fn args(t: &Tmp, words: &[&str]) -> Vec<String> {
    let reg = t.0.join("reg.txt");
    let mut v = vec!["--registry".to_string(), reg.display().to_string(), "--root".to_string(), format!("doc={}", t.0.join("docs").display())];
    v.extend(words.iter().map(|s| s.to_string()));
    v
}

fn saved(t: &Tmp) {
    std::fs::write(t.0.join("reg.txt"), registry(t).to_text()).unwrap();
}

#[test]
fn the_command_answers_one_page_and_every_page() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\naliases: [Handbook]\n---\n# Long guide\n");
    t.write("docs/a.md", "the handbook\n");
    saved(&t);
    let (code, one) = run(&args(&t, &["unlinked", "doc/handbook"]));
    assert_eq!(code, 0, "{one}");
    assert!(one.starts_with("{\"ok\":true,\"slug\":\"doc/long-guide\""), "the alias answers as its page: {one}");
    assert!(one.contains("\"mentions\":[{\"page\":\"doc/a.md\"") && one.contains("\"after\":\"the [[doc/long-guide|handbook]]\""), "{one}");
    assert!(one.contains("\"per_kind\":{\"doc\":1}") && !one.contains('\n'));
    let (code, all) = run(&args(&t, &["--all", "unlinked"]));
    assert_eq!(code, 0, "{all}");
    assert!(all.starts_with("{\"ok\":true,\"pages\":2,\"mentions\":1,\"unlinked\":[{\"slug\":\"doc/long-guide\""), "{all}");
}

#[test]
fn the_command_with_a_reader_counts_closed_mentions() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\ntrust: open\n---\n# Long guide\n");
    t.write("docs/a.md", "long guide\n");
    saved(&t);
    let (_, none) = run(&args(&t, &["--reader", "none", "unlinked", "doc/long-guide"]));
    assert!(none.contains("\"mentions\":[]") && none.contains("\"closed_mentions\":1"), "{none}");
    let (code, bad) = run(&args(&t, &["--reader", "nobody", "unlinked", "doc/long-guide"]));
    assert_eq!(code, 2, "{bad}");
}

#[test]
fn the_command_refuses_wrong_calls() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "# Long guide\n");
    saved(&t);
    assert_eq!(run(&args(&t, &["unlinked"])).0, 2);
    assert_eq!(run(&args(&t, &["--all", "unlinked", "doc/long-guide"])).0, 2);
    assert_eq!(run(&args(&t, &["unlinked", "doc/nope"])).0, 1);
    assert_eq!(run(&args(&t, &["unlinked", "Not A Slug"])).0, 2);
}

#[test]
fn the_name_a_slug_ends_in_is_a_name_even_when_the_title_differs() {
    let t = Tmp::new();
    t.write("docs/other-name.md", "# Handbook of Things\n");
    t.write("docs/a.md", "see other name for more\nand the handbook of things\n");
    let s = mentions_of(&t, "doc/other-name", Reader::Owner);
    assert_eq!(s.mentions.iter().map(|m| m.line).collect::<Vec<_>>(), vec![1, 2]);
}

#[test]
fn a_closed_page_is_labelled_closed_in_the_answer_and_one_page_counts_only_its_own_kinds() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\ntrust: open\n---\n# Long guide\n");
    t.write("docs/secret-page.md", "---\ntrust: closed\n---\n# Secret page\n");
    t.write("docs/quick-start.md", "---\ntrust: open\n---\n# Quick start\n");
    t.write("memory/n.md", "---\ntrust: open\n---\nthe long guide\nthe quick start\nthe quick start again\n");
    saved(&t);
    let reg = t.0.join("reg.txt").display().to_string();
    let a = |w: &[&str]| {
        let mut v = vec!["--registry".to_string(), reg.clone(), "--root".to_string(), format!("doc={}", t.0.join("docs").display()), "--root".to_string(), format!("mem={}", t.0.join("memory").display())];
        v.extend(w.iter().map(|s| s.to_string()));
        run(&v).1
    };
    let closed = a(&["--reader", "none", "unlinked", "doc/secret-page"]);
    assert!(closed.contains("\"restricted\":true,\"label\":\"closed\",\"mentions\":[]"), "{closed}");
    let one = a(&["--reader", "none", "unlinked", "doc/quick-start"]);
    assert!(one.contains("\"per_kind\":{\"mem\":2}"), "{one}");
}
