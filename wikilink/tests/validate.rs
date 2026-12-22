mod common;
use common::Tmp;
use wikilink::cli::run;
use wikilink::resolver::Roots;
use wikilink::validate::validate;
use wikilink::{Kind, Registry, Slug};

fn slug(s: &str) -> Slug {
    Slug::parse(s).unwrap()
}

/// vault: good.md (links of every sort), target.md, gone.md (registered, file removed after), twin/dup.md, other/dup.md;
/// mem: note.md and a vault page also named note.md (memory wins).
fn fixture() -> (Tmp, Roots, Registry) {
    let t = Tmp::new();
    t.write(
        "vault/good.md",
        "# Good\n[[vault/target]] fine\n[[vault/old-target#Sec|t]] alias\n[[vault/nope]] dangling\n[[vault/gone]] missing file\nbare [[Target]] ok\n[[dup]] ambiguous\n[[nothing-here]] unresolved\n[[note]] memory first\nnot a link [x]\n",
    );
    t.write("vault/target.md", "# Target\n");
    t.write("vault/gone.md", "# Gone\n");
    t.write("vault/twin/dup.md", "# Dup one\n");
    t.write("vault/other/dup.md", "# Dup two\n");
    t.write("vault/note.md", "# Vault note\n");
    t.write("mem/note.md", "# Memory note\n");
    let mut roots = Roots::new();
    roots.add(Kind::Vault, t.0.join("vault"));
    roots.add(Kind::Mem, t.0.join("mem"));
    let mut reg = Registry::new();
    for (s, page) in [
        ("vault/good", "vault/good.md"),
        ("vault/target", "vault/target.md"),
        ("vault/gone", "vault/gone.md"),
        ("vault/dup-one", "vault/twin/dup.md"),
        ("vault/dup-two", "vault/other/dup.md"),
        ("vault/note", "vault/note.md"),
        ("mem/note", "mem/note.md"),
    ] {
        reg.register(slug(s), page).unwrap();
    }
    reg.add_alias(slug("vault/old-target"), "vault/target.md").unwrap();
    std::fs::remove_file(t.0.join("vault/gone.md")).unwrap();
    (t, roots, reg)
}

#[test]
fn every_link_lands_in_exactly_one_group_with_its_line_and_text() {
    let (_t, roots, reg) = fixture();
    let r = validate(&reg, &roots);
    assert_eq!(r.links, 8);
    assert_eq!(r.resolved, 4); // target, alias, bare Target, bare note (memory first)
    let d: Vec<(usize, &str, &str)> = r.dangling.iter().map(|f| (f.line, f.link.as_str(), f.reason.as_str())).collect();
    assert_eq!(d, vec![(4, "[[vault/nope]]", "unknown-slug"), (5, "[[vault/gone]]", "page-missing")]);
    assert_eq!(r.ambiguous.len(), 1);
    assert_eq!(r.ambiguous[0].line, 7);
    assert_eq!(r.ambiguous[0].page, "vault/good.md");
    assert_eq!(
        r.ambiguous[0].candidates,
        vec![("vault/dup-one".to_string(), "vault/twin/dup.md".to_string()), ("vault/dup-two".to_string(), "vault/other/dup.md".to_string())]
    );
    assert_eq!(r.unresolved.len(), 1);
    assert_eq!((r.unresolved[0].line, r.unresolved[0].link.as_str()), (8, "[[nothing-here]]"));
    assert_eq!(r.resolved + r.dangling.len() + r.ambiguous.len() + r.unresolved.len(), r.links);
    assert!(r.unchecked.is_empty());
}

#[test]
fn pages_are_counted_and_dot_folders_are_not_read() {
    let (t, roots, reg) = fixture();
    t.write("vault/.hidden/x.md", "[[vault/nope]]\n");
    let r = validate(&reg, &roots);
    assert_eq!(r.pages, 6);
    assert_eq!(r.dangling.len(), 2);
}

#[test]
fn an_empty_vault_has_nothing_to_report() {
    let t = Tmp::new();
    t.write("vault/plain.md", "no links at all\n");
    let mut roots = Roots::new();
    roots.add(Kind::Vault, t.0.join("vault"));
    let r = validate(&Registry::new(), &roots);
    assert_eq!((r.pages, r.links, r.resolved), (1, 0, 0));
    assert!(r.dangling.is_empty() && r.ambiguous.is_empty() && r.unresolved.is_empty() && r.unchecked.is_empty());
}

#[test]
fn a_folder_that_cannot_be_read_is_listed_unchecked_and_the_rest_is_still_checked() {
    let (t, mut roots, reg) = fixture();
    roots.add(Kind::Doc, t.0.join("no-such-folder"));
    let r = validate(&reg, &roots);
    assert_eq!(r.unchecked.len(), 1);
    assert!(r.unchecked[0].ends_with("no-such-folder"));
    assert_eq!(r.dangling.len(), 2);
}

#[test]
fn a_slug_whose_kind_has_no_folder_is_judged_by_the_registry_alone() {
    let t = Tmp::new();
    t.write("vault/a.md", "[[skill/x]] [[skill/y]]\n");
    let mut roots = Roots::new();
    roots.add(Kind::Vault, t.0.join("vault"));
    let mut reg = Registry::new();
    reg.register(slug("skill/x"), "skill/x.md").unwrap();
    let r = validate(&reg, &roots);
    assert_eq!(r.resolved, 1);
    assert_eq!(r.dangling.len(), 1);
    assert_eq!(r.dangling[0].link, "[[skill/y]]");
}

#[test]
fn json_has_counts_lists_and_escapes_the_link_text() {
    let t = Tmp::new();
    t.write("vault/a.md", "[[we\"ird]]\n");
    let mut roots = Roots::new();
    roots.add(Kind::Vault, t.0.join("vault"));
    let j = validate(&Registry::new(), &roots).to_json();
    assert!(j.starts_with("{\"ok\":true,\"pages\":1,\"links\":1,\"resolved\":0,\"counts\":{\"dangling\":0,\"ambiguous\":0,\"unresolved\":1,\"unchecked\":0,\"alias_clashes\":0}"), "{j}");
    assert!(j.contains("\"unresolved\":[{\"page\":\"vault/a.md\",\"line\":1,\"link\":\"[[we\\\"ird]]\"}]"), "{j}");
    assert!(!j.contains('\n'));
    let (_t2, roots2, reg2) = fixture();
    let j2 = validate(&reg2, &roots2).to_json();
    assert!(j2.contains("\"reason\":\"unknown-slug\""));
    assert!(j2.contains("\"candidates\":[{\"slug\":\"vault/dup-one\",\"page\":\"vault/twin/dup.md\"}"));
    assert!(j2.contains("\"counts\":{\"dangling\":2,\"ambiguous\":1,\"unresolved\":1,\"unchecked\":0,\"alias_clashes\":0}"));
}

#[test]
fn the_validate_command_prints_one_json_line_and_exits_0_even_with_findings() {
    let (t, _roots, reg) = fixture();
    let file = t.write("registry.txt", &reg.to_text());
    let args: Vec<String> = vec![
        "--registry".into(),
        file.display().to_string(),
        "--root".into(),
        format!("vault={}", t.0.join("vault").display()),
        "--root".into(),
        format!("mem={}", t.0.join("mem").display()),
        "validate".into(),
    ];
    let (code, out) = run(&args);
    assert_eq!(code, 0);
    assert!(out.starts_with("{\"ok\":true,\"pages\":6,\"links\":8,\"resolved\":4"), "{out}");
    assert!(!out.contains('\n'));
    let mut extra = args.clone();
    extra.push("something".into());
    let (code, out) = run(&extra);
    assert_eq!(code, 2);
    assert!(out.contains("\"error\":\"usage\""));
    let exe = env!("CARGO_BIN_EXE_wikilink");
    let real = std::process::Command::new(exe).args(&args).output().unwrap();
    assert_eq!(real.status.code(), Some(0));
    assert_eq!(String::from_utf8(real.stdout).unwrap().trim_end(), out_of(&args));
}

fn out_of(args: &[String]) -> String {
    run(args).1
}

#[test]
fn validate_changes_nothing_on_disk() {
    let (t, roots, reg) = fixture();
    let before = std::fs::read_to_string(t.0.join("vault/good.md")).unwrap();
    let _ = validate(&reg, &roots);
    assert_eq!(std::fs::read_to_string(t.0.join("vault/good.md")).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn a_page_file_that_cannot_be_read_is_listed_unchecked() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tmp::new();
    t.write("vault/ok.md", "[[vault/nope]]\n");
    let locked = t.write("vault/locked.md", "[[vault/nope]]\n");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let mut roots = Roots::new();
    roots.add(Kind::Vault, t.0.join("vault"));
    let r = validate(&Registry::new(), &roots);
    // a process allowed to read anything (root) cannot make a file unreadable: then there is nothing to check
    if std::fs::read(&locked).is_ok() {
        return;
    }
    assert_eq!(r.unchecked.len(), 1);
    assert!(r.unchecked[0].ends_with("locked.md"));
    assert_eq!(r.pages, 2);
    assert_eq!(r.dangling.len(), 1);
}
