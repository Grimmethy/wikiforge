mod common;
use common::Tmp;
use wikilink::cli::run;
use wikilink::migrate;
use wikilink::propose::propose;
use wikilink::registry_build::build;
use wikilink::resolver::{backlinks, locate, resolve, Located, ResolveError, Roots};
use wikilink::validate::validate;
use wikilink::{Kind, Slug};

fn slug(s: &str) -> Slug {
    Slug::parse(s).unwrap()
}

/// Two doc folders: `one` has alpha.md and same.md, `two` has beta.md and same.md.
fn two() -> (Tmp, Roots) {
    let t = Tmp::new();
    t.write("one/alpha.md", "# Alpha\n[[doc/beta]]\n");
    t.write("one/same.md", "# Same one\n");
    t.write("two/beta.md", "# Beta\n[[doc/alpha]] [[doc/same]]\n");
    t.write("two/same.md", "# Same two\n");
    let mut r = Roots::new();
    r.add(Kind::Doc, t.0.join("one"));
    r.add(Kind::Doc, t.0.join("two"));
    (t, r)
}

#[test]
fn a_page_from_each_of_two_folders_of_one_kind_resolves() {
    let (_t, roots) = two();
    let reg = build(&roots, None).registry;
    assert_eq!(resolve(&reg, &roots, "doc/alpha").unwrap().title, "Alpha");
    assert_eq!(resolve(&reg, &roots, "doc/beta").unwrap().title, "Beta");
    let (links, _) = backlinks(&reg, &roots, &slug("doc/alpha"));
    assert_eq!(links.iter().map(|b| b.page.as_str()).collect::<Vec<_>>(), vec!["doc/beta.md"]);
}

#[test]
fn registry_build_reports_a_same_named_page_and_gives_it_no_slug() {
    let (t, roots) = two();
    let built = build(&roots, None);
    let files = &built.clashes["doc/same.md"];
    assert_eq!(files, &vec![t.0.join("one/same.md").display().to_string(), t.0.join("two/same.md").display().to_string()]);
    assert_eq!(built.clashes.len(), 1);
    assert_eq!(built.registry.slug_of("doc/same.md"), None);
    assert_eq!(built.added.len(), 2);
    assert!(built.gone.is_empty());
    assert!(built.to_json("x").contains("\"clashes\":[{\"page\":\"doc/same.md\",\"paths\":["));
}

#[test]
fn a_slug_given_before_the_clash_stays_and_is_not_resolved_to_either_file() {
    let (t, roots) = two();
    let mut first = Roots::new();
    first.add(Kind::Doc, t.0.join("one"));
    let earlier = build(&first, None).registry;
    let built = build(&roots, Some(&earlier));
    assert_eq!(built.registry.slug_of("doc/same.md"), Some(&slug("doc/same")));
    assert!(built.gone.is_empty(), "{:?}", built.gone);
    match resolve(&built.registry, &roots, "doc/same") {
        Err(e @ ResolveError::PageClash { .. }) => {
            assert_eq!((e.code(), e.exit_code()), ("page-clash", 2));
            let json = e.to_json();
            assert!(json.contains("one/same.md") && json.contains("two/same.md"), "{json}");
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(locate(&roots, "doc/same.md"), Located::Clash(_)));
    // The bare name finds the registered slug, and that is still not a resolved link.
    t.write("one/bare.md", "[[same]]\n");
    let report = validate(&built.registry, &roots);
    let mut found: Vec<(&str, &str)> = report.dangling.iter().map(|f| (f.link.as_str(), f.reason.as_str())).collect();
    found.sort();
    assert_eq!(found, vec![("[[doc/same]]", "page-clash"), ("[[same]]", "page-clash")]);
    assert_eq!(report.resolved, 2);
    assert!(report.clashes.contains_key("doc/same.md"));
    assert!(report.to_json().contains("\"clashes\":[{\"page\":\"doc/same.md\""));
    assert!(propose(&built.registry, &roots).to_json().contains("\"page_clash\":2,"));
}

#[test]
fn a_named_folder_tells_same_named_pages_apart_and_keeps_the_other_folders_slugs() {
    let (t, _) = two();
    let mut first = Roots::new();
    first.add(Kind::Doc, t.0.join("one"));
    let earlier = build(&first, None).registry;
    let mut roots = first.clone();
    roots.add_named(Kind::Doc, "two", t.0.join("two"));
    let built = build(&roots, Some(&earlier));
    assert!(built.clashes.is_empty());
    assert_eq!(built.registry.slug_of("doc/same.md"), Some(&slug("doc/same")));
    assert_eq!(built.registry.slug_of("doc/two/same.md"), Some(&slug("doc/two/same")));
    assert_eq!(resolve(&built.registry, &roots, "doc/two/same").unwrap().title, "Same two");
    assert_eq!(resolve(&built.registry, &roots, "doc/same").unwrap().title, "Same one");
}

#[test]
fn a_page_gone_from_two_folders_is_listed_and_one_that_may_be_in_an_unread_folder_is_not() {
    let (t, roots) = two();
    let earlier = build(&roots, None).registry;
    std::fs::remove_file(t.0.join("two/beta.md")).unwrap();
    assert_eq!(build(&roots, Some(&earlier)).gone, vec![("doc/beta".to_string(), "doc/beta.md".to_string())]);
    std::fs::remove_dir_all(t.0.join("two")).unwrap();
    let after = build(&roots, Some(&earlier));
    assert_eq!(after.unchecked.len(), 1);
    assert!(after.gone.is_empty(), "{:?}", after.gone);
}

#[test]
fn the_same_folder_twice_is_one_folder() {
    let (t, mut roots) = two();
    roots.add(Kind::Doc, t.0.join("two/../one"));
    let built = build(&roots, None);
    assert_eq!(built.pages, 4);
    assert_eq!(built.clashes.len(), 1);
}

#[test]
fn the_command_takes_a_repeated_root_and_a_named_one() {
    let (t, _) = two();
    let out = t.0.join("reg.txt").display().to_string();
    let one = format!("doc={}", t.0.join("one").display());
    let two_dir = t.0.join("two").display().to_string();
    let call = |second: String| {
        run(&["--root".into(), one.clone(), "--root".into(), second, "--out".into(), out.clone(), "registry-build".into()])
    };
    let (code, ans) = call(format!("doc={two_dir}"));
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"pages\":4") && ans.contains("\"page\":\"doc/same.md\""), "{ans}");
    let (code, ans) = call(format!("doc/inv={two_dir}"));
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"slug\":\"doc/inv/same\"") && ans.contains("\"clashes\":[]"), "{ans}");
    for bad in ["doc/=x", "doc/a/b=x", "doc/.hid=x", "doc/Up=x"] {
        let (code, ans) = run(&["--root".into(), bad.into(), "--out".into(), out.clone(), "registry-build".into()]);
        assert_eq!(code, 2, "{bad}: {ans}");
        assert!(ans.contains("is not a folder name"), "{ans}");
    }
}

#[test]
fn a_same_folder_proposal_means_the_same_folder_on_disk() {
    let t = Tmp::new();
    t.write("one/note.md", "# N\n");
    t.write("two/sub/note.md", "# N2\n");
    t.write("two/a.md", "[[note]]\n");
    let mut roots = Roots::new();
    roots.add(Kind::Doc, t.0.join("one"));
    roots.add(Kind::Doc, t.0.join("two"));
    let reg = build(&roots, None).registry;
    let p = propose(&reg, &roots);
    // Both ids sit under `doc`, but neither note is in the folder the link is written in.
    assert_eq!(p.proposals.len(), 1, "{:?}", p.proposals);
    assert_eq!((p.proposals[0].basis.as_str(), p.proposals[0].proposed.as_deref()), ("several-pages", None));
}

#[test]
fn a_link_written_in_a_clashing_page_gets_no_proposal() {
    let (t, roots) = two();
    t.write("one/same.md", "[[doc/nope/alpha]]\n");
    let reg = build(&roots, None).registry;
    let p = propose(&reg, &roots);
    let from_clash: Vec<(&str, Option<&str>)> = p.proposals.iter().filter(|x| x.page == "doc/same.md").map(|x| (x.basis.as_str(), x.proposed.as_deref())).collect();
    assert_eq!(from_clash, vec![("page-clash", None)], "{:?}", p.proposals);
}

#[test]
fn restore_names_a_page_that_became_a_clash_and_writes_neither_file() {
    let t = Tmp::new();
    t.write("one/target.md", "# T\n");
    t.write("one/from.md", "[[doc/x/target]]\n");
    let mut roots = Roots::new();
    roots.add(Kind::Doc, t.0.join("one"));
    let reg = build(&roots, None).registry;
    let (batches, _) = migrate::make_batches(&propose(&reg, &roots), &[]);
    let (folder, ledger, copies) = (t.0.join("batches"), t.0.join("ledger"), t.0.join("copies"));
    let b = &batches[0];
    migrate::save_batch(&folder, b).unwrap();
    for event in ["proposed", "approved"] {
        migrate::append_event(&ledger, &migrate::Event { at: 1, event: event.into(), batch: b.id.clone(), basis: b.basis.clone(), detail: String::new() }).unwrap();
    }
    migrate::apply(&roots, &folder, &ledger, &copies, &b.id, 2).unwrap();
    let written = std::fs::read_to_string(t.0.join("one/from.md")).unwrap();
    assert_eq!(written, "[[doc/target]]\n");
    t.write("two/from.md", &written);
    roots.add(Kind::Doc, t.0.join("two"));
    let r = migrate::restore(&roots, &folder, &ledger, &copies, &b.id, 3).unwrap();
    assert_eq!((r.pages, r.changed_since), (0, vec!["doc/from.md".to_string()]));
    for f in ["one/from.md", "two/from.md"] {
        assert_eq!(std::fs::read_to_string(t.0.join(f)).unwrap(), written);
    }
}
