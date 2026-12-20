//! Link migration proposals: for each link the validator could not resolve (dangling, ambiguous or unresolved) a proposed slug, with the
//! line before and after, and the other pages it could be. Deterministic, no model call. It only proposes: no page is changed (applying
//! a reviewed batch is a later item, and the originals stay in the saved copy of the vault).
use std::fs;
use std::path::{Path, PathBuf};

use crate::resolver::{json_str, page_path, scan_pages, BareIndex, BareMatch, Roots};
use crate::validate::{validate, Finding};
use crate::{parse_links, Registry, Slug, Target};

/// One proposal for one link that is not resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    /// The page the link is written in (a page id) and the line.
    pub page: String,
    pub line: usize,
    /// The link exactly as written.
    pub link: String,
    /// `unknown-slug`, `page-missing`, `page-clash`, `ambiguous` or `unresolved`.
    pub reason: String,
    /// The slug to use instead; none when no single page can be chosen.
    pub proposed: Option<String>,
    /// Why that page: `only-page-of-that-name`, `same-folder`, `same-kind`; `page-clash` when the link is written in a page id two folders hold; `several-pages` when the choice is a person's; `no-page-of-that-name`.
    pub basis: String,
    /// Every page the name matches (slugs, sorted); the proposed one is among them.
    pub alternatives: Vec<String>,
    /// The line as it is, and as it would be with the link replaced (every copy of this link on the line). None when the page cannot be read.
    pub before: Option<String>,
    pub after: Option<String>,
}

/// What `propose` found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proposals {
    pub proposals: Vec<Proposal>,
    pub unchecked: Vec<String>,
}

/// The folder on disk of a page id.
fn dir_of(roots: &Roots, page: &str) -> Option<PathBuf> {
    page_path(roots, page).and_then(|p| p.parent().map(Path::to_path_buf))
}

fn kind_of(page: &str) -> &str {
    page.split_once('/').map(|(k, _)| k).unwrap_or("")
}

/// The name a link is looked up by: a bare name as written, or the last part of a slug.
fn name_of(raw: &str) -> Option<(String, Option<String>, Option<String>)> {
    let link = parse_links(raw).into_iter().next()?;
    let name = match &link.target {
        Target::Bare(n) => n.clone(),
        Target::Slug(s) => s.rest().rsplit('/').next().unwrap_or("").to_string(),
    };
    Some((name, link.heading, link.title))
}

fn choose(roots: &Roots, source: &str, found: &[(Slug, String)]) -> (Option<String>, &'static str) {
    match found {
        [] => (None, "no-page-of-that-name"),
        [(s, _)] => (Some(s.as_str().to_string()), "only-page-of-that-name"),
        many => {
            let here = dir_of(roots, source);
            let same_dir: Vec<&(Slug, String)> = many.iter().filter(|(_, p)| here.is_some() && dir_of(roots, p) == here).collect();
            if same_dir.len() == 1 {
                return (Some(same_dir[0].0.as_str().to_string()), "same-folder");
            }
            let same_kind: Vec<&(Slug, String)> = many.iter().filter(|(_, p)| kind_of(p) == kind_of(source)).collect();
            if same_kind.len() == 1 {
                return (Some(same_kind[0].0.as_str().to_string()), "same-kind");
            }
            (None, "several-pages")
        }
    }
}

fn found_for(index: &BareIndex, finding: &Finding, name: &str) -> Vec<(Slug, String)> {
    if !finding.candidates.is_empty() {
        let mut v: Vec<(Slug, String)> = finding.candidates.iter().filter_map(|(s, p)| Slug::parse(s).ok().map(|s| (s, p.clone()))).collect();
        v.sort();
        return v;
    }
    match index.lookup(name) {
        BareMatch::None => Vec::new(),
        BareMatch::One(s) => vec![(s, String::new())],
        BareMatch::Many(v) => v,
    }
}

/// `link` (a link as written) with its target replaced by `slug`; the heading and the title are kept.
pub fn replacement_for(link: &str, slug: &str) -> String {
    match name_of(link) {
        Some((_, h, t)) => replacement(slug, &h, &t),
        None => format!("[[{slug}]]"),
    }
}

fn replacement(slug: &str, heading: &Option<String>, title: &Option<String>) -> String {
    let mut out = format!("[[{slug}");
    if let Some(h) = heading {
        out.push('#');
        out.push_str(h);
    }
    if let Some(t) = title {
        out.push('|');
        out.push_str(t);
    }
    out.push_str("]]");
    out
}

/// A proposal for every link under `roots` that `reg` does not resolve.
pub fn propose(reg: &Registry, roots: &Roots) -> Proposals {
    let report = validate(reg, roots);
    let (pages, _) = scan_pages(roots);
    let index = BareIndex::build(reg, &pages);
    let mut out = Proposals { unchecked: report.unchecked.clone(), ..Proposals::default() };
    let groups: [(&Vec<Finding>, &str); 3] = [(&report.dangling, ""), (&report.ambiguous, "ambiguous"), (&report.unresolved, "unresolved")];
    for (findings, reason) in groups {
        for f in findings {
            let Some((name, heading, title)) = name_of(&f.link) else { continue };
            let found = found_for(&index, f, &name);
            // A link written in a page id two folders hold cannot be rewritten: which file it is in is not known from the id.
            let (proposed, basis) = if report.clashes.contains_key(&f.page) { (None, "page-clash") } else { choose(roots, &f.page, &found) };
            let line_text = page_path(roots, &f.page).and_then(|p| fs::read(p).ok()).and_then(|b| String::from_utf8_lossy(&b).lines().nth(f.line - 1).map(str::to_string));
            let after = match (&line_text, &proposed) {
                (Some(l), Some(slug)) => Some(l.replace(&f.link, &replacement(slug, &heading, &title))),
                _ => None,
            };
            out.proposals.push(Proposal {
                page: f.page.clone(),
                line: f.line,
                link: f.link.clone(),
                reason: if reason.is_empty() { f.reason.clone() } else { reason.to_string() },
                proposed,
                basis: basis.to_string(),
                alternatives: found.iter().map(|(s, _)| s.as_str().to_string()).collect(),
                before: line_text,
                after,
            });
        }
    }
    out
}

fn opt_json(s: &Option<String>) -> String {
    s.as_ref().map(|v| json_str(v)).unwrap_or_else(|| "null".to_string())
}

impl Proposal {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"page\":{},\"line\":{},\"link\":{},\"reason\":{},\"proposed\":{},\"basis\":{},\"alternatives\":[{}],\"before\":{},\"after\":{}}}",
            json_str(&self.page),
            self.line,
            json_str(&self.link),
            json_str(&self.reason),
            opt_json(&self.proposed),
            json_str(&self.basis),
            self.alternatives.iter().map(|a| json_str(a)).collect::<Vec<_>>().join(","),
            opt_json(&self.before),
            opt_json(&self.after)
        )
    }
}

impl Proposals {
    /// One JSON object on one line.
    pub fn to_json(&self) -> String {
        let proposed = self.proposals.iter().filter(|p| p.proposed.is_some()).count();
        let count = |r: &str| self.proposals.iter().filter(|p| p.reason == r).count();
        format!(
            "{{\"ok\":true,\"counts\":{{\"links\":{},\"proposed\":{},\"needs_a_person\":{},\"unknown_slug\":{},\"page_missing\":{},{}\"ambiguous\":{},\"unresolved\":{}}},\"proposals\":[{}],\"unchecked\":[{}]}}",
            self.proposals.len(),
            proposed,
            self.proposals.len() - proposed,
            count("unknown-slug"),
            count("page-missing"),
            // Said only when there is one, so the counts of a run with no clash read as before.
            match count("page-clash") {
                0 => String::new(),
                n => format!("\"page_clash\":{n},"),
            },
            count("ambiguous"),
            count("unresolved"),
            self.proposals.iter().map(Proposal::to_json).collect::<Vec<_>>().join(","),
            self.unchecked.iter().map(|u| json_str(u)).collect::<Vec<_>>().join(",")
        )
    }
}
