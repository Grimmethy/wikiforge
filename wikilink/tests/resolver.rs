mod common;
use common::Tmp;
use wikilink::resolver::{backlinks, page_path, resolve, scan_pages, section, title_of, ResolveError, Roots};
use wikilink::{Kind, Registry, Slug};

fn slug(s: &str) -> Slug {
    Slug::parse(s).unwrap()
}

/// vault: a.md (title in front matter), b.md (H1), c.md (no title); mem: m.md; skills in a dot folder is skipped.
fn fixture() -> (Tmp, Roots, Registry) {
    let t = Tmp::new();
    t.write("vault/a.md", "---\ntitle: \"Alpha Page\"\n---\n# Not this\nSee [[vault/b]] and [[mem/m|the note]].\n");
    t.write("vault/b.md", "# Bravo\nintro\n## Part One\nfirst [[vault/a]]\n### Deep\nnested\n## Part Two\nsecond\n");
    t.write("vault/sub/c.md", "no heading here\n[[vault/a#Part]] [[vault/a]]\n");
    t.write("vault/.hidden/x.md", "[[vault/a]]\n");
    t.write("vault/notes.txt", "[[vault/a]]\n");
    t.write("mem/m.md", "# Memory\n[[vault/a]] and [[plain-name]]\n");
    let mut roots = Roots::new();
    roots.add(Kind::Vault, t.0.join("vault"));
    roots.add(Kind::Mem, t.0.join("mem"));
    let mut reg = Registry::new();
    reg.register(slug("vault/a"), "vault/a.md").unwrap();
    reg.register(slug("vault/b"), "vault/b.md").unwrap();
    reg.register(slug("vault/c"), "vault/sub/c.md").unwrap();
    reg.register(slug("mem/m"), "mem/m.md").unwrap();
    (t, roots, reg)
}

#[test]
fn title_prefers_front_matter_then_h1_then_file_stem() {
    assert_eq!(title_of("---\ntitle: Front\n---\n# Heading\n", "stem"), "Front");
    assert_eq!(title_of("---\ntitle: 'Quoted'\n---\n", "stem"), "Quoted");
    assert_eq!(title_of("# Heading\ntext", "stem"), "Heading");
    assert_eq!(title_of("---\nother: 1\n---\n# After block\n", "stem"), "After block");
    assert_eq!(title_of("text only", "stem"), "stem");
    assert_eq!(title_of("---\ntitle:\n---\ntext", "stem"), "stem");
    assert_eq!(title_of("## Not an H1\n", "stem"), "stem");
}

#[test]
fn a_first_line_that_only_starts_with_dashes_is_not_a_fence() {
    assert_eq!(title_of("---not a fence\ntitle: X\n---\ntext", "stem"), "stem");
}

#[test]
fn a_title_line_outside_the_front_matter_is_not_a_title() {
    assert_eq!(title_of("intro\n---\ntitle: nope\n---\n", "stem"), "stem");
}

#[test]
fn section_runs_to_the_next_heading_of_the_same_or_higher_level() {
    let text = "# Bravo\nintro\n## Part One\nfirst\n### Deep\nnested\n## Part Two\nsecond\n";
    assert_eq!(section(text, "Part One").unwrap(), "## Part One\nfirst\n### Deep\nnested");
    assert_eq!(section(text, "part two").unwrap(), "## Part Two\nsecond");
    assert_eq!(section(text, "Deep").unwrap(), "### Deep\nnested");
    assert_eq!(section(text, "Bravo").unwrap().lines().count(), 8);
    assert!(section(text, "Missing").is_none());
}

#[test]
fn a_hash_without_a_space_is_not_a_heading() {
    assert!(section("#tag\ntext\n", "tag").is_none());
}

#[test]
fn page_path_joins_under_the_kinds_folder_and_refuses_escapes() {
    let (t, roots, _) = fixture();
    assert_eq!(page_path(&roots, "vault/sub/c.md").unwrap(), t.0.join("vault").join("sub/c.md"));
    assert!(page_path(&roots, "vault/../mem/m.md").is_none());
    assert!(page_path(&roots, "vault//a.md").is_none());
    assert!(page_path(&roots, "skill/x.md").is_none());
    assert!(page_path(&roots, "nokind").is_none());
    assert!(page_path(&roots, "vault/").is_none());
}

#[test]
fn scan_finds_markdown_only_and_skips_dot_folders() {
    let (_t, roots, _) = fixture();
    let (pages, unreadable) = scan_pages(&roots);
    let ids: Vec<&str> = pages.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, vec!["mem/m.md", "vault/a.md", "vault/b.md", "vault/sub/c.md"]);
    assert!(unreadable.is_empty());
}

#[test]
fn an_unreadable_root_is_listed_not_fatal() {
    let t = Tmp::new();
    t.write("vault/a.md", "# A\n");
    let mut roots = Roots::new();
    roots.add(Kind::Vault, t.0.join("vault"));
    roots.add(Kind::Doc, t.0.join("missing-folder"));
    let (pages, unreadable) = scan_pages(&roots);
    assert_eq!(pages.len(), 1);
    assert_eq!(unreadable.len(), 1);
    assert!(unreadable[0].ends_with("missing-folder"));
}

#[test]
fn resolve_returns_title_text_and_backlinks() {
    let (_t, roots, reg) = fixture();
    let r = resolve(&reg, &roots, "vault/a").unwrap();
    assert_eq!(r.slug, "vault/a");
    assert_eq!(r.title, "Alpha Page");
    assert!(r.text.contains("See [[vault/b]]"));
    assert!(!r.alias);
    assert_eq!(r.heading, None);
    let from: Vec<(&str, usize)> = r.backlinks.iter().map(|b| (b.page.as_str(), b.line)).collect();
    // b.md line 4, c.md lines 2 (twice: one with a heading, one without), m.md line 2; the dot folder and .txt are not scanned.
    assert_eq!(from, vec![("mem/m.md", 2), ("vault/b.md", 4), ("vault/sub/c.md", 2), ("vault/sub/c.md", 2)]);
    assert_eq!(r.backlinks[0].slug.as_deref(), Some("mem/m"));
    assert_eq!(r.backlinks[0].kind, "mem");
}

#[test]
fn a_page_does_not_backlink_itself() {
    let t = Tmp::new();
    t.write("vault/a.md", "# A\n[[vault/a]]\n");
    let mut roots = Roots::new();
    roots.add(Kind::Vault, t.0.join("vault"));
    let mut reg = Registry::new();
    reg.register(slug("vault/a"), "vault/a.md").unwrap();
    assert!(resolve(&reg, &roots, "vault/a").unwrap().backlinks.is_empty());
}

#[test]
fn resolve_with_a_heading_returns_only_that_section() {
    let (_t, roots, reg) = fixture();
    let r = resolve(&reg, &roots, "vault/b#Part One").unwrap();
    assert_eq!(r.heading.as_deref(), Some("Part One"));
    assert_eq!(r.text, "## Part One\nfirst [[vault/a]]\n### Deep\nnested");
    assert_eq!(r.title, "Bravo");
}

#[test]
fn a_missing_heading_is_an_error_naming_it() {
    let (_t, roots, reg) = fixture();
    let e = resolve(&reg, &roots, "vault/b#Nope").unwrap_err();
    assert_eq!(e, ResolveError::HeadingMissing { slug: "vault/b".into(), heading: "Nope".into() });
    assert_eq!(e.code(), "heading-missing");
    assert_eq!(e.exit_code(), 1);
}

#[test]
fn an_empty_heading_after_the_hash_means_the_whole_page() {
    let (_t, roots, reg) = fixture();
    let r = resolve(&reg, &roots, "vault/b#").unwrap();
    assert_eq!(r.heading, None);
    assert!(r.text.starts_with("# Bravo"));
}

#[test]
fn an_alias_resolves_to_the_canonical_page_and_its_backlinks_count() {
    let (t, roots, mut reg) = fixture();
    reg.add_alias(slug("vault/old-a"), "vault/a.md").unwrap();
    t.write("vault/d.md", "# D\n[[vault/old-a]]\n");
    let r = resolve(&reg, &roots, "vault/old-a").unwrap();
    assert!(r.alias);
    assert_eq!(r.slug, "vault/a");
    assert_eq!(r.requested, "vault/old-a");
    assert!(r.backlinks.iter().any(|b| b.page == "vault/d.md"));
}

#[test]
fn unknown_slug_bad_link_and_missing_root_are_different_errors() {
    let (_t, roots, reg) = fixture();
    let e = resolve(&reg, &roots, "vault/nothing").unwrap_err();
    assert_eq!(e, ResolveError::UnknownSlug("vault/nothing".into()));
    assert_eq!(e.exit_code(), 1);
    let e = resolve(&reg, &roots, "Not A Slug").unwrap_err();
    assert_eq!(e.code(), "bad-link");
    assert_eq!(e.exit_code(), 2);
    let mut reg2 = Registry::new();
    reg2.register(slug("skill/x"), "skill/x.md").unwrap();
    let e = resolve(&reg2, &roots, "skill/x").unwrap_err();
    assert_eq!(e, ResolveError::NoRootForKind("skill".into()));
    assert_eq!(e.exit_code(), 2);
}

#[test]
fn a_registered_page_whose_file_is_gone_is_page_missing() {
    let (t, roots, reg) = fixture();
    std::fs::remove_file(t.0.join("vault/b.md")).unwrap();
    let e = resolve(&reg, &roots, "vault/b").unwrap_err();
    assert_eq!(e.code(), "page-missing");
    assert_eq!(e.exit_code(), 1);
}

#[test]
fn backlinks_of_an_unknown_slug_is_empty() {
    let (_t, roots, reg) = fixture();
    let (found, _) = backlinks(&reg, &roots, &slug("vault/zzz"));
    assert!(found.is_empty());
}

#[test]
fn bare_links_are_not_backlinks() {
    let (_t, roots, reg) = fixture();
    let r = resolve(&reg, &roots, "mem/m").unwrap();
    // only a.md links to mem/m; m.md's own [[plain-name]] is a bare link and counts for nothing.
    assert_eq!(r.backlinks.len(), 1);
    assert_eq!(r.backlinks[0].page, "vault/a.md");
}

#[test]
fn json_has_every_field_and_escapes_text() {
    let t = Tmp::new();
    t.write("vault/q.md", "# Q \"quoted\"\nline\twith tab and \\ slash\n");
    let mut roots = Roots::new();
    roots.add(Kind::Vault, t.0.join("vault"));
    let mut reg = Registry::new();
    reg.register(slug("vault/q"), "vault/q.md").unwrap();
    let r = resolve(&reg, &roots, "vault/q").unwrap();
    let j = r.to_json(true);
    assert!(j.starts_with("{\"ok\":true,\"slug\":\"vault/q\""));
    assert!(j.contains("\"title\":\"Q \\\"quoted\\\"\""));
    assert!(j.contains("\\t"));
    assert!(j.contains("\\\\ slash"));
    assert!(j.contains("\"backlinks\":[]"));
    assert!(j.contains("\"unreadable\":[]"));
    assert!(!j.contains('\n'));
    let no_text = r.to_json(false);
    assert!(!no_text.contains("\"text\""));
}
