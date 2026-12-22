//! Builds the slug registry: every page under the roots gets one unique slug, once, and a page that already has a slug keeps it.
//! The slug comes from the page's path (`skill/feature-manager/SKILL.md` is `skill/feature-manager`; a `README.md` or `index.md` is named after its folder
//! the same way). Two pages that want one slug: the one met first keeps it and the later gets `-2`, `-3` and so on. A page an earlier registry knows that is
//! no longer on disk stays in the registry (nothing is dropped) and is listed under `gone`. A page id held by two folders gets no new slug and is
//! listed under `clashes`; a slug it already has stays.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::resolver::{candidate_paths, clashes, clashes_json, front_aliases, json_str, scan_pages, Roots};
use crate::{Kind, RegisterError, Registry, Slug};

/// What one build did. Every list is complete; nothing is cut off.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Built {
    pub registry: Registry,
    /// Pages found on disk.
    pub pages: usize,
    /// Slugs given in this build: (slug, page).
    pub added: Vec<(String, String)>,
    /// The part of `added` that had to be numbered because the plain slug was taken: (slug, page).
    pub numbered: Vec<(String, String)>,
    /// Pages the earlier registry knows that are no longer on disk (kept): (slug, page).
    pub gone: Vec<(String, String)>,
    /// Pages whose name cannot make a slug: page ids.
    pub skipped: Vec<String>,
    /// Folders that could not be read.
    pub unchecked: Vec<String>,
    /// Page ids that two folders hold, each with its files.
    pub clashes: BTreeMap<String, Vec<String>>,
    /// Aliases taken from front matter in this build: (alias slug, page).
    pub aliases: Vec<(String, String)>,
    /// Aliases a page lists that were refused.
    pub alias_clashes: Vec<AliasClash>,
}

/// An alias a page lists in its front matter that cannot be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AliasClash {
    /// The name as the page wrote it.
    pub alias: String,
    pub page: String,
    /// `taken` (another page's alias), `equals-slug` (a real slug), `bad-alias` (no slug can be made from it) or, from the validator only, `not-registered`.
    pub reason: &'static str,
    /// The page that holds the alias or slug; empty for `bad-alias` and `not-registered`.
    pub held_by: String,
}

/// What one alias a page lists comes to against a registry.
pub enum AliasJudged {
    /// The registry already keeps it for this page.
    Kept,
    /// It is free: the slug it would be kept as.
    Free(Slug),
    Clash(AliasClash),
}

/// Judges the alias `written` that page `page` (of `kind`) lists. The alias becomes a slug of the page's kind.
pub fn judge_alias(reg: &Registry, kind: Kind, page: &str, written: &str) -> AliasJudged {
    let clash = |reason: &'static str, held_by: String| AliasJudged::Clash(AliasClash { alias: written.to_string(), page: page.to_string(), reason, held_by });
    let slug = match Slug::generate(kind, written) {
        Ok(s) => s,
        Err(_) => return clash("bad-alias", String::new()),
    };
    match reg.page_of(&slug) {
        Some(p) if p == page => AliasJudged::Kept,
        Some(p) => clash(if reg.canonical(&slug).as_ref() == Some(&slug) { "equals-slug" } else { "taken" }, p.to_string()),
        None => AliasJudged::Free(slug),
    }
}

/// The name a page's slug is made from: its id without the kind and the `.md`, and without a last part `SKILL`, `README` or `index` that has a folder.
pub fn slug_name(page_id: &str) -> String {
    let rest = page_id.split_once('/').map(|(_, r)| r).unwrap_or(page_id);
    let rest = rest.strip_suffix(".md").unwrap_or(rest);
    let mut parts: Vec<&str> = rest.split('/').collect();
    if parts.len() > 1 {
        let last = parts[parts.len() - 1].to_ascii_lowercase();
        if last == "skill" || last == "readme" || last == "index" {
            parts.pop();
        }
    }
    parts.join("/")
}

fn place(reg: &mut Registry, kind: Kind, name: &str, page: &str) -> Result<(Slug, bool), ()> {
    let mut n = 1u64;
    loop {
        let wanted = if n == 1 { name.to_string() } else { format!("{name}-{n}") };
        let slug = Slug::generate(kind, &wanted).map_err(|_| ())?;
        match reg.register(slug.clone(), page) {
            Ok(()) => return Ok((slug, n > 1)),
            Err(RegisterError::Taken { .. }) | Err(RegisterError::IsAlias { .. }) => n += 1,
            Err(_) => return Err(()),
        }
    }
}

fn records(reg: &Registry) -> Vec<(String, String)> {
    reg.to_text()
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            match p.as_slice() {
                ["S", slug, page] => Some((slug.to_string(), page.to_string())),
                _ => None,
            }
        })
        .collect()
}

/// Gives every page under `roots` a slug. `earlier` is the registry saved by the last build, if any.
pub fn build(roots: &Roots, earlier: Option<&Registry>) -> Built {
    let mut reg = earlier.cloned().unwrap_or_default();
    let (pages, unchecked) = scan_pages(roots);
    let mut out = Built { pages: pages.len(), unchecked: unchecked.clone(), clashes: clashes(&pages), ..Built::default() };
    for p in &pages {
        if reg.slug_of(&p.id).is_some() || out.clashes.contains_key(&p.id) {
            continue;
        }
        match place(&mut reg, p.kind, &slug_name(&p.id), &p.id) {
            Ok((slug, numbered)) => {
                out.added.push((slug.to_string(), p.id.clone()));
                if numbered {
                    out.numbered.push((slug.to_string(), p.id.clone()));
                }
            }
            Err(()) => out.skipped.push(p.id.clone()),
        }
    }
    if let Some(old) = earlier {
        let on_disk: BTreeSet<&str> = pages.iter().map(|p| p.id.as_str()).collect();
        for (slug, page) in records(old) {
            if on_disk.contains(page.as_str()) {
                continue;
            }
            // A page under a folder that could not be read, or of a kind with no folder, is not known to be gone.
            let files = candidate_paths(roots, &page);
            if files.is_empty() || files.iter().any(|f| unchecked.iter().any(|d| f.starts_with(d))) {
                continue;
            }
            out.gone.push((slug, page));
        }
    }
    // Aliases come after every page has its slug, so an alias can never take a slug a page needs. The page met first keeps a contested alias.
    // A page with no slug (its name made none) cannot take an alias: `add_alias` refuses an unknown page.
    for p in &pages {
        if out.clashes.contains_key(&p.id) {
            continue;
        }
        let Ok(bytes) = fs::read(&p.path) else {
            out.unchecked.push(p.path.display().to_string());
            continue;
        };
        for written in front_aliases(&String::from_utf8_lossy(&bytes)) {
            match judge_alias(&reg, p.kind, &p.id, &written) {
                AliasJudged::Kept => {}
                AliasJudged::Free(slug) => {
                    if reg.add_alias(slug.clone(), &p.id).is_ok() {
                        out.aliases.push((slug.to_string(), p.id.clone()));
                    }
                }
                AliasJudged::Clash(c) => out.alias_clashes.push(c),
            }
        }
    }
    out.registry = reg;
    out
}

/// Writes the registry text to `out` through a temporary file next to it, so a reader never sees half a registry.
pub fn save(registry: &Registry, out: &Path) -> std::io::Result<()> {
    let name = out.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "registry".to_string());
    let tmp = out.with_file_name(format!(".{name}.tmp-{}", std::process::id()));
    fs::write(&tmp, registry.to_text())?;
    fs::rename(&tmp, out).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

fn pairs_json(items: &[(String, String)]) -> String {
    format!("[{}]", items.iter().map(|(s, p)| format!("{{\"slug\":{},\"page\":{}}}", json_str(s), json_str(p))).collect::<Vec<_>>().join(","))
}

fn list_json(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(","))
}

/// The alias clashes as a JSON list.
pub fn alias_clashes_json(list: &[AliasClash]) -> String {
    let each: Vec<String> = list
        .iter()
        .map(|c| format!("{{\"alias\":{},\"page\":{},\"reason\":{},\"held_by\":{}}}", json_str(&c.alias), json_str(&c.page), json_str(c.reason), json_str(&c.held_by)))
        .collect();
    format!("[{}]", each.join(","))
}

impl Built {
    /// One JSON object on one line; `out` is the file the registry was saved to.
    pub fn to_json(&self, out: &str) -> String {
        format!(
            "{{\"ok\":true,\"out\":{},\"pages\":{},\"slugs\":{},\"added\":{},\"numbered\":{},\"gone\":{},\"skipped\":{},\"unchecked\":{},\"clashes\":{},\"aliases\":{},\"alias_clashes\":{}}}",
            json_str(out),
            self.pages,
            self.registry.len(),
            pairs_json(&self.added),
            pairs_json(&self.numbered),
            pairs_json(&self.gone),
            list_json(&self.skipped),
            list_json(&self.unchecked),
            clashes_json(&self.clashes),
            pairs_json(&self.aliases),
            alias_clashes_json(&self.alias_clashes)
        )
    }
}
