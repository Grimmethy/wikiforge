mod common;
use common::Tmp;
use wikilink::cli::run;
use wikilink::resolver::{backlinks, bare_key, resolve, scan_pages, BareIndex, BareMatch, ResolveError, Roots};
use wikilink::{Kind, Registry, Slug};

fn slug(s: &str) -> Slug {
    Slug::parse(s).unwrap()
}

/// mem: shared.md, memonly.md; vault: shared.md (same file name as the memory one), Some Note.md, twin/dup.md, other/dup.md,
/// unregistered.md (no slug in the registry); doc: guide.md.
fn fixture() -> (Tmp, Roots, Registry) {
    let t = Tmp::new();
    t.write("mem/shared.md", "# Memory shared\n");
    t.write("mem/memonly.md", "# Memory only\n## Part\ntext\n");
    t.write("vault/shared.md", "# Vault shared\n");
    t.write("vault/Some Note.md", "# Some note\n");
    t.write("vault/twin/dup.md", "# Dup one\n");
    t.write("vault/other/dup.md", "# Dup two\n");
    t.write("vault/unregistered.md", "# Nobody registered me\n");
    t.write("doc/guide.md", "# Guide\n");
    let mut roots = Roots::new();
    roots.add(Kind::Mem, t.0.join("mem"));
    roots.add(Kind::Vault, t.0.join("vault"));
    roots.add(Kind::Doc, t.0.join("doc"));
    let mut reg = Registry::new();
    for (s, page) in [
        ("mem/shared", "mem/shared.md"),
        ("mem/memonly", "mem/memonly.md"),
        ("vault/shared", "vault/shared.md"),
        ("vault/some-note", "vault/Some Note.md"),
        ("vault/dup-one", "vault/twin/dup.md"),
        ("vault/dup-two", "vault/other/dup.md"),
        ("doc/guide", "doc/guide.md"),
    ] {
        reg.register(slug(s), page).unwrap();
    }
    (t, roots, reg)
}

#[test]
fn bare_key_lowercases_and_joins_words_with_hyphens() {
    assert_eq!(bare_key("Some  Note"), "some-note");
    assert_eq!(bare_key("  already-a-key "), "already-a-key");
    assert_eq!(bare_key("MiXeD"), "mixed");
}

#[test]
fn a_bare_name_resolves_by_file_name_ignoring_case_and_spaces() {
    let (_t, roots, reg) = fixture();
    let r = resolve(&reg, &roots, "Some Note").unwrap();
    assert_eq!(r.slug, "vault/some-note");
    assert_eq!(r.requested, "Some Note");
    assert!(!r.alias);
    assert_eq!(r.title, "Some note");
    let r = resolve(&reg, &roots, "some-note").unwrap();
    assert_eq!(r.slug, "vault/some-note");
    assert_eq!(resolve(&reg, &roots, "GUIDE").unwrap().slug, "doc/guide");
}

#[test]
fn the_memory_kind_is_searched_first() {
    let (_t, roots, reg) = fixture();
    // shared.md exists in mem and in vault: memory wins, no ambiguity
    assert_eq!(resolve(&reg, &roots, "shared").unwrap().slug, "mem/shared");
    assert_eq!(resolve(&reg, &roots, "memonly").unwrap().slug, "mem/memonly");
}

#[test]
fn two_pages_of_one_name_outside_memory_are_ambiguous_with_both_listed() {
    let (_t, roots, reg) = fixture();
    let e = resolve(&reg, &roots, "dup").unwrap_err();
    assert_eq!(
        e,
        ResolveError::Ambiguous {
            name: "dup".into(),
            candidates: vec![("vault/dup-one".into(), "vault/twin/dup.md".into()), ("vault/dup-two".into(), "vault/other/dup.md".into())],
        }
    );
    assert_eq!(e.code(), "ambiguous");
    assert_eq!(e.exit_code(), 1);
    let j = e.to_json();
    assert_eq!(
        j,
        "{\"ok\":false,\"error\":\"ambiguous\",\"name\":\"dup\",\"candidates\":[{\"slug\":\"vault/dup-one\",\"page\":\"vault/twin/dup.md\"},{\"slug\":\"vault/dup-two\",\"page\":\"vault/other/dup.md\"}]}"
    );
}

#[test]
fn two_memory_pages_of_one_name_are_ambiguous_and_other_kinds_are_not_listed() {
    let (t, roots, mut reg) = fixture();
    t.write("mem/deep/shared.md", "# Memory shared two\n");
    reg.register(slug("mem/shared-two"), "mem/deep/shared.md").unwrap();
    match resolve(&reg, &roots, "shared").unwrap_err() {
        ResolveError::Ambiguous { candidates, .. } => {
            let slugs: Vec<&str> = candidates.iter().map(|c| c.0.as_str()).collect();
            assert_eq!(slugs, vec!["mem/shared", "mem/shared-two"]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_page_with_no_slug_is_not_a_candidate_and_an_unknown_name_is_its_own_error() {
    let (_t, roots, reg) = fixture();
    let e = resolve(&reg, &roots, "unregistered").unwrap_err();
    assert_eq!(e, ResolveError::UnknownName("unregistered".into()));
    assert_eq!(e.code(), "unknown-name");
    assert_eq!(e.exit_code(), 1);
    assert_eq!(e.to_json(), "{\"ok\":false,\"error\":\"unknown-name\",\"name\":\"unregistered\"}");
}

#[test]
fn a_bare_name_takes_a_heading_and_input_that_cannot_be_a_name_is_a_bad_link() {
    let (_t, roots, reg) = fixture();
    let r = resolve(&reg, &roots, "memonly#Part").unwrap();
    assert_eq!(r.text, "## Part\ntext");
    for bad in ["", "   ", "#only-a-heading", "a|b", "[x", "x]"] {
        let e = resolve(&reg, &roots, bad).unwrap_err();
        assert_eq!(e.code(), "bad-link", "{bad:?}");
        assert_eq!(e.exit_code(), 2);
    }
}

#[test]
fn a_slug_that_is_not_registered_stays_unknown_slug_not_a_name_lookup() {
    let (_t, roots, reg) = fixture();
    assert_eq!(resolve(&reg, &roots, "vault/guide").unwrap_err(), ResolveError::UnknownSlug("vault/guide".into()));
}

#[test]
fn the_index_answers_none_one_and_many() {
    let (_t, roots, reg) = fixture();
    let (pages, _) = scan_pages(&roots);
    let index = BareIndex::build(&reg, &pages);
    assert_eq!(index.lookup("nothing"), BareMatch::None);
    assert_eq!(index.lookup("Guide"), BareMatch::One(slug("doc/guide")));
    assert!(matches!(index.lookup("dup"), BareMatch::Many(v) if v.len() == 2));
}

#[test]
fn a_bare_link_to_exactly_one_page_is_a_backlink_and_an_ambiguous_one_is_not() {
    let (t, roots, reg) = fixture();
    t.write("vault/linker.md", "# Linker\nfirst [[Some Note]]\nsecond [[dup]]\nthird [[vault/some-note#x]]\n");
    let (found, _) = backlinks(&reg, &roots, &slug("vault/some-note"));
    // linker.md is not registered, but its links still count: a backlink is any page under the roots.
    let lines: Vec<(String, usize)> = found.iter().map(|b| (b.page.clone(), b.line)).collect();
    assert_eq!(lines, vec![("vault/linker.md".to_string(), 2), ("vault/linker.md".to_string(), 4)]);
    assert_eq!(found[0].slug, None);
    let (dups, _) = backlinks(&reg, &roots, &slug("vault/dup-one"));
    assert!(dups.is_empty());
}

#[test]
fn a_bare_link_resolves_through_the_command_line_too() {
    let t = Tmp::new();
    t.write("mem/note.md", "# Note\n");
    t.write("vault/x.md", "[[note]]\n");
    let mut reg = Registry::new();
    reg.register(slug("mem/note"), "mem/note.md").unwrap();
    let file = t.write("registry.txt", &reg.to_text());
    let args: Vec<String> = [
        "--registry".to_string(),
        file.display().to_string(),
        "--root".to_string(),
        format!("mem={}", t.0.join("mem").display()),
        "--root".to_string(),
        format!("vault={}", t.0.join("vault").display()),
        "resolve".to_string(),
        "Note".to_string(),
    ]
    .to_vec();
    let (code, out) = run(&args);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("\"slug\":\"mem/note\""));
    assert!(out.contains("\"page\":\"vault/x.md\""), "the bare link in x.md is a backlink: {out}");
}

/// skills: alpha/SKILL.md, nested/deep/SKILL.md, empty/notes.md (a folder with no SKILL.md); memory: SKILL.md (no folder).
fn skill_fixture() -> (Tmp, Roots, Registry) {
    let t = Tmp::new();
    t.write("skills/alpha/SKILL.md", "# Alpha skill\n");
    t.write("skills/nested/deep/SKILL.md", "# Deep skill\n");
    t.write("skills/empty/notes.md", "# Notes\n");
    t.write("mem/SKILL.md", "# A memory note called SKILL\n");
    let mut roots = Roots::new();
    roots.add(Kind::Skill, t.0.join("skills"));
    roots.add(Kind::Mem, t.0.join("mem"));
    let mut reg = Registry::new();
    for (s, page) in [
        ("skill/alpha", "skill/alpha/SKILL.md"),
        ("skill/nested-deep", "skill/nested/deep/SKILL.md"),
        ("skill/empty-notes", "skill/empty/notes.md"),
        ("mem/skill", "mem/SKILL.md"),
    ] {
        reg.register(slug(s), page).unwrap();
    }
    (t, roots, reg)
}

#[test]
fn a_bare_link_equal_to_a_skill_folder_name_finds_that_skills_page() {
    let (_t, roots, reg) = skill_fixture();
    let (pages, _) = scan_pages(&roots);
    let index = BareIndex::build(&reg, &pages);
    assert_eq!(index.lookup("alpha"), BareMatch::One(slug("skill/alpha")));
    assert_eq!(index.lookup("Alpha"), BareMatch::One(slug("skill/alpha")));
    assert_eq!(index.lookup("deep"), BareMatch::One(slug("skill/nested-deep")));
    let r = resolve(&reg, &roots, "alpha").unwrap();
    assert_eq!(r.slug, "skill/alpha");
    assert_eq!(r.title, "Alpha skill");
}

#[test]
fn a_folder_with_no_skill_md_and_a_non_skill_page_named_skill_add_no_folder_name() {
    let (_t, roots, reg) = skill_fixture();
    let (pages, _) = scan_pages(&roots);
    let index = BareIndex::build(&reg, &pages);
    assert_eq!(index.lookup("empty"), BareMatch::None);
    assert_eq!(index.lookup("notes"), BareMatch::One(slug("skill/empty-notes")));
    assert_eq!(index.lookup("skill"), BareMatch::One(slug("mem/skill")));
    assert_eq!(index.lookup("mem"), BareMatch::None);
}

#[test]
fn a_skill_folder_name_that_a_memory_note_is_also_named_is_the_memory_note_as_before() {
    let (t, roots, mut reg) = skill_fixture();
    t.write("mem/alpha.md", "# Memory alpha\n");
    reg.register(slug("mem/alpha"), "mem/alpha.md").unwrap();
    let (pages, _) = scan_pages(&roots);
    assert_eq!(BareIndex::build(&reg, &pages).lookup("alpha"), BareMatch::One(slug("mem/alpha")));
}

#[test]
fn a_skill_md_outside_the_skill_kind_adds_no_folder_name() {
    let (t, mut roots, mut reg) = skill_fixture();
    t.write("other/beta/SKILL.md", "# Beta\n");
    roots.add(Kind::Vault, t.0.join("other"));
    reg.register(slug("vault/beta"), "vault/beta/SKILL.md").unwrap();
    let (pages, _) = scan_pages(&roots);
    assert_eq!(BareIndex::build(&reg, &pages).lookup("beta"), BareMatch::None);
}
