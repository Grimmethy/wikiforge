mod common;
use common::Tmp;
use std::path::Path;
use std::process::Command;
use wikilink::cli::run;
use wikilink::registry_build::{build, save, slug_name};
use wikilink::resolver::Roots;
use wikilink::{Kind, Registry, Slug};

fn roots(t: &Tmp, pairs: &[(Kind, &str)]) -> Roots {
    let mut r = Roots::new();
    for (k, d) in pairs {
        r.add(*k, t.0.join(d));
    }
    r
}

fn slug(s: &str) -> Slug {
    Slug::parse(s).unwrap()
}

#[test]
fn the_slug_name_comes_from_the_path() {
    assert_eq!(slug_name("skill/feature-manager/SKILL.md"), "feature-manager");
    assert_eq!(slug_name("doc/guide/README.md"), "guide");
    assert_eq!(slug_name("doc/guide/Index.md"), "guide");
    assert_eq!(slug_name("doc/README.md"), "README");
    assert_eq!(slug_name("doc/skill.md"), "skill");
    assert_eq!(slug_name("mem/Project Notes.md"), "Project Notes");
    assert_eq!(slug_name("vault/a/b/c.md"), "a/b/c");
    assert_eq!(slug_name("vault/a/skillful.md"), "a/skillful");
}

#[test]
fn every_page_gets_a_slug_and_the_registry_resolves_it() {
    let t = Tmp::new();
    t.write("skills/feature-manager/SKILL.md", "# Feature manager\n");
    t.write("skills/principles/SKILL.md", "# Principles\n");
    t.write("memory/Some Note.md", "# Some note\n");
    t.write("memory/.hidden/x.md", "hidden\n");
    t.write("memory/notes.txt", "not a page\n");
    let r = roots(&t, &[(Kind::Skill, "skills"), (Kind::Mem, "memory")]);
    let built = build(&r, None);
    assert_eq!(built.pages, 3);
    let slugs: Vec<&str> = built.added.iter().map(|(s, _)| s.as_str()).collect();
    assert_eq!(slugs, vec!["skill/feature-manager", "skill/principles", "mem/some-note"]);
    assert_eq!(built.registry.len(), 3);
    assert!(built.numbered.is_empty() && built.gone.is_empty() && built.skipped.is_empty() && built.unchecked.is_empty());
    assert_eq!(built.registry.page_of(&slug("skill/feature-manager")), Some("skill/feature-manager/SKILL.md"));
}

#[test]
fn a_page_that_has_a_slug_keeps_it_and_a_new_page_takes_a_free_one() {
    let t = Tmp::new();
    t.write("docs/a.md", "# A\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let first = build(&r, None).registry;
    t.write("docs/b.md", "# B\n");
    let second = build(&r, Some(&first));
    assert_eq!(second.added, vec![("doc/b".to_string(), "doc/b.md".to_string())]);
    assert_eq!(second.registry.slug_of("doc/a.md"), first.slug_of("doc/a.md"));
    let third = build(&r, Some(&second.registry));
    assert!(third.added.is_empty());
    assert_eq!(third.registry, second.registry);
}

#[test]
fn two_pages_that_want_one_slug_get_numbers_and_the_first_met_keeps_the_plain_one() {
    let t = Tmp::new();
    t.write("docs/Guide.md", "# one\n");
    t.write("docs/guide.md", "# two\n");
    t.write("docs/guide-2.md", "# three\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let built = build(&r, None);
    let map: Vec<(&str, &str)> = built.added.iter().map(|(s, p)| (s.as_str(), p.as_str())).collect();
    assert_eq!(map, vec![("doc/guide", "doc/Guide.md"), ("doc/guide-2", "doc/guide-2.md"), ("doc/guide-3", "doc/guide.md")]);
    assert_eq!(built.numbered, vec![("doc/guide-3".to_string(), "doc/guide.md".to_string())]);
}

#[test]
fn a_slug_that_is_an_alias_is_not_reused() {
    let t = Tmp::new();
    t.write("docs/old.md", "# old\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let mut earlier = build(&r, None).registry;
    earlier.add_alias(slug("doc/renamed"), "doc/old.md").unwrap();
    t.write("docs/renamed.md", "# new page with the alias name\n");
    let built = build(&r, Some(&earlier));
    assert_eq!(built.added, vec![("doc/renamed-2".to_string(), "doc/renamed.md".to_string())]);
    assert_eq!(built.registry.canonical(&slug("doc/renamed")), Some(slug("doc/old")));
    assert_eq!(built.numbered, built.added);
}

#[test]
fn a_page_gone_from_disk_stays_in_the_registry_and_is_listed() {
    let t = Tmp::new();
    t.write("docs/a.md", "# A\n");
    t.write("docs/b.md", "# B\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let first = build(&r, None).registry;
    std::fs::remove_file(t.0.join("docs/b.md")).unwrap();
    let built = build(&r, Some(&first));
    assert_eq!(built.pages, 1);
    assert_eq!(built.gone, vec![("doc/b".to_string(), "doc/b.md".to_string())]);
    assert_eq!(built.registry.page_of(&slug("doc/b")), Some("doc/b.md"));
    let j = built.to_json("reg.txt");
    assert!(j.contains("\"pages\":1,\"slugs\":2") && j.contains("\"gone\":[{\"slug\":\"doc/b\""), "{j}");
    assert_eq!(built.registry.len(), 2);
}

#[test]
fn a_page_of_a_kind_with_no_folder_is_not_called_gone() {
    let t = Tmp::new();
    t.write("docs/a.md", "# A\n");
    t.write("mems/m.md", "# M\n");
    let both = roots(&t, &[(Kind::Doc, "docs"), (Kind::Mem, "mems")]);
    let first = build(&both, None).registry;
    let only_docs = roots(&t, &[(Kind::Doc, "docs")]);
    let built = build(&only_docs, Some(&first));
    assert!(built.gone.is_empty(), "{:?}", built.gone);
    assert_eq!(built.registry.len(), 2);
}

#[test]
fn a_name_that_cannot_make_a_slug_is_skipped_and_listed() {
    let t = Tmp::new();
    t.write("docs/---.md", "# dashes\n");
    t.write("docs/ok.md", "# ok\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let built = build(&r, None);
    assert_eq!(built.skipped, vec!["doc/---.md".to_string()]);
    assert_eq!(built.added.len(), 1);
}

#[cfg(unix)]
#[test]
fn an_unreadable_folder_is_listed_as_unchecked_and_its_known_pages_are_not_called_gone() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tmp::new();
    t.write("docs/a.md", "# A\n");
    t.write("docs/locked/b.md", "# B\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let first = build(&r, None).registry;
    let locked = t.0.join("docs/locked");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&locked).is_ok() {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        return; // a process that can read anything cannot make this case
    }
    let built = build(&r, Some(&first));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(built.unchecked, vec![locked.display().to_string()]);
    assert!(built.gone.is_empty(), "{:?}", built.gone);
    assert_eq!(built.registry.len(), 2);
}

#[test]
fn the_saved_text_reads_back_to_the_same_registry_and_replaces_the_file_whole() {
    let t = Tmp::new();
    t.write("docs/a.md", "# A\n");
    let r = roots(&t, &[(Kind::Doc, "docs")]);
    let built = build(&r, None);
    let out = t.0.join("registry.txt");
    std::fs::write(&out, "old content that must be replaced").unwrap();
    save(&built.registry, &out).unwrap();
    let back = Registry::from_text(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(back, built.registry);
    let left: Vec<String> = std::fs::read_dir(&t.0).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.contains("tmp")).collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(save(&built.registry, &t.0.join("no-such-folder/registry.txt")).is_err());
}

fn args(t: &Tmp, words: &[&str]) -> Vec<String> {
    let mut v = vec!["--root".to_string(), format!("doc={}", t.0.join("docs").display())];
    v.extend(words.iter().map(|s| s.to_string()));
    v
}

#[test]
fn the_command_builds_saves_and_the_result_resolves_through_the_same_command_line() {
    let t = Tmp::new();
    t.write("docs/Alpha.md", "# Alpha title\nbody\n");
    let out = t.0.join("reg.txt").display().to_string();
    let (code, ans) = run(&args(&t, &["--out", &out, "registry-build"]));
    assert_eq!(code, 0, "{ans}");
    assert!(ans.starts_with("{\"ok\":true,\"out\":"), "{ans}");
    assert!(ans.contains("\"pages\":1,\"slugs\":1") && ans.contains("\"slug\":\"doc/alpha\""), "{ans}");
    assert!(!ans.contains('\n'));
    let (code, ans) = run(&args(&t, &["--registry", &out, "--no-text", "resolve", "doc/alpha"]));
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("Alpha title"), "{ans}");
    t.write("docs/Beta.md", "# Beta\n");
    let (code, ans) = run(&args(&t, &["--registry", &out, "--out", &out, "registry-build"]));
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"slugs\":2") && ans.contains("\"added\":[{\"slug\":\"doc/beta\""), "{ans}");
}

#[test]
fn command_line_problems_have_their_codes() {
    let t = Tmp::new();
    t.write("docs/a.md", "# A\n");
    let out = t.0.join("reg.txt").display().to_string();
    let (code, ans) = run(&args(&t, &["registry-build"]));
    assert_eq!((code, ans.contains("--out")), (2, true));
    let (code, ans) = run(&["--out".to_string(), out.clone(), "registry-build".to_string()]);
    assert_eq!((code, ans.contains("--root")), (2, true));
    let (code, ans) = run(&args(&t, &["--registry", &t.0.join("missing.txt").display().to_string(), "--out", &out, "registry-build"]));
    assert_eq!((code, ans.contains("registry-unreadable")), (2, true));
    t.write("bad.txt", "not a registry line\n");
    let (code, ans) = run(&args(&t, &["--registry", &t.0.join("bad.txt").display().to_string(), "--out", &out, "registry-build"]));
    assert_eq!((code, ans.contains("registry-invalid")), (2, true));
    let (code, ans) = run(&args(&t, &["--out", &t.0.join("nope/reg.txt").display().to_string(), "registry-build"]));
    assert_eq!((code, ans.contains("\"error\":\"write-failed\"")), (1, true));
    let (code, _) = run(&args(&t, &["--out", &out, "registry-build", "extra"]));
    assert_eq!(code, 2);
    assert!(!Path::new(&out).exists(), "no registry is written when the call was wrong");
}

#[test]
fn the_real_binary_exits_with_the_code() {
    let t = Tmp::new();
    t.write("docs/a.md", "# A\n");
    let out = t.0.join("reg.txt").display().to_string();
    let exe = env!("CARGO_BIN_EXE_wikilink");
    let ok = Command::new(exe).args(args(&t, &["--out", &out, "registry-build"])).output().unwrap();
    assert_eq!(ok.status.code(), Some(0));
    assert_eq!(String::from_utf8(ok.stdout).unwrap().lines().count(), 1);
    let bad = Command::new(exe).args(args(&t, &["registry-build"])).output().unwrap();
    assert_eq!(bad.status.code(), Some(2));
}
