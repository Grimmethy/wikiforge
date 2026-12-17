//! The link validator: reads every page under the roots and sorts each link it finds into resolved, dangling,
//! ambiguous or unresolved. It only reports; it changes nothing. A caller (a trigger when a note, skill or entry is
//! written, and the dashboard card) runs `wikilink validate` and reads one JSON line.

use crate::resolver::{json_str, page_path, scan_pages, BareIndex, BareMatch, Roots};
use crate::{parse_links, Registry, Target};
use std::fs;

/// One link that is not resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// The page the link is written in (a page id).
    pub page: String,
    pub line: usize,
    /// The link exactly as written.
    pub link: String,
    /// Why it is dangling: `unknown-slug` or `page-missing`. Empty for the other groups.
    pub reason: String,
    /// For an ambiguous bare name: each page it matches as (slug, page id). Empty otherwise.
    pub candidates: Vec<(String, String)>,
}

/// What the validator found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub pages: usize,
    pub links: usize,
    pub resolved: usize,
    /// A slug that names no registered page or alias, or whose page file is gone.
    pub dangling: Vec<Finding>,
    /// A bare note-name that more than one registered page is named.
    pub ambiguous: Vec<Finding>,
    /// A bare note-name that no registered page is named.
    pub unresolved: Vec<Finding>,
    /// Folders and files that could not be read, so their links were not checked.
    pub unchecked: Vec<String>,
}

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset].bytes().filter(|b| *b == b'\n').count() + 1
}

/// Checks every link in every page under `roots` against `reg`.
pub fn validate(reg: &Registry, roots: &Roots) -> Report {
    let (pages, mut unchecked) = scan_pages(roots);
    let index = BareIndex::build(reg, &pages);
    let mut report = Report { pages: pages.len(), ..Report::default() };
    for page in &pages {
        let bytes = match fs::read(&page.path) {
            Ok(b) => b,
            Err(_) => {
                unchecked.push(page.path.display().to_string());
                continue;
            }
        };
        let text = String::from_utf8_lossy(&bytes);
        for link in parse_links(&text) {
            report.links += 1;
            let mut finding = Finding {
                page: page.id.clone(),
                line: line_of(&text, link.start),
                link: link.raw.clone(),
                reason: String::new(),
                candidates: Vec::new(),
            };
            match &link.target {
                Target::Slug(slug) => match reg.canonical(slug) {
                    None => {
                        finding.reason = "unknown-slug".to_string();
                        report.dangling.push(finding);
                    }
                    Some(canon) => {
                        let gone = reg
                            .page_of(&canon)
                            .and_then(|p| page_path(roots, p))
                            .map(|path| fs::metadata(path).is_err())
                            .unwrap_or(false);
                        if gone {
                            finding.reason = "page-missing".to_string();
                            report.dangling.push(finding);
                        } else {
                            report.resolved += 1;
                        }
                    }
                },
                Target::Bare(name) => match index.lookup(name) {
                    BareMatch::One(_) => report.resolved += 1,
                    BareMatch::None => report.unresolved.push(finding),
                    BareMatch::Many(list) => {
                        finding.candidates = list.into_iter().map(|(s, p)| (s.as_str().to_string(), p)).collect();
                        report.ambiguous.push(finding);
                    }
                },
            }
        }
    }
    report.unchecked = unchecked;
    report
}

impl Finding {
    pub fn to_json(&self) -> String {
        let mut out = format!("{{\"page\":{},\"line\":{},\"link\":{}", json_str(&self.page), self.line, json_str(&self.link));
        if !self.reason.is_empty() {
            out.push_str(&format!(",\"reason\":{}", json_str(&self.reason)));
        }
        if !self.candidates.is_empty() {
            let list = self
                .candidates
                .iter()
                .map(|(slug, page)| format!("{{\"slug\":{},\"page\":{}}}", json_str(slug), json_str(page)))
                .collect::<Vec<_>>()
                .join(",");
            out.push_str(&format!(",\"candidates\":[{list}]"));
        }
        out.push('}');
        out
    }
}

fn list_json(findings: &[Finding]) -> String {
    format!("[{}]", findings.iter().map(Finding::to_json).collect::<Vec<_>>().join(","))
}

impl Report {
    /// One JSON object on one line: the counts, then each group's links, then the folders that were not checked.
    pub fn to_json(&self) -> String {
        let unchecked = self.unchecked.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(",");
        format!(
            "{{\"ok\":true,\"pages\":{},\"links\":{},\"resolved\":{},\"counts\":{{\"dangling\":{},\"ambiguous\":{},\"unresolved\":{},\"unchecked\":{}}},\"dangling\":{},\"ambiguous\":{},\"unresolved\":{},\"unchecked\":[{}]}}",
            self.pages,
            self.links,
            self.resolved,
            self.dangling.len(),
            self.ambiguous.len(),
            self.unresolved.len(),
            self.unchecked.len(),
            list_json(&self.dangling),
            list_json(&self.ambiguous),
            list_json(&self.unresolved),
            unchecked
        )
    }
}
