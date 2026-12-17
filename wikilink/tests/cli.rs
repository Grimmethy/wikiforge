mod common;
use common::Tmp;
use std::process::Command;
use wikilink::cli::run;
use wikilink::{Kind, Registry, Slug};

fn slug(s: &str) -> Slug {
    Slug::parse(s).unwrap()
}

/// A vault with two pages and a saved registry file; returns the folder and the argument prefix.
fn setup() -> (Tmp, Vec<String>) {
    let t = Tmp::new();
    t.write("vault/a.md", "# Alpha\nbody\n## Sec\nin sec\n");
    t.write("vault/b.md", "# Bravo\n[[vault/a]] and [[vault/a#Sec]]\n");
    let mut reg = Registry::new();
    reg.register(slug("vault/a"), "vault/a.md").unwrap();
    reg.register(slug("vault/b"), "vault/b.md").unwrap();
    reg.add_alias(slug("vault/old"), "vault/a.md").unwrap();
    let file = t.write("registry.txt", &reg.to_text());
    let args = vec![
        "--registry".to_string(),
        file.display().to_string(),
        "--root".to_string(),
        format!("vault={}", t.0.join("vault").display()),
    ];
    (t, args)
}

fn with(prefix: &[String], rest: &[&str]) -> Vec<String> {
    let mut v = prefix.to_vec();
    v.extend(rest.iter().map(|s| s.to_string()));
    v
}

#[test]
fn resolve_prints_one_json_line_and_exits_0() {
    let (_t, p) = setup();
    let (code, out) = run(&with(&p, &["resolve", "vault/a"]));
    assert_eq!(code, 0);
    assert!(out.starts_with("{\"ok\":true,\"slug\":\"vault/a\""), "{out}");
    assert!(out.contains("\"title\":\"Alpha\""));
    assert!(out.contains("\"page\":\"vault/b.md\""));
    assert!(!out.contains('\n'));
}

#[test]
fn no_text_leaves_the_page_text_out() {
    let (_t, p) = setup();
    let (code, out) = run(&with(&p, &["--no-text", "resolve", "vault/a"]));
    assert_eq!(code, 0);
    assert!(!out.contains("\"text\""));
    assert!(out.contains("\"title\":\"Alpha\""));
}

#[test]
fn resolve_with_a_heading_and_through_an_alias() {
    let (_t, p) = setup();
    let (code, out) = run(&with(&p, &["resolve", "vault/old#Sec"]));
    assert_eq!(code, 0);
    assert!(out.contains("\"slug\":\"vault/a\""));
    assert!(out.contains("\"requested\":\"vault/old\""));
    assert!(out.contains("\"alias\":true"));
    assert!(out.contains("\"text\":\"## Sec\\nin sec\""));
}

#[test]
fn backlinks_command_lists_each_link_with_its_line() {
    let (_t, p) = setup();
    let (code, out) = run(&with(&p, &["backlinks", "vault/a"]));
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "{\"ok\":true,\"slug\":\"vault/a\",\"backlinks\":[{\"page\":\"vault/b.md\",\"slug\":\"vault/b\",\"kind\":\"vault\",\"line\":2},{\"page\":\"vault/b.md\",\"slug\":\"vault/b\",\"kind\":\"vault\",\"line\":2}],\"unreadable\":[]}"
    );
}

#[test]
fn unknown_slug_exits_1_with_the_error_code() {
    let (_t, p) = setup();
    let (code, out) = run(&with(&p, &["resolve", "vault/none"]));
    assert_eq!(code, 1);
    assert!(out.starts_with("{\"ok\":false,\"error\":\"unknown-slug\""), "{out}");
    let (code, out) = run(&with(&p, &["backlinks", "vault/none"]));
    assert_eq!(code, 1);
    assert!(out.contains("unknown-slug"));
}

#[test]
fn a_bad_link_and_a_missing_root_exit_2() {
    let (_t, p) = setup();
    let (code, out) = run(&with(&p, &["resolve", "Not A Slug"]));
    assert_eq!(code, 2);
    assert!(out.contains("bad-link"));
    let (code, out) = run(&with(&p, &["backlinks", "Not A Slug"]));
    assert_eq!(code, 2);
    assert!(out.contains("bad-link"));
    // the registry knows a skill page but no skill folder is configured
    let (_t2, mut q) = setup();
    let skill_reg = {
        let mut r = Registry::new();
        r.register(slug("skill/x"), "skill/x.md").unwrap();
        r.to_text()
    };
    let f = _t2.write("skills-registry.txt", &skill_reg);
    q[1] = f.display().to_string();
    let (code, out) = run(&with(&q, &["resolve", "skill/x"]));
    assert_eq!(code, 2);
    assert!(out.contains("no-root-for-kind"));
}

#[test]
fn usage_and_setup_errors_exit_2_and_say_what_is_wrong() {
    let (t, p) = setup();
    let cases: Vec<(Vec<String>, &str)> = vec![
        (vec![], "usage"),
        (with(&p, &[]), "usage"),
        (with(&p, &["resolve"]), "usage"),
        (with(&p, &["resolve", "a", "b"]), "usage"),
        (with(&p, &["explode", "vault/a"]), "usage"),
        (with(&p, &["--bogus", "resolve", "vault/a"]), "usage"),
        (vec!["--root".into(), "vault".into(), "resolve".into(), "vault/a".into()], "usage"),
        (with(&p, &["--root", "nokind=/tmp", "resolve", "vault/a"]), "usage"),
        (vec!["--registry".into()], "usage"),
        (vec!["--registry".into(), t.0.join("absent.txt").display().to_string(), "resolve".into(), "vault/a".into()], "registry-unreadable"),
    ];
    for (args, error) in cases {
        let (code, out) = run(&args);
        assert_eq!(code, 2, "{args:?} -> {out}");
        assert!(out.contains(&format!("\"error\":\"{error}\"")), "{args:?} -> {out}");
    }
    let bad = t.write("bad-registry.txt", "this is not a registry\n");
    let (code, out) = run(&["--registry".to_string(), bad.display().to_string(), "resolve".to_string(), "vault/a".to_string()]);
    assert_eq!(code, 2);
    assert!(out.contains("registry-invalid"), "{out}");
}

#[test]
fn the_real_binary_prints_the_line_and_sets_the_exit_code() {
    let (_t, p) = setup();
    let exe = env!("CARGO_BIN_EXE_wikilink");
    let ok = Command::new(exe).args(with(&p, &["resolve", "vault/b"])).output().unwrap();
    assert_eq!(ok.status.code(), Some(0));
    let text = String::from_utf8(ok.stdout).unwrap();
    assert_eq!(text.lines().count(), 1);
    assert!(text.contains("\"title\":\"Bravo\""));
    let missing = Command::new(exe).args(with(&p, &["resolve", "vault/none"])).output().unwrap();
    assert_eq!(missing.status.code(), Some(1));
    let usage = Command::new(exe).output().unwrap();
    assert_eq!(usage.status.code(), Some(2));
    assert!(String::from_utf8(usage.stdout).unwrap().contains("\"error\":\"usage\""));
}

#[test]
fn kinds_in_roots_match_the_crate() {
    // every kind the crate knows can be named in --root
    let t = Tmp::new();
    let reg = t.write("r.txt", &Registry::new().to_text());
    for kind in Kind::ALL {
        let args = vec![
            "--registry".to_string(),
            reg.display().to_string(),
            "--root".to_string(),
            format!("{}={}", kind.prefix(), t.0.display()),
            "resolve".to_string(),
            format!("{}/x", kind.prefix()),
        ];
        let (code, out) = run(&args);
        assert_eq!(code, 1, "{kind:?}: {out}");
    }
}
