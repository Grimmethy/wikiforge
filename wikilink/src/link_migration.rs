//! Deterministic link proposals from a validate::Report. One proposal per finding, no model call.
//!
//! For every dangling (unknown-slug), ambiguous or unresolved finding in `report`, this module
//! tries to land the link on a real slug in `registry`:
//!
//! 1. **Exact slug match.** If the link's target (the slug for a dangling unknown-slug finding,
//!    or the bare name parsed as a slug) exists in the registry as a slug or alias, emit a
//!    proposal with `reason = "exact"`.
//! 2. **Normalized-title match.** Otherwise, normalize the target (lowercase, strip
//!    non-alphanumerics) and compare it against every page's title (the page id with the kind
//!    prefix and `.md` suffix stripped, also normalized). If one matches, emit with
//!    `reason = "title"`.
//! 3. **No proposal.** If neither pass lands, the finding is dropped silently.
//!
//! The function takes references, mutates nothing and calls no model endpoints. Iteration over
//! the registry is over a `BTreeMap`, so the same input always produces the same output.

use crate::validate::{self, Finding};
use crate::{parse_links, Registry, Target};

/// A link-proposal produced from one finding: the original link and the slug we would route it to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    /// The page the original link is written in (a page id).
    pub page: String,
    /// The line number of the link in that page.
    pub line: usize,
    /// The link exactly as written, brackets included.
    pub link: String,
    /// The slug we propose the link should point at.
    pub proposed_slug: String,
    /// Why this slug was chosen: `"exact"` (the target is itself a known slug) or `"title"`
    /// (the target matches a page's normalized title).
    pub reason: String,
}

/// Run every finding in `report` through the proposer. Only dangling (unknown-slug), ambiguous
/// and unresolved findings are considered; everything else is skipped.
pub fn propose(registry: &Registry, report: &validate::Report) -> Vec<Proposal> {
    let mut out = Vec::new();
    for f in report.dangling.iter().chain(report.ambiguous.iter()).chain(report.unresolved.iter()) {
        if let Some(p) = propose_one(registry, f) {
            out.push(p);
        }
    }
    out
}

fn propose_one(registry: &Registry, f: &Finding) -> Option<Proposal> {
    // Skip dangling findings whose page exists but whose file is missing: the slug is known,
    // there is nothing to migrate.
    if f.reason == "page-missing" {
        return None;
    }
    let target = target_from_finding(f)?;
    // Pass 1: exact slug match.
    if let Some(slug) = try_exact(registry, &target) {
        return Some(Proposal {
            page: f.page.clone(),
            line: f.line,
            link: f.link.clone(),
            proposed_slug: slug,
            reason: "exact".to_string(),
        });
    }
    // Pass 2: normalized-title match.
    if let Some(slug) = try_title(registry, &target) {
        return Some(Proposal {
            page: f.page.clone(),
            line: f.line,
            link: f.link.clone(),
            proposed_slug: slug,
            reason: "title".to_string(),
        });
    }
    None
}

/// Pull the link's target text out of a finding. Dangling (unknown-slug) and the bare groups all
/// carry a `[[...]]` link; we parse it to recover the inner text.
fn target_from_finding(f: &Finding) -> Option<String> {
    let links = parse_links(&f.link);
    let inner = links.first()?.target.as_inner()?;
    Some(inner)
}

/// The text inside a link target, without brackets.
trait Inner {
    fn as_inner(&self) -> Option<String>;
}
impl Inner for Target {
    fn as_inner(&self) -> Option<String> {
        match self {
            Target::Slug(s) => Some(s.as_str().to_string()),
            Target::Bare(b) => Some(b.clone()),
        }
    }
}

/// Pass 1: does the target itself parse as a slug and is it in the registry?
fn try_exact(registry: &Registry, target: &str) -> Option<String> {
    let slug = crate::Slug::parse(target).ok()?;
    registry.canonical(&slug).map(|s| s.as_str().to_string())
}

/// Pass 2: normalize the target and scan every page's title for a match. Iteration is over
/// `pages` (a `BTreeMap`), so the first match is deterministic.
fn try_title(registry: &Registry, target: &str) -> Option<String> {
    let norm = normalize(target);
    for (slug, page_id) in &registry.pages {
        let title = title_of(page_id);
        if normalize(&title) == norm {
            return Some(slug.as_str().to_string());
        }
    }
    None
}

/// Lowercase, keep only ASCII letters and digits.
fn normalize(s: &str) -> String {
    s.to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

/// The "title" of a page is its id without the kind prefix and without a trailing `.md`.
///
/// Page ids are `kind/...` (e.g. `skill/chrome-ui-session`, `vault/note.md`). The title is the
/// part after the first `/`, with `.md` stripped if present.
fn title_of(page_id: &str) -> &str {
    let rest = page_id.split_once('/').map(|(_, r)| r).unwrap_or(page_id);
    rest.strip_suffix(".md").unwrap_or(rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Registry, Slug};

    fn slug(s: &str) -> Slug {
        Slug::parse(s).unwrap()
    }

    fn reg_with(pages: &[(&str, &str)]) -> Registry {
        let mut reg = Registry::new();
        for (slug_text, page) in pages {
            reg.register(slug(slug_text), page).unwrap();
        }
        reg
    }

    fn finding(page: &str, line: usize, link: &str, reason: &str) -> Finding {
        Finding {
            page: page.to_string(),
            line,
            link: link.to_string(),
            reason: reason.to_string(),
            candidates: Vec::new(),
        }
    }

    #[test]
    fn empty_report_yields_no_proposals() {
        let reg = reg_with(&[("skill/a", "skill/a.md")]);
        let report = validate::Report::default();
        assert!(propose(&reg, &report).is_empty());
    }

    #[test]
    fn exact_slug_match_on_unknown_slug_dangling_lands() {
        let reg = reg_with(&[("skill/a", "skill/a.md"), ("skill/b", "skill/b.md")]);
        let report = validate::Report {
            dangling: vec![finding("vault/x.md", 3, "[[skill/a]]", "unknown-slug")],
            ..validate::Report::default()
        };
        let proposals = propose(&reg, &report);
        assert_eq!(proposals.len(), 1);
        assert_eq!(proposals[0].proposed_slug, "skill/a");
        assert_eq!(proposals[0].reason, "exact");
        assert_eq!(proposals[0].page, "vault/x.md");
        assert_eq!(proposals[0].line, 3);
        assert_eq!(proposals[0].link, "[[skill/a]]");
    }

    #[test]
    fn normalized_title_match_when_slug_is_unknown() {
        // The link says `[[nope]]` (a bare name). No slug matches it exactly, but a page named
        // `vault/another-page.md` exists; its title `another-page` normalizes to `anotherpage`,
        // which does NOT match `nope`, so this should fall through. We need a title that does
        // match.
        let reg = reg_with(&[("vault/another-page", "vault/another-page.md")]);
        let report = validate::Report {
            unresolved: vec![finding("vault/x.md", 5, "[[anotherpage]]", "")],
            ..validate::Report::default()
        };
        let proposals = propose(&reg, &report);
        assert_eq!(proposals.len(), 1);
        assert_eq!(proposals[0].proposed_slug, "vault/another-page");
        assert_eq!(proposals[0].reason, "title");
    }

    #[test]
    fn unknown_slug_with_no_match_yields_no_proposal() {
        let reg = reg_with(&[("skill/a", "skill/a.md")]);
        let report = validate::Report {
            dangling: vec![finding("vault/x.md", 1, "[[skill/does-not-exist]]", "unknown-slug")],
            ..validate::Report::default()
        };
        assert!(propose(&reg, &report).is_empty());
    }

    #[test]
    fn page_missing_dangling_is_skipped() {
        // The slug exists in the registry but the page file is gone: nothing to migrate.
        let reg = reg_with(&[("vault/gone", "vault/gone.md")]);
        let report = validate::Report {
            dangling: vec![finding("vault/x.md", 2, "[[vault/gone]]", "page-missing")],
            ..validate::Report::default()
        };
        assert!(propose(&reg, &report).is_empty());
    }

    #[test]
    fn ambiguous_finding_uses_first_candidate_on_exact_match() {
        let reg = reg_with(&[
            ("vault/dup-one", "vault/twin/dup.md"),
            ("vault/dup-two", "vault/other/dup.md"),
        ]);
        let report = validate::Report {
            ambiguous: vec![finding(
                "vault/x.md",
                4,
                "[[vault/dup-one]]",
                "",
            )],
            ..validate::Report::default()
        };
        let proposals = propose(&reg, &report);
        assert_eq!(proposals.len(), 1);
        assert_eq!(proposals[0].proposed_slug, "vault/dup-one");
        assert_eq!(proposals[0].reason, "exact");
    }

    #[test]
    fn iteration_over_registry_is_deterministic() {
        // Two pages whose normalized titles both equal "nope". The BTreeMap iteration order
        // must pick the same one every time for the same input: the first in slug order.
        let reg = reg_with(&[("skill/nope", "skill/nope.md"), ("ff/nope", "ff/nope.md")]);
        let report = validate::Report {
            unresolved: vec![finding("vault/x.md", 1, "[[nope]]", "")],
            ..validate::Report::default()
        };
        let first = propose(&reg, &report);
        let second = propose(&reg, &report);
        assert_eq!(first, second);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].reason, "title");
        assert_eq!(first[0].proposed_slug, "ff/nope");
    }
}
