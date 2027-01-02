mod common;
use common::Tmp;
use wikilink::cli::run;
use wikilink::registry_build::build;
use wikilink::resolver::{front_aliases, resolve, Roots};
use wikilink::validate::validate;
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

#[test]
fn aliases_are_read_from_the_front_matter_in_each_written_form() {
    assert_eq!(front_aliases("---\naliases: [Short Name, \"Old Name\"]\n---\n# T\n"), vec!["Short Name", "Old Name"]);
    assert_eq!(front_aliases("---\ntitle: T\naliases: One, 'Two'\n---\n"), vec!["One", "Two"]);
    assert_eq!(front_aliases("---\naliases:\n  - First\n  - Second one\nother: x\n---\n"), vec!["First", "Second one"]);
    assert_eq!(front_aliases("---\naliases:\n- A\n- B\n---\n"), vec!["A", "B"]);
    assert_eq!(front_aliases("---\naliases: []\n---\n"), Vec::<String>::new());
    assert_eq!(front_aliases("---\naliases: [a, , b]\n---\n"), vec!["a", "b"]);
}

#[test]
fn only_a_closed_leading_front_matter_block_counts() {
    assert!(front_aliases("# T\naliases: [x]\n").is_empty());
    assert!(front_aliases("text\n---\naliases: [x]\n---\n").is_empty());
    assert!(front_aliases("---\naliases: [x]\nno closing line\n").is_empty());
    assert!(front_aliases("---\ntitle: x\n---\naliases: [x]\n").is_empty());
}

#[test]
fn registry_build_keeps_each_alias_and_the_slug_does_not_change() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\naliases: [Guide, The Long One]\n---\n# Long guide\n");
    let built = build(&roots(&t), None);
    assert_eq!(built.registry.slug_of("doc/long-guide.md"), Some(&slug("doc/long-guide")));
    assert_eq!(built.aliases, vec![("doc/guide".to_string(), "doc/long-guide.md".to_string()), ("doc/the-long-one".to_string(), "doc/long-guide.md".to_string())]);
    assert!(built.alias_clashes.is_empty());
    assert_eq!(built.registry.canonical(&slug("doc/guide")), Some(slug("doc/long-guide")));
}

#[test]
fn a_link_by_an_alias_resolves_to_the_page_by_slug_and_by_written_name() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\naliases: [Guide, The Long One]\n---\n# Long guide\nbody\n");
    let r = roots(&t);
    let reg = build(&r, None).registry;
    for link in ["doc/guide", "Guide", "guide", "The Long One", "the  long  one", "The Long One!", "Guide#Long guide"] {
        let got = resolve(&reg, &r, link).unwrap_or_else(|e| panic!("{link}: {}", e.to_json()));
        assert_eq!(got.slug, "doc/long-guide", "{link}");
        assert_eq!(got.title, "Long guide");
    }
    let by_slug = resolve(&reg, &r, "doc/guide").unwrap();
    assert!(by_slug.alias && by_slug.requested == "doc/guide");
    assert!(!resolve(&reg, &r, "doc/long-guide").unwrap().alias);
    assert!(resolve(&reg, &r, "Not An Alias").is_err());
}

#[test]
fn an_alias_that_is_a_real_slug_is_refused_and_listed() {
    let t = Tmp::new();
    t.write("docs/a-page.md", "# A\n");
    t.write("docs/b-page.md", "---\naliases: [A Page, fine-name]\n---\n# B\n");
    let built = build(&roots(&t), None);
    assert_eq!(built.alias_clashes.len(), 1);
    let c = &built.alias_clashes[0];
    assert_eq!((c.alias.as_str(), c.page.as_str(), c.reason, c.held_by.as_str()), ("A Page", "doc/b-page.md", "equals-slug", "doc/a-page.md"));
    assert_eq!(built.registry.page_of(&slug("doc/a-page")), Some("doc/a-page.md"));
    assert_eq!(built.registry.page_of(&slug("doc/fine-name")), Some("doc/b-page.md"));
}

#[test]
fn two_pages_claim_one_alias_and_the_first_keeps_it() {
    let t = Tmp::new();
    t.write("docs/one.md", "---\naliases: [Shared]\n---\n# One\n");
    t.write("docs/two.md", "---\naliases: [Shared]\n---\n# Two\n");
    let built = build(&roots(&t), None);
    assert_eq!(built.registry.page_of(&slug("doc/shared")), Some("doc/one.md"));
    assert_eq!(built.alias_clashes.len(), 1);
    let c = &built.alias_clashes[0];
    assert_eq!((c.page.as_str(), c.reason, c.held_by.as_str()), ("doc/two.md", "taken", "doc/one.md"));
}

#[test]
fn a_name_no_slug_can_be_made_from_is_listed_as_bad() {
    let t = Tmp::new();
    t.write("docs/p.md", "---\naliases: ['!!!', ok]\n---\n# P\n");
    let built = build(&roots(&t), None);
    assert_eq!(built.alias_clashes.len(), 1);
    assert_eq!((built.alias_clashes[0].alias.as_str(), built.alias_clashes[0].reason), ("!!!", "bad-alias"));
    assert_eq!(built.aliases.len(), 1);
}

#[test]
fn a_second_build_from_the_saved_registry_changes_nothing_and_clashes_stay_listed() {
    let t = Tmp::new();
    t.write("docs/one.md", "---\naliases: [Shared, Mine]\n---\n# One\n");
    t.write("docs/two.md", "---\naliases: [Shared]\n---\n# Two\n");
    let first = build(&roots(&t), None);
    let text = first.registry.to_text();
    let again = build(&roots(&t), Some(&Registry::from_text(&text).unwrap()));
    assert_eq!(again.registry.to_text(), text);
    assert!(again.aliases.is_empty(), "nothing new to add");
    assert_eq!(again.alias_clashes.len(), 1);
}

#[test]
fn a_rename_alias_from_an_earlier_registry_cannot_be_taken_by_another_page() {
    let t = Tmp::new();
    t.write("docs/new-name.md", "# New\n");
    t.write("docs/other.md", "---\naliases: [old name]\n---\n# Other\n");
    let mut reg = Registry::new();
    reg.register(slug("doc/new-name"), "doc/new-name.md").unwrap();
    reg.add_alias(slug("doc/old-name"), "doc/new-name.md").unwrap();
    let built = build(&roots(&t), Some(&reg));
    assert_eq!(built.alias_clashes.len(), 1);
    assert_eq!((built.alias_clashes[0].reason, built.alias_clashes[0].held_by.as_str()), ("taken", "doc/new-name.md"));
    let got = resolve(&built.registry, &roots(&t), "old name").unwrap();
    assert_eq!(got.slug, "doc/new-name", "the rename alias also answers by its written name");
}

#[test]
fn a_page_with_a_page_clash_takes_no_aliases() {
    let t = Tmp::new();
    t.write("docs/x.md", "---\naliases: [ex]\n---\n# X\n");
    t.write("docs2/x.md", "---\naliases: [ex]\n---\n# X\n");
    let mut r = Roots::new();
    r.add(Kind::Doc, t.0.join("docs"));
    r.add(Kind::Doc, t.0.join("docs2"));
    let built = build(&r, None);
    assert!(built.aliases.is_empty() && built.alias_clashes.is_empty());
}

#[test]
fn the_validator_names_a_clash_and_an_alias_the_registry_does_not_hold_yet() {
    let t = Tmp::new();
    t.write("docs/one.md", "---\naliases: [Shared]\n---\n# One\n");
    t.write("docs/two.md", "---\naliases: [Shared, Fresh]\n---\n# Two\n");
    let r = roots(&t);
    let built = build(&r, None);
    t.write("docs/three.md", "---\naliases: [Later]\n---\n# Three\n");
    let mut reg = built.registry.clone();
    reg.register(slug("doc/three"), "doc/three.md").unwrap();
    let report = validate(&reg, &r);
    let got: Vec<(&str, &str, &str)> = report.alias_clashes.iter().map(|c| (c.page.as_str(), c.reason, c.alias.as_str())).collect();
    assert_eq!(got, vec![("doc/three.md", "not-registered", "Later"), ("doc/two.md", "taken", "Shared")]);
    let clean = validate(&build(&r, Some(&reg)).registry, &r);
    assert_eq!(clean.alias_clashes.len(), 1, "only the contested alias is left");
}

#[test]
fn a_link_written_by_an_alias_is_not_dangling_for_the_validator() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\naliases: [Guide]\n---\n# Long\n");
    t.write("docs/user.md", "see [[Guide]] and [[doc/guide]] and [[Missing One]]\n");
    let r = roots(&t);
    let report = validate(&build(&r, None).registry, &r);
    assert_eq!(report.resolved, 2);
    assert_eq!(report.unresolved.len(), 1);
    assert!(report.dangling.is_empty());
}

#[test]
fn a_bare_name_found_by_file_name_and_by_alias_keeps_the_memory_first_rule() {
    let t = Tmp::new();
    t.write("docs/guide.md", "# Guide\n");
    t.write("docs/long.md", "---\naliases: [Guide]\n---\n# Long\n");
    let r = roots(&t);
    let reg = build(&r, None).registry;
    // `doc/guide` is the real slug of the first page, so the alias is refused and the bare name stays one page
    assert_eq!(resolve(&reg, &r, "Guide").unwrap().slug, "doc/guide");
    // an alias of another kind does clash with the file name of a page in a third kind
    t.write("memory/guide.md", "# Memory guide\n");
    t.write("memory/other.md", "---\naliases: [Guide]\n---\n# Other\n");
    let reg = build(&r, Some(&reg)).registry;
    assert_eq!(resolve(&reg, &r, "Guide").unwrap().slug, "mem/guide", "memory is searched first");
}

#[test]
fn the_command_answers_with_aliases_and_alias_clashes_and_resolves_by_alias() {
    let t = Tmp::new();
    t.write("docs/long-guide.md", "---\naliases: [Guide]\n---\n# Long guide\n");
    t.write("docs/other.md", "---\naliases: [Guide]\n---\n# Other\n");
    let out = t.0.join("reg.txt").display().to_string();
    let base = vec!["--root".to_string(), format!("doc={}", t.0.join("docs").display())];
    let mut a = base.clone();
    a.extend(["--out".to_string(), out.clone(), "registry-build".to_string()]);
    let (code, ans) = run(&a);
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"aliases\":[{\"slug\":\"doc/guide\",\"page\":\"doc/long-guide.md\"}]"), "{ans}");
    assert!(ans.contains("\"alias_clashes\":[{\"alias\":\"Guide\",\"page\":\"doc/other.md\",\"reason\":\"taken\",\"held_by\":\"doc/long-guide.md\"}]"), "{ans}");
    let mut b = vec!["--registry".to_string(), out.clone()];
    b.extend(base.clone());
    b.extend(["--no-text".to_string(), "resolve".to_string(), "Guide".to_string()]);
    let (code, ans) = run(&b);
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"slug\":\"doc/long-guide\""), "{ans}");
    let mut v = vec!["--registry".to_string(), out];
    v.extend(base);
    v.push("validate".to_string());
    let (code, ans) = run(&v);
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"alias_clashes\":1") && ans.contains("\"reason\":\"taken\""), "{ans}");
}

#[test]
fn a_page_held_by_two_folders_takes_no_alias_even_when_an_earlier_registry_has_its_slug() {
    let t = Tmp::new();
    t.write("docs/x.md", "---\naliases: [ex]\n---\n# X\n");
    t.write("docs2/x.md", "---\naliases: [ex]\n---\n# X\n");
    let mut r = Roots::new();
    r.add(Kind::Doc, t.0.join("docs"));
    r.add(Kind::Doc, t.0.join("docs2"));
    let mut earlier = Registry::new();
    earlier.register(slug("doc/x"), "doc/x.md").unwrap();
    let built = build(&r, Some(&earlier));
    assert!(built.aliases.is_empty() && built.alias_clashes.is_empty());
    assert!(built.registry.aliases().is_empty());
}

#[test]
fn a_page_whose_name_makes_no_slug_takes_no_alias_and_is_listed_skipped() {
    let t = Tmp::new();
    t.write("docs/!!!.md", "---\naliases: [fine]\n---\n# Odd\n");
    let built = build(&roots(&t), None);
    assert_eq!(built.skipped, vec!["doc/!!!.md".to_string()]);
    assert!(built.aliases.is_empty() && built.alias_clashes.is_empty());
}

#[cfg(unix)]
#[test]
fn a_page_file_that_cannot_be_read_is_listed_unchecked_and_adds_no_alias() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tmp::new();
    let locked = t.write("docs/locked.md", "---\naliases: [secret]\n---\n# L\n");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&locked).is_ok() {
        return; // a process allowed to read anything cannot make a file unreadable
    }
    let built = build(&roots(&t), None);
    assert!(built.aliases.is_empty());
    assert!(built.unchecked.iter().any(|u| u.ends_with("locked.md")), "{:?}", built.unchecked);
}

#[test]
fn a_block_list_ends_at_the_next_key_and_a_later_list_is_not_read_as_aliases() {
    assert_eq!(front_aliases("---\naliases:\n  - One\ntags:\n  - not-an-alias\n---\n"), vec!["One"]);
    assert_eq!(front_aliases("---\naliases:\ntags:\n  - not-an-alias\n---\n"), Vec::<String>::new());
}

#[test]
fn the_validator_does_not_judge_the_aliases_of_a_page_the_registry_does_not_know() {
    let t = Tmp::new();
    t.write("docs/new.md", "---\naliases: [Fresh]\n---\n# New\n");
    let report = validate(&Registry::new(), &roots(&t));
    assert!(report.alias_clashes.is_empty());
}

#[test]
fn registry_build_keeps_an_alias_in_each_front_matter_form() {
    let t = Tmp::new();
    t.write("docs/flow.md", "---\naliases: [Flow Alpha, Flow Beta]\n---\n# Flow\n");
    t.write("docs/comma.md", "---\naliases: Comma Alpha, Comma Beta\n---\n# Comma\n");
    t.write("docs/dash.md", "---\naliases:\n- Dash Alpha\n- Dash Beta\n---\n# Dash\n");
    let built = build(&roots(&t), None);
    for (alias, page) in [
        ("doc/flow-alpha", "doc/flow.md"),
        ("doc/flow-beta", "doc/flow.md"),
        ("doc/comma-alpha", "doc/comma.md"),
        ("doc/comma-beta", "doc/comma.md"),
        ("doc/dash-alpha", "doc/dash.md"),
        ("doc/dash-beta", "doc/dash.md"),
    ] {
        assert!(built.aliases.contains(&(alias.to_string(), page.to_string())), "{alias}: {:?}", built.aliases);
    }
    assert!(built.alias_clashes.is_empty());
}

#[test]
fn a_bracket_link_by_an_alias_answers_the_real_slug_and_the_slug_stays_put() {
    let t = Tmp::new();
    t.write("docs/plain.md", "# Plain\n");
    let r = roots(&t);
    let before = build(&r, None).registry;
    assert_eq!(before.slug_of("doc/plain.md"), Some(&slug("doc/plain")));
    t.write("docs/plain.md", "---\naliases: [Simple Name]\n---\n# Plain\n");
    let user = t.write("docs/user.md", "see [[Simple Name]]\n");
    let after = build(&r, Some(&before)).registry;
    assert_eq!(after.slug_of("doc/plain.md"), Some(&slug("doc/plain")), "slug unchanged after adding an alias");
    let text = std::fs::read_to_string(&user).unwrap();
    let start = text.find("[[").unwrap() + 2;
    let end = start + text[start..].find("]]").unwrap();
    let target = &text[start..end];
    assert_eq!(target, "Simple Name");
    let from_link = resolve(&after, &r, target).unwrap();
    let from_alias = resolve(&after, &r, "Simple Name").unwrap();
    assert_eq!(from_link.slug, "doc/plain");
    assert_eq!(from_alias.slug, "doc/plain");
    assert_eq!(from_link.requested, target);
    let report = validate(&after, &r);
    assert!(report.unresolved.is_empty() && report.dangling.is_empty());
}
