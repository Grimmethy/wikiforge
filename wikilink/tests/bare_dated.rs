mod common;
use common::Tmp;
use wikilink::resolver::{scan_pages, BareIndex, BareMatch, Roots};
use wikilink::{Kind, Registry, Slug};

fn slug(s: &str) -> Slug {
    Slug::parse(s).unwrap()
}

/// memory: one-2026-12-12.md (one dated note), two-2026-12-12.md and two-2026-12-13.md (two dated notes),
/// exact.md and exact-2026-12-12.md (an exact name and a dated one), badsuffix-2026-12.md, badsuffix-x-2026-12-12.md, word-2026-12-1a.md,
/// plus a doc page doc-only-2026-12-12.md (not a memory note).
fn index(extra: &[(&str, &str, Kind)]) -> (Tmp, BareIndex) {
    let t = Tmp::new();
    let mut roots = Roots::new();
    roots.add(Kind::Mem, t.0.join("mem"));
    roots.add(Kind::Doc, t.0.join("doc"));
    let mut reg = Registry::new();
    let mut pages = vec![
        ("mem-one", "one-2026-12-12.md", Kind::Mem),
        ("mem-two-a", "two-2026-12-12.md", Kind::Mem),
        ("mem-two-b", "two-2026-12-13.md", Kind::Mem),
        ("mem-exact", "exact.md", Kind::Mem),
        ("mem-exact-dated", "exact-2026-12-12.md", Kind::Mem),
        ("mem-short", "badsuffix-2026-12.md", Kind::Mem),
        ("mem-long", "badsuffix-x-2026-12-12.md", Kind::Mem),
        ("mem-letter", "word-2026-12-1a.md", Kind::Mem),
        ("mem-longer", "longer-2026-12-123.md", Kind::Mem),
        ("doc-only", "doc-only-2026-12-12.md", Kind::Doc),
    ];
    pages.extend(extra.iter().map(|(s, f, k)| (*s, *f, *k)));
    for (s, file, kind) in pages {
        let (dir, prefix) = if kind == Kind::Mem { ("mem", "mem") } else { ("doc", "doc") };
        t.write(&format!("{dir}/{file}"), "# page\n");
        reg.register(slug(&format!("{prefix}/{s}")), &format!("{prefix}/{file}")).unwrap();
    }
    let (found, _) = scan_pages(&roots);
    let index = BareIndex::build(&reg, &found);
    (t, index)
}

#[test]
fn a_bare_name_with_one_dated_memory_note_resolves_to_it() {
    let (_t, index) = index(&[]);
    assert_eq!(index.lookup("one"), BareMatch::One(slug("mem/mem-one")));
    assert_eq!(index.lookup("One"), BareMatch::One(slug("mem/mem-one")));
}

#[test]
fn a_bare_name_with_two_dated_memory_notes_is_ambiguous_and_lists_both() {
    let (_t, index) = index(&[]);
    match index.lookup("two") {
        BareMatch::Many(v) => assert_eq!(v.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>(), vec!["mem/mem-two-a", "mem/mem-two-b"]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_name_with_no_exact_or_dated_note_is_none() {
    let (_t, index) = index(&[]);
    assert_eq!(index.lookup("nothing"), BareMatch::None);
}

#[test]
fn an_exact_name_wins_over_a_dated_note() {
    let (_t, index) = index(&[]);
    assert_eq!(index.lookup("exact"), BareMatch::One(slug("mem/mem-exact")));
}

#[test]
fn only_a_trailing_date_counts_and_only_in_the_memory_kind() {
    let (_t, index) = index(&[]);
    assert_eq!(index.lookup("badsuffix"), BareMatch::None, "a short date and a longer name are not a date suffix");
    assert_eq!(index.lookup("word"), BareMatch::None, "a letter in the date");
    assert_eq!(index.lookup("longer"), BareMatch::None, "a day of three digits");
    assert_eq!(index.lookup("doc-only"), BareMatch::None, "a dated page of another kind");
    assert_eq!(index.lookup("one-2026"), BareMatch::None, "a part of the date is not a name");
}

#[test]
fn validate_and_propose_see_the_dated_note_as_resolved_or_ambiguous() {
    let t = Tmp::new();
    t.write("mem/one-2026-12-12.md", "# One\n");
    t.write("mem/two-2026-12-12.md", "# Two a\n");
    t.write("mem/two-2026-12-13.md", "# Two b\n");
    t.write("mem/user.md", "[[one]] [[two]] [[three]]\n");
    let mut roots = Roots::new();
    roots.add(Kind::Mem, t.0.join("mem"));
    let reg = wikilink::registry_build::build(&roots, None).registry;
    let p = wikilink::propose::propose(&reg, &roots);
    let by = |l: &str| p.proposals.iter().find(|x| x.link == l);
    assert!(by("[[one]]").is_none(), "{:?}", p.proposals);
    let two = by("[[two]]").unwrap();
    assert_eq!((two.reason.as_str(), two.proposed.as_deref(), two.basis.as_str()), ("ambiguous", None, "several-pages"));
    assert_eq!(two.alternatives, vec!["mem/two-2026-12-12".to_string(), "mem/two-2026-12-13".to_string()]);
    assert_eq!(by("[[three]]").unwrap().reason, "unresolved");
    let report = wikilink::validate::validate(&reg, &roots);
    assert_eq!((report.resolved, report.ambiguous.len(), report.unresolved.len()), (1, 1, 1));
}
