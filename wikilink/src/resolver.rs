//! The shared resolver: turns a link (`slug` or `slug#heading`) into the page's title and text and the
//! pages that link to it. One resolver for every caller; callers use the command line (`src/cli.rs`).
//!
//! Pages live under one folder per kind (`Roots`). A page id is `<kind>/<path under that kind's folder>`
//! with `/` separators, and it is what the registry stores for a slug. Pages are the `.md` files below a
//! root, except inside folders whose name starts with a dot; symbolic links are not followed.

use crate::{parse_links, Kind, Registry, Slug, Target};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The folder of each kind that holds its pages.
#[derive(Clone, Debug, Default)]
pub struct Roots {
    roots: Vec<(Kind, PathBuf)>,
}

impl Roots {
    pub fn new() -> Roots {
        Roots::default()
    }

    /// Adds (or replaces) the folder of `kind`.
    pub fn add(&mut self, kind: Kind, dir: PathBuf) {
        self.roots.retain(|(k, _)| *k != kind);
        self.roots.push((kind, dir));
    }

    pub fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    pub fn dir(&self, kind: Kind) -> Option<&Path> {
        self.roots.iter().find(|(k, _)| *k == kind).map(|(_, d)| d.as_path())
    }
}

/// The file of a page id, or None when the id names a kind that has no folder or is not `<kind>/<path>`.
pub fn page_path(roots: &Roots, page: &str) -> Option<PathBuf> {
    let (kind_name, rest) = page.split_once('/')?;
    let dir = roots.dir(Kind::from_prefix(kind_name)?)?;
    if rest.is_empty() || rest.split('/').any(|p| p.is_empty() || p == "." || p == "..") {
        return None;
    }
    Some(dir.join(rest))
}

/// The page's title: `title:` in a leading `---` block, else the first `# ` heading, else the file name without `.md`.
pub fn title_of(text: &str, file_stem: &str) -> String {
    let mut lines = text.lines();
    let mut body = text;
    if text.starts_with("---") {
        let mut offset = 0;
        for (i, line) in text.lines().enumerate() {
            offset += line.len() + 1;
            if i == 0 {
                if line.trim_end() != "---" {
                    break;
                }
                continue;
            }
            if line.trim_end() == "---" {
                body = text.get(offset..).unwrap_or("");
                break;
            }
            if let Some(v) = line.strip_prefix("title:") {
                let t = v.trim().trim_matches('"').trim_matches('\'').trim();
                if !t.is_empty() {
                    return t.to_string();
                }
            }
        }
        lines = body.lines();
    }
    for line in lines {
        if let Some(h) = line.strip_prefix("# ") {
            let t = h.trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
    }
    file_stem.to_string()
}

fn heading_level(line: &str) -> Option<(usize, &str)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &line[hashes..];
    if !rest.starts_with(' ') {
        return None;
    }
    Some((hashes, rest.trim()))
}

/// The part of `text` under the heading named `heading` (case ignored): the heading line down to the next
/// heading of the same or a higher level. None when the text has no such heading.
pub fn section(text: &str, heading: &str) -> Option<String> {
    let want = heading.trim().to_lowercase();
    let mut out: Option<(usize, Vec<&str>)> = None;
    for line in text.lines() {
        match (&mut out, heading_level(line)) {
            (None, Some((level, name))) if name.to_lowercase() == want => out = Some((level, vec![line])),
            (Some((level, _)), Some((l, _))) if l <= *level => break,
            (Some((_, lines)), _) => lines.push(line),
            _ => {}
        }
    }
    out.map(|(_, lines)| lines.join("\n"))
}

/// One page found under a root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageFile {
    pub id: String,
    pub kind: Kind,
    pub path: PathBuf,
}

fn walk(kind: Kind, root: &Path, dir: &Path, rel: &str, pages: &mut Vec<PageFile>, unreadable: &mut Vec<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => {
            unreadable.push(dir.display().to_string());
            return;
        }
    };
    let mut names: Vec<(String, std::fs::FileType)> = Vec::new();
    for entry in entries.flatten() {
        if let (Some(name), Ok(ft)) = (entry.file_name().to_str().map(str::to_string), entry.file_type()) {
            names.push((name, ft));
        }
    }
    names.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, ft) in names {
        if name.starts_with('.') {
            continue;
        }
        let child_rel = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        if ft.is_dir() {
            walk(kind, root, &dir.join(&name), &child_rel, pages, unreadable);
        } else if ft.is_file() && name.ends_with(".md") {
            pages.push(PageFile { id: format!("{}/{}", kind.prefix(), child_rel), kind, path: dir.join(&name) });
        }
    }
}

/// Every page under every root, in a stable order, and the folders that could not be read.
pub fn scan_pages(roots: &Roots) -> (Vec<PageFile>, Vec<String>) {
    let mut pages = Vec::new();
    let mut unreadable = Vec::new();
    let mut ordered: Vec<&(Kind, PathBuf)> = roots.roots.iter().collect();
    ordered.sort_by_key(|(k, _)| *k);
    for (kind, root) in ordered {
        walk(*kind, root, root, "", &mut pages, &mut unreadable);
    }
    (pages, unreadable)
}

/// The key an old bare `[[note-name]]` is matched by: lower case, runs of spaces made one hyphen.
pub fn bare_key(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join("-").to_lowercase()
}

/// What a bare name matches among the registered pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BareMatch {
    None,
    One(Slug),
    /// More than one page; each is (slug, page id), sorted by slug.
    Many(Vec<(Slug, String)>),
}

/// The folder name of a skill page: for `skill/<folder>/SKILL.md` the part before the file, so a bare link equal to the folder name
/// finds the skill's page. None for any other page (a folder with no `SKILL.md` adds nothing).
fn skill_folder(page: &PageFile) -> Option<&str> {
    let (_, rest) = page.id.split_once('/')?;
    let mut parts = rest.rsplit('/');
    if page.kind != Kind::Skill || parts.next()? != "SKILL.md" {
        return None;
    }
    parts.next()
}

/// True for `-YYYY-MM-DD` (a hyphen, four digits, hyphen, two digits, hyphen, two digits) and nothing else.
fn dated_suffix(rest: &str) -> bool {
    let b = rest.as_bytes();
    b.len() == 11 && b.iter().enumerate().all(|(i, c)| if matches!(i, 0 | 5 | 8) { *c == b'-' } else { c.is_ascii_digit() })
}

/// The registered pages by file name, for resolving old bare links. A page that has no slug in the registry is not
/// a candidate (a sweep reports it as unresolved).
pub struct BareIndex {
    entries: Vec<(String, Kind, Slug, String)>,
}

impl BareIndex {
    pub fn build(reg: &Registry, pages: &[PageFile]) -> BareIndex {
        let mut entries = Vec::new();
        for page in pages {
            let stem = page.path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if let Some(slug) = reg.slug_of(&page.id) {
                entries.push((bare_key(stem), page.kind, slug.clone(), page.id.clone()));
                if let Some(folder) = skill_folder(page) {
                    entries.push((bare_key(folder), page.kind, slug.clone(), page.id.clone()));
                }
            }
        }
        BareIndex { entries }
    }

    /// The pages named `name`. The memory kind is searched first: when it has any page of that name the other kinds
    /// are not looked at; otherwise every other kind is.
    /// When no page has that exact name, a memory note named the same plus a trailing `-YYYY-MM-DD` is looked for; two or more
    /// of them are `Many`, never a guess.
    pub fn lookup(&self, name: &str) -> BareMatch {
        let key = bare_key(name);
        let named: Vec<&(String, Kind, Slug, String)> = self.entries.iter().filter(|e| e.0 == key).collect();
        let memory: Vec<&(String, Kind, Slug, String)> = named.iter().copied().filter(|e| e.1 == Kind::Mem).collect();
        let pool = if memory.is_empty() { named } else { memory };
        // No page has this exact name: a memory note named this plus a trailing `-YYYY-MM-DD` counts as that name.
        let pool = if pool.is_empty() {
            self.entries.iter().filter(|e| e.1 == Kind::Mem && e.0.strip_prefix(key.as_str()).map_or(false, dated_suffix)).collect()
        } else {
            pool
        };
        let mut found: Vec<(Slug, String)> = pool.iter().map(|e| (e.2.clone(), e.3.clone())).collect();
        found.sort();
        found.dedup();
        match found.len() {
            0 => BareMatch::None,
            1 => BareMatch::One(found.remove(0).0),
            _ => BareMatch::Many(found),
        }
    }
}

/// One page that links to the target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backlink {
    pub page: String,
    pub slug: Option<String>,
    pub kind: String,
    pub line: usize,
}

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset].bytes().filter(|b| *b == b'\n').count() + 1
}

/// Every link, in any page under the roots, that names `target` (or one of its aliases). A page's links to
/// itself are not counted; an old bare `[[note-name]]` counts when it names exactly one registered page. Returns the links and the unreadable folders and files.
pub fn backlinks(reg: &Registry, roots: &Roots, target: &Slug) -> (Vec<Backlink>, Vec<String>) {
    let canon = match reg.canonical(target) {
        Some(c) => c,
        None => return (Vec::new(), Vec::new()),
    };
    let (all, unreadable) = scan_backlinks(reg, roots, Some(&canon));
    (all.into_iter().map(|(_, b)| b).collect(), unreadable)
}

/// The backlinks of every registered page from ONE scan of the folders: each registered slug is a key (a page nobody links to has an empty list).
/// Each list is what `backlinks` answers for that slug. Also returns the unreadable folders and files.
pub fn backlinks_all(reg: &Registry, roots: &Roots) -> (BTreeMap<Slug, Vec<Backlink>>, Vec<String>) {
    let (found, unreadable) = scan_backlinks(reg, roots, None);
    let mut out: BTreeMap<Slug, Vec<Backlink>> = reg.slugs().into_iter().map(|s| (s, Vec::new())).collect();
    for (target, b) in found {
        out.entry(target).or_default().push(b);
    }
    (out, unreadable)
}

/// One scan: every link that names a registered page, as (canonical target, link). With `only` set, just the links to that slug.
fn scan_backlinks(reg: &Registry, roots: &Roots, only: Option<&Slug>) -> (Vec<(Slug, Backlink)>, Vec<String>) {
    let (pages, mut unreadable) = scan_pages(roots);
    let index = BareIndex::build(reg, &pages);
    let mut found = Vec::new();
    for page in pages {
        let own = reg.slug_of(&page.id).and_then(|s| reg.canonical(s));
        let bytes = match fs::read(&page.path) {
            Ok(b) => b,
            Err(_) => {
                unreadable.push(page.path.display().to_string());
                continue;
            }
        };
        let text = String::from_utf8_lossy(&bytes);
        for link in parse_links(&text) {
            let target = match &link.target {
                Target::Slug(s) => reg.canonical(s),
                Target::Bare(name) => match index.lookup(name) {
                    BareMatch::One(s) => reg.canonical(&s),
                    _ => None,
                },
            };
            let target = match target {
                Some(t) => t,
                None => continue,
            };
            if own.as_ref() == Some(&target) || only.map_or(false, |o| o != &target) {
                continue;
            }
            found.push((
                target,
                Backlink {
                    page: page.id.clone(),
                    slug: reg.slug_of(&page.id).map(|s| s.as_str().to_string()),
                    kind: page.kind.prefix().to_string(),
                    line: line_of(&text, link.start),
                },
            ));
        }
    }
    (found, unreadable)
}

/// Why a link could not be resolved. `code()` is the short stable name callers read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// The text is not a slug (or `slug#heading`).
    BadLink(String),
    /// No page or alias has this slug.
    UnknownSlug(String),
    /// The slug's kind has no folder configured.
    NoRootForKind(String),
    /// The registry names a page whose file is not there.
    PageMissing { slug: String, path: String },
    /// The page's file exists but could not be read.
    Unreadable { path: String, detail: String },
    /// The page has no such heading.
    HeadingMissing { slug: String, heading: String },
    /// An old bare `[[note-name]]` that no registered page is named.
    UnknownName(String),
    /// An old bare `[[note-name]]` that more than one registered page is named; each candidate is (slug, page).
    Ambiguous { name: String, candidates: Vec<(String, String)> },
}

impl ResolveError {
    pub fn code(&self) -> &'static str {
        match self {
            ResolveError::BadLink(_) => "bad-link",
            ResolveError::UnknownSlug(_) => "unknown-slug",
            ResolveError::NoRootForKind(_) => "no-root-for-kind",
            ResolveError::PageMissing { .. } => "page-missing",
            ResolveError::Unreadable { .. } => "page-unreadable",
            ResolveError::HeadingMissing { .. } => "heading-missing",
            ResolveError::UnknownName(_) => "unknown-name",
            ResolveError::Ambiguous { .. } => "ambiguous",
        }
    }

    /// 2 for what a caller must fix (bad input, a folder not configured), 1 for a page that is not there to read.
    pub fn exit_code(&self) -> i32 {
        match self {
            ResolveError::BadLink(_) | ResolveError::NoRootForKind(_) => 2,
            _ => 1,
        }
    }

    pub fn to_json(&self) -> String {
        let detail = match self {
            ResolveError::BadLink(t) => format!("\"link\":{}", json_str(t)),
            ResolveError::UnknownSlug(s) => format!("\"slug\":{}", json_str(s)),
            ResolveError::NoRootForKind(k) => format!("\"kind\":{}", json_str(k)),
            ResolveError::PageMissing { slug, path } => format!("\"slug\":{},\"path\":{}", json_str(slug), json_str(path)),
            ResolveError::Unreadable { path, detail } => format!("\"path\":{},\"detail\":{}", json_str(path), json_str(detail)),
            ResolveError::HeadingMissing { slug, heading } => format!("\"slug\":{},\"heading\":{}", json_str(slug), json_str(heading)),
            ResolveError::UnknownName(n) => format!("\"name\":{}", json_str(n)),
            ResolveError::Ambiguous { name, candidates } => {
                let list = candidates
                    .iter()
                    .map(|(slug, page)| format!("{{\"slug\":{},\"page\":{}}}", json_str(slug), json_str(page)))
                    .collect::<Vec<_>>()
                    .join(",");
                format!("\"name\":{},\"candidates\":[{}]", json_str(name), list)
            }
        };
        format!("{{\"ok\":false,\"error\":{},{}}}", json_str(self.code()), detail)
    }
}

/// A resolved link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// The canonical slug (the alias is followed).
    pub slug: String,
    /// What was asked for, as written.
    pub requested: String,
    pub alias: bool,
    pub page: String,
    pub path: String,
    pub title: String,
    pub heading: Option<String>,
    pub text: String,
    pub backlinks: Vec<Backlink>,
    /// Folders and files that could not be read while looking for backlinks.
    pub unreadable: Vec<String>,
}

/// Resolves `link` (`slug`, `slug#heading`, or an old bare `note-name` with or without `#heading`): the page's title,
/// its text (the whole page, or the section under the heading) and the pages that link to it.
pub fn resolve(reg: &Registry, roots: &Roots, link: &str) -> Result<Resolved, ResolveError> {
    let (slug_text, heading) = match link.split_once('#') {
        Some((s, h)) if !h.trim().is_empty() => (s, Some(h.trim().to_string())),
        Some((s, _)) => (s, None),
        None => (link, None),
    };
    let name = slug_text.trim();
    if name.is_empty() || name.contains(['[', ']', '|']) {
        return Err(ResolveError::BadLink(link.to_string()));
    }
    let (canon, requested, alias) = match Slug::parse(name) {
        Ok(slug) => {
            let canon = reg.canonical(&slug).ok_or_else(|| ResolveError::UnknownSlug(slug.as_str().to_string()))?;
            let alias = canon != slug;
            (canon, slug.as_str().to_string(), alias)
        }
        Err(_) => {
            let (pages, _) = scan_pages(roots);
            match BareIndex::build(reg, &pages).lookup(name) {
                BareMatch::One(slug) => (slug, name.to_string(), false),
                BareMatch::None => return Err(ResolveError::UnknownName(name.to_string())),
                BareMatch::Many(list) => {
                    let candidates = list.into_iter().map(|(s, p)| (s.as_str().to_string(), p)).collect();
                    return Err(ResolveError::Ambiguous { name: name.to_string(), candidates });
                }
            }
        }
    };
    let page = reg.page_of(&canon).ok_or_else(|| ResolveError::UnknownSlug(canon.as_str().to_string()))?.to_string();
    let path = page_path(roots, &page).ok_or_else(|| ResolveError::NoRootForKind(canon.kind().prefix().to_string()))?;
    let bytes = fs::read(&path).map_err(|e| {
        if e.kind() == ErrorKind::NotFound {
            ResolveError::PageMissing { slug: canon.as_str().to_string(), path: path.display().to_string() }
        } else {
            ResolveError::Unreadable { path: path.display().to_string(), detail: e.to_string() }
        }
    })?;
    let full = String::from_utf8_lossy(&bytes).into_owned();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let title = title_of(&full, stem);
    let text = match &heading {
        Some(h) => section(&full, h).ok_or_else(|| ResolveError::HeadingMissing { slug: canon.as_str().to_string(), heading: h.clone() })?,
        None => full,
    };
    let (backlinks, unreadable) = backlinks(reg, roots, &canon);
    Ok(Resolved {
        slug: canon.as_str().to_string(),
        requested,
        alias,
        page,
        path: path.display().to_string(),
        title,
        heading,
        text,
        backlinks,
        unreadable,
    })
}

/// `s` as a JSON string with the quotes.
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl Backlink {
    pub fn to_json(&self) -> String {
        let slug = match &self.slug {
            Some(s) => json_str(s),
            None => "null".to_string(),
        };
        format!("{{\"page\":{},\"slug\":{},\"kind\":{},\"line\":{}}}", json_str(&self.page), slug, json_str(&self.kind), self.line)
    }
}

fn list_json(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(","))
}

impl Resolved {
    /// One JSON object on one line. `with_text` false leaves the page text out.
    pub fn to_json(&self, with_text: bool) -> String {
        let heading = match &self.heading {
            Some(h) => json_str(h),
            None => "null".to_string(),
        };
        let text = if with_text { format!(",\"text\":{}", json_str(&self.text)) } else { String::new() };
        let backlinks = self.backlinks.iter().map(Backlink::to_json).collect::<Vec<_>>().join(",");
        format!(
            "{{\"ok\":true,\"slug\":{},\"requested\":{},\"alias\":{},\"page\":{},\"path\":{},\"title\":{},\"heading\":{}{},\"backlinks\":[{}],\"unreadable\":{}}}",
            json_str(&self.slug),
            json_str(&self.requested),
            self.alias,
            json_str(&self.page),
            json_str(&self.path),
            json_str(&self.title),
            heading,
            text,
            backlinks,
            list_json(&self.unreadable)
        )
    }
}
