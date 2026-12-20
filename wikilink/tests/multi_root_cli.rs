// Through the command line only, so the same file also runs against the code from before repeated roots.
mod common;
use common::Tmp;
use wikilink::cli::run;

#[test]
fn two_folders_of_one_kind_resolve_a_page_from_each_and_report_a_same_named_page() {
    let t = Tmp::new();
    t.write("one/alpha.md", "# Alpha\n");
    t.write("one/same.md", "# Same one\n");
    t.write("two/beta.md", "# Beta\n");
    t.write("two/same.md", "# Same two\n");
    let reg = t.0.join("reg.txt").display().to_string();
    let one = format!("doc={}", t.0.join("one").display());
    let two = format!("doc={}", t.0.join("two").display());
    let call = |tail: &[&str]| {
        let mut args = vec!["--root".to_string(), one.clone(), "--root".to_string(), two.clone()];
        args.extend(tail.iter().map(|s| s.to_string()));
        run(&args)
    };
    let (code, built) = call(&["--out", &reg, "registry-build"]);
    assert_eq!(code, 0, "{built}");
    assert!(built.contains("\"clashes\":[{\"page\":\"doc/same.md\""), "{built}");
    for (slug, title) in [("doc/alpha", "Alpha"), ("doc/beta", "Beta")] {
        let (code, ans) = call(&["--registry", &reg, "--no-text", "resolve", slug]);
        assert_eq!(code, 0, "{ans}");
        assert!(ans.contains(&format!("\"title\":\"{title}\"")), "{ans}");
    }
    let (code, ans) = call(&["--registry", &reg, "validate"]);
    assert_eq!(code, 0, "{ans}");
    assert!(ans.contains("\"clashes\":[{\"page\":\"doc/same.md\""), "{ans}");
}
