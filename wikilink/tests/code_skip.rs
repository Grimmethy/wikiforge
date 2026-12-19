mod common;
use common::Tmp;
use wikilink::propose::propose;
use wikilink::registry_build::build;
use wikilink::resolver::{backlinks, Roots};
use wikilink::validate::validate;
use wikilink::{Kind, Slug};

// One page that holds the same link text four ways: as a real link, in an inline code span, in a backtick fence
// and in a tilde fence. Only the real links count, and validate, propose and backlinks must say the same.
const PAGE: &str = "real [[doc/target]] and real [[ghost-name]]\n\
`[[doc/target]]` and ``[[doc/missing]] with ` inside`` and `[[code-ghost]]`\n\
```text\n[[doc/target]]\n[[doc/missing]]\n[[code-ghost]]\n```\n\
~~~\n[[doc/target]]\n[[code-ghost]]\n~~~\n\
after the blocks [[doc/missing]]\n";

fn setup() -> (Tmp, Roots) {
    let t = Tmp::new();
    t.write("docs/target.md", "# Target\n");
    t.write("docs/page.md", PAGE);
    let mut r = Roots::new();
    r.add(Kind::Doc, t.0.join("docs"));
    (t, r)
}

#[test]
fn links_in_code_spans_and_fenced_blocks_are_not_counted_by_validate() {
    let (_t, r) = setup();
    let reg = build(&r, None).registry;
    let rep = validate(&reg, &r);
    assert_eq!(rep.links, 3, "doc/target, ghost-name and the doc/missing after the blocks");
    assert_eq!(rep.resolved, 1);
    assert_eq!(rep.dangling.len(), 1);
    assert_eq!(rep.dangling[0].link, "[[doc/missing]]");
    assert_eq!(rep.dangling[0].line, 12, "the line number is the page's own line");
    assert_eq!(rep.unresolved.len(), 1);
    assert_eq!(rep.unresolved[0].link, "[[ghost-name]]");
}

#[test]
fn validate_propose_and_backlinks_agree_on_a_page_with_links_in_code_and_outside() {
    let (_t, r) = setup();
    let reg = build(&r, None).registry;
    let rep = validate(&reg, &r);
    let props = propose(&reg, &r);
    let (back, _) = backlinks(&reg, &r, &Slug::parse("doc/target").unwrap());
    let not_resolved = rep.dangling.len() + rep.ambiguous.len() + rep.unresolved.len();
    assert_eq!(rep.links, rep.resolved + not_resolved);
    assert_eq!(props.proposals.len(), not_resolved, "propose has one proposal per link validate does not resolve");
    assert_eq!(props.proposals.len(), 2);
    assert_eq!(back.len(), rep.resolved, "the one resolved link is the one real link to doc/target");
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].line, 1);
    let lines: Vec<usize> = props.proposals.iter().map(|p| p.line).collect();
    assert!(lines.contains(&1) && lines.contains(&12), "{lines:?}");
}
