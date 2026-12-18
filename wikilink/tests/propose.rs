mod common;
use common::Tmp;
use wikilink::cli::run;
use wikilink::propose::{propose, replacement_for};
use wikilink::registry_build::build;
use wikilink::resolver::Roots;
use wikilink::Kind;

fn roots(t: &Tmp, pairs: &[(Kind, &str)]) -> Roots {
    let mut r = Roots::new();
    for (k, d) in pairs {
        r.add(*k, t.0.join(d));
    }
    r
}

fn find<'a>(p: &'a wikilink::propose::Proposals, link: &str) -> &'a wikilink::propose::Proposal {
    p.proposals.iter().find(|x| x.link == link).unwrap_or_else(|| panic!("no proposal for {link}: {:?}", p.proposals))
}

#[test]
fn a_slug_with_a_typo_in_its_folder_gets_the_only_page_of_that_name() {
    let t = Tmp::new();
    t.write("docs/sub/guide.md", "# Guide\n");
    t.write("docs/a.md", "see [[doc/guide#setup|the guide]] and [[doc/sub/guide]]\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let reg = build(&r, None).registry;
    let p = propose(&reg, &r);
    assert_eq!(p.proposals.len(), 1);
    let x = find(&p, "[[doc/guide#setup|the guide]]");
    assert_eq!((x.reason.as_str(), x.proposed.as_deref(), x.basis.as_str()), ("unknown-slug", Some("doc/sub/guide"), "only-page-of-that-name"));
    assert_eq!(x.before.as_deref(), Some("see [[doc/guide#setup|the guide]] and [[doc/sub/guide]]"));
    assert_eq!(x.after.as_deref(), Some("see [[doc/sub/guide#setup|the guide]] and [[doc/sub/guide]]"));
    assert_eq!((x.page.as_str(), x.line), ("doc/a.md", 1));
}

#[test]
fn a_page_that_moved_is_found_by_its_name() {
    let t = Tmp::new();
    t.write("docs/old/topic.md", "# Topic\n");
    t.write("docs/user.md", "line one\nsee [[doc/old/topic]]\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let reg = build(&r, None).registry;
    std::fs::create_dir_all(t.0.join("docs/new")).unwrap();
    std::fs::rename(t.0.join("docs/old/topic.md"), t.0.join("docs/new/topic.md")).unwrap();
    let p = propose(&reg, &r);
    let x = find(&p, "[[doc/old/topic]]");
    assert_eq!((x.reason.as_str(), x.line), ("page-missing", 2));
    assert_eq!(x.proposed.as_deref(), None, "the moved page has no slug in the old registry, so it is not a candidate");
    let reg2 = build(&r, Some(&reg)).registry;
    let p2 = propose(&reg2, &r);
    let x2 = find(&p2, "[[doc/old/topic]]");
    assert_eq!((x2.proposed.as_deref(), x2.basis.as_str()), (Some("doc/new/topic"), "only-page-of-that-name"));
    assert_eq!(x2.after.as_deref(), Some("see [[doc/new/topic]]"));
}

#[test]
fn an_ambiguous_name_takes_the_page_in_the_same_folder_or_else_the_same_kind_or_else_a_person() {
    let t = Tmp::new();
    t.write("docs/a/note.md", "# one\n");
    t.write("docs/b/note.md", "# two\n");
    t.write("docs/a/user.md", "[[note]]\n");
    t.write("docs/c/user.md", "[[note]]\n");
    t.write("skills/s/user.md", "[[both]]\n");
    t.write("skills/both.md", "# skill both\n");
    t.write("docs/both.md", "# doc both\n");
    let r = roots(&t, &[(Kind::Doc, "docs"), (Kind::Skill, "skills")]);
    let reg = build(&r, None).registry;
    let p = propose(&reg, &r);
    let a = p.proposals.iter().find(|x| x.page == "doc/a/user.md").unwrap();
    assert_eq!((a.proposed.as_deref(), a.basis.as_str(), a.reason.as_str()), (Some("doc/a/note"), "same-folder", "ambiguous"));
    assert_eq!(a.alternatives, vec!["doc/a/note".to_string(), "doc/b/note".to_string()]);
    let c = p.proposals.iter().find(|x| x.page == "doc/c/user.md").unwrap();
    assert_eq!((c.proposed.as_deref(), c.basis.as_str(), c.after.as_deref()), (None, "several-pages", None));
    assert_eq!(c.alternatives.len(), 2);
    let s = p.proposals.iter().find(|x| x.page == "skill/s/user.md").unwrap();
    assert_eq!((s.proposed.as_deref(), s.basis.as_str()), (Some("skill/both"), "same-kind"));
}

#[test]
fn a_name_no_page_has_is_listed_with_no_proposal() {
    let t = Tmp::new();
    t.write("docs/a.md", "[[nothing-here]] and [[doc/gone/forever]]\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let reg = build(&r, None).registry;
    let p = propose(&reg, &r);
    assert_eq!(p.proposals.len(), 2);
    for x in &p.proposals {
        assert_eq!((x.proposed.as_deref(), x.basis.as_str(), x.after.as_deref()), (None, "no-page-of-that-name", None));
        assert!(x.alternatives.is_empty());
    }
    assert_eq!(find(&p, "[[nothing-here]]").reason, "unresolved");
}

#[test]
fn every_copy_of_a_link_on_a_line_is_replaced_and_resolved_links_get_no_proposal() {
    let t = Tmp::new();
    t.write("docs/x/guide.md", "# G\n");
    t.write("docs/a.md", "[[doc/guide]] then [[doc/guide]] then [[doc/x/guide]]\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let reg = build(&r, None).registry;
    let p = propose(&reg, &r);
    assert_eq!(p.proposals.len(), 2);
    for x in &p.proposals {
        assert_eq!(x.after.as_deref(), Some("[[doc/x/guide]] then [[doc/x/guide]] then [[doc/x/guide]]"));
    }
}

#[test]
fn proposing_changes_no_page() {
    let t = Tmp::new();
    t.write("docs/x/guide.md", "# G\n");
    let before = "[[doc/guide]]\n";
    t.write("docs/a.md", before);
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let reg = build(&r, None).registry;
    propose(&reg, &r);
    assert_eq!(std::fs::read_to_string(t.0.join("docs/a.md")).unwrap(), before);
}

#[test]
fn replacement_keeps_the_heading_and_the_title() {
    assert_eq!(replacement_for("[[old]]", "doc/new"), "[[doc/new]]");
    assert_eq!(replacement_for("[[doc/old#part|Shown]]", "doc/new"), "[[doc/new#part|Shown]]");
    assert_eq!(replacement_for("[[doc/old|Shown]]", "doc/new"), "[[doc/new|Shown]]");
}

#[cfg(unix)]
#[test]
fn a_page_that_cannot_be_read_has_no_before_or_after() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tmp::new();
    t.write("docs/x/guide.md", "# G\n");
    let f = t.write("docs/a.md", "[[doc/guide]]\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let reg = build(&r, None).registry;
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o000)).unwrap();
    let readable = std::fs::read(&f).is_ok();
    let p = propose(&reg, &r);
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
    if readable {
        return;
    }
    assert!(p.proposals.is_empty(), "an unreadable page is unchecked, not proposed for");
    assert_eq!(p.unchecked.len(), 1);
}

#[test]
fn the_command_prints_one_line_with_counts() {
    let t = Tmp::new();
    t.write("docs/x/guide.md", "# G\n");
    t.write("docs/a.md", "[[doc/guide]] [[doc/guide#x]] [[nothing]]\n");
    let reg_file = t.0.join("reg.txt").display().to_string();
    let docs = format!("doc={}", t.0.join("docs").display());
    let (code, _) = run(&["--root".into(), docs.clone(), "--out".into(), reg_file.clone(), "registry-build".into()]);
    assert_eq!(code, 0);
    let (code, ans) = run(&["--registry".into(), reg_file, "--root".into(), docs, "propose".into()]);
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"counts\":{\"links\":3,\"proposed\":2,\"needs_a_person\":1,\"unknown_slug\":2,\"page_missing\":0,\"ambiguous\":0,\"unresolved\":1}"), "{ans}");
    assert!(!ans.contains('\n'));
}

#[test]
fn a_bare_link_to_a_skill_folder_name_resolves_and_one_to_a_folder_without_skill_md_stays_unresolved() {
    let t = Tmp::new();
    t.write("skills/alpha/SKILL.md", "# Alpha\n");
    t.write("skills/empty/notes.md", "# Notes\n");
    t.write("docs/a.md", "[[alpha]] and [[empty]]\n");
    let r = roots(&t, &[(Kind::Doc, "docs"), (Kind::Skill, "skills")]);
    let reg = build(&r, None).registry;
    let p = propose(&reg, &r);
    assert_eq!(p.proposals.len(), 1, "{:?}", p.proposals);
    let x = find(&p, "[[empty]]");
    assert_eq!((x.reason.as_str(), x.proposed.as_deref(), x.basis.as_str()), ("unresolved", None, "no-page-of-that-name"));
}
