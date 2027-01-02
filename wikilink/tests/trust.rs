mod common;
use common::Tmp;
use wikilink::cli::run;
use wikilink::registry_build::build;
use wikilink::resolver::Roots;
use wikilink::trust::{resolve_for, trust_of, Reader, Trust};
use wikilink::{Kind, Registry};

fn setup() -> (Tmp, Roots, Registry) {
    let t = Tmp::new();
    t.write("docs/open.md", "---\ntitle: Open page\ntrust: open\n---\n# Open\nopen body\n");
    t.write("docs/invite.md", "---\ntrust: Invite\n---\n# Invite only\nsecret-for-invited\n");
    t.write("docs/closed.md", "---\ntrust: closed\n---\n# Closed page\nsecret-for-owner\n");
    t.write("docs/plain.md", "# Plain page\nsecret-unmarked\n");
    t.write("docs/odd.md", "---\ntrust: public\n---\n# Odd page\nsecret-odd\n");
    t.write("docs/linker.md", "see [[doc/closed]] and [[doc/open]]\n");
    let mut roots = Roots::new();
    roots.add(Kind::Doc, t.0.join("docs"));
    let reg = build(&roots, None).registry;
    (t, roots, reg)
}

#[test]
fn the_level_is_read_from_the_front_matter_and_anything_else_is_closed_and_unmarked() {
    assert_eq!(trust_of("---\ntrust: open\n---\nbody"), (Trust::Open, true));
    assert_eq!(trust_of("---\ntitle: x\nTrust:  INVITE \n---\nbody"), (Trust::Invite, true));
    assert_eq!(trust_of("---\ntrust: \"closed\"\n---\n"), (Trust::Closed, true));
    assert_eq!(trust_of("# no front matter\ntrust: open\n"), (Trust::Closed, false));
    assert_eq!(trust_of("---\ntitle: x\n---\ntrust: open\n"), (Trust::Closed, false));
    assert_eq!(trust_of("---\ntrust: public\n---\n"), (Trust::Closed, false));
    assert_eq!(trust_of("---\ntrust:\n---\n"), (Trust::Closed, false));
    assert_eq!(trust_of(""), (Trust::Closed, false));
    assert_eq!(trust_of("---\ntrust: open\n"), (Trust::Closed, false), "an unclosed block is closed");
    assert_eq!(trust_of("---\n# Title\ntrust: open\n\nbody\n"), (Trust::Closed, false), "a body line after an unclosed block is not a level");
    assert_eq!(trust_of("---\ntitle: x\n---\n\ntrust: open\n"), (Trust::Closed, false), "a body line after a closed block is not a level");
    assert_eq!(trust_of("---\ntrust: open\n---\n"), (Trust::Open, true), "a closed block still reads its level");
}

#[test]
fn a_reader_sees_only_what_their_access_allows() {
    for (r, o, i, c) in [(Reader::None, true, false, false), (Reader::Invited, true, true, false), (Reader::Owner, true, true, true)] {
        assert_eq!((r.may_read(Trust::Open), r.may_read(Trust::Invite), r.may_read(Trust::Closed)), (o, i, c));
    }
    assert_eq!(Reader::parse("none"), Some(Reader::None));
    assert_eq!(Reader::parse("invited"), Some(Reader::Invited));
    assert_eq!(Reader::parse("owner"), Some(Reader::Owner));
    assert_eq!(Reader::parse("anyone"), None);
}

#[test]
fn a_closed_page_gives_a_reader_without_access_its_title_and_the_word_closed_and_nothing_else() {
    let (_t, roots, reg) = setup();
    let g = resolve_for(&reg, &roots, "doc/closed", Reader::None).unwrap();
    assert!(g.restricted && g.marked);
    assert_eq!(g.resolved.title, "Closed page");
    let j = g.to_json(true);
    assert!(!j.contains("secret-for-owner") && !j.contains("\"text\""), "{j}");
    assert!(j.contains("\"restricted\":true") && j.contains("\"label\":\"closed\"") && j.contains("\"row\":\"Closed page (closed)\""), "{j}");
    assert!(j.contains("\"trust\":\"closed\"") && j.contains("\"backlinks\":[]"), "{j}");
    assert!(!j.contains("linker"), "the pages that link to it are not named: {j}");
}

#[test]
fn a_heading_of_a_closed_page_is_not_returned_either() {
    let (_t, roots, reg) = setup();
    let g = resolve_for(&reg, &roots, "doc/closed#Closed page", Reader::None).unwrap();
    let j = g.to_json(true);
    assert!(g.restricted && !j.contains("secret-for-owner") && j.contains("\"heading\":null"), "{j}");
}

#[test]
fn an_open_page_is_returned_whole_with_its_text_marked_as_data() {
    let (_t, roots, reg) = setup();
    let g = resolve_for(&reg, &roots, "doc/open", Reader::None).unwrap();
    assert!(!g.restricted && g.marked && g.trust == Trust::Open);
    let j = g.to_json(true);
    assert!(j.contains("open body") && j.contains("\"text_is_data\":true") && j.contains("\"restricted\":false") && j.contains("\"row\":\"Open page\""), "{j}");
    assert!(j.contains("linker"), "backlinks stay: {j}");
    assert!(!g.to_json(false).contains("text_is_data"), "no text, nothing to mark");
}

#[test]
fn an_invite_page_opens_for_an_invited_reader_and_the_owner_only() {
    let (_t, roots, reg) = setup();
    assert!(resolve_for(&reg, &roots, "doc/invite", Reader::None).unwrap().restricted);
    let g = resolve_for(&reg, &roots, "doc/invite", Reader::Invited).unwrap();
    assert!(!g.restricted && g.to_json(true).contains("secret-for-invited"));
    assert!(!resolve_for(&reg, &roots, "doc/invite", Reader::Owner).unwrap().restricted);
}

#[test]
fn a_page_with_no_level_or_an_unknown_one_is_closed_and_shown_as_unmarked() {
    let (_t, roots, reg) = setup();
    for (slug, secret) in [("doc/plain", "secret-unmarked"), ("doc/odd", "secret-odd")] {
        let g = resolve_for(&reg, &roots, slug, Reader::Invited).unwrap();
        let j = g.to_json(true);
        assert!(g.restricted && !g.marked && !j.contains(secret), "{j}");
        assert!(j.contains("\"marked\":false") && j.contains("\"trust\":\"closed\""), "{j}");
        let o = resolve_for(&reg, &roots, slug, Reader::Owner).unwrap();
        assert!(!o.restricted && !o.marked && o.to_json(true).contains(secret));
    }
}

#[test]
fn a_link_that_does_not_resolve_keeps_its_error() {
    let (_t, roots, reg) = setup();
    assert_eq!(resolve_for(&reg, &roots, "doc/nothing", Reader::None).unwrap_err().code(), "unknown-slug");
}

#[test]
fn the_command_line_gates_only_when_a_reader_is_named() {
    let (t, roots, reg) = setup();
    let _ = roots;
    let regfile = t.0.join("reg.txt").display().to_string();
    std::fs::write(&regfile, reg.to_text()).unwrap();
    let base = |extra: &[&str]| -> (i32, String) {
        let mut a: Vec<String> = vec!["--registry".into(), regfile.clone(), "--root".into(), format!("doc={}", t.0.join("docs").display())];
        a.extend(extra.iter().map(|s| s.to_string()));
        run(&a)
    };
    let (code, ans) = base(&["resolve", "doc/closed"]);
    assert!(code == 0 && ans.contains("secret-for-owner") && !ans.contains("restricted"), "no reader named: unchanged answer: {ans}");
    let (code, ans) = base(&["--reader", "none", "resolve", "doc/closed"]);
    assert!(code == 0 && ans.contains("\"restricted\":true") && !ans.contains("secret-for-owner"), "{ans}");
    let (code, ans) = base(&["--reader", "owner", "resolve", "doc/closed"]);
    assert!(code == 0 && ans.contains("secret-for-owner") && ans.contains("\"restricted\":false"), "{ans}");
    let (code, ans) = base(&["--reader", "stranger", "resolve", "doc/closed"]);
    assert_eq!(code, 2, "{ans}");
    assert!(ans.contains("expected none, invited or owner") && !ans.contains("secret"), "{ans}");
    let (code, ans) = base(&["--reader", "none", "resolve", "doc/missing"]);
    assert_eq!(code, 1, "{ans}");
    let (code, ans) = base(&["--reader"]);
    assert_eq!(code, 2, "{ans}");
}

#[test]
fn a_restricted_answer_holds_no_text_heading_or_backlinks_even_before_it_is_printed() {
    let (_t, roots, reg) = setup();
    let g = resolve_for(&reg, &roots, "doc/closed#Closed page", Reader::None).unwrap();
    assert!(g.resolved.text.is_empty() && g.resolved.heading.is_none() && g.resolved.backlinks.is_empty());
    let own = resolve_for(&reg, &roots, "doc/closed#Closed page", Reader::Owner).unwrap();
    assert!(own.resolved.text.contains("secret-for-owner") && own.resolved.heading.is_some());
}
