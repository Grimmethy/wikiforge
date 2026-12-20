//! Profession context packages: the list of wiki pages a profession carries, with its skill and standing rules. One plain text file per
//! profession, `<folder>/<profession>.package`, one record per line: `skill<TAB>name`, `rule<TAB>text`, `page<TAB>slug`. A load answers
//! each page's title and one-line summary, never its text (`resolve` loads a full page when it is needed). Nothing about a page is stored
//! besides its slug, so a page that cannot be read shows as unreadable by the next load and reads again once it can. Every addition,
//! removal, listing, opening and citing is written to the profession's history (`history.rs`), which no load reads.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::history::{self, Event, Kind};
use crate::migrate::now_secs;
use crate::resolver::{json_str, locate, root_name_ok, title_of, Located, ResolveError, Roots};
use crate::trust::{resolve_for, trust_of, Reader};
use crate::{Registry, Slug};

/// What one package file holds. The pages are in the order they were added.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    pub skill: Option<String>,
    pub rules: Vec<String>,
    pub pages: Vec<Slug>,
}

/// Who adds or removes a page and why. An addition needs all three; a removal keeps what it is given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Why {
    pub by: String,
    pub reason: String,
    pub note: String,
}

/// Why a package command did not do what was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackageError {
    BadProfession(String),
    /// The file has a line that is not a record; nothing is read from it or written to it.
    Invalid { path: String, line: usize },
    Unreadable { path: String, detail: String },
    WriteFailed { path: String, detail: String },
    /// The page asked for cannot be read, so it is not added.
    Page(ResolveError),
}

impl PackageError {
    pub fn code(&self) -> &'static str {
        match self {
            PackageError::BadProfession(_) => "bad-profession",
            PackageError::Invalid { .. } => "package-invalid",
            PackageError::Unreadable { .. } => "package-unreadable",
            PackageError::WriteFailed { .. } => "write-failed",
            PackageError::Page(e) => e.code(),
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            PackageError::BadProfession(_) | PackageError::Invalid { .. } | PackageError::Unreadable { .. } => 2,
            PackageError::WriteFailed { .. } => 1,
            PackageError::Page(e) => e.exit_code(),
        }
    }

    pub fn to_json(&self) -> String {
        let detail = match self {
            PackageError::BadProfession(p) => format!("\"profession\":{}", json_str(p)),
            PackageError::Invalid { path, line } => format!("\"path\":{},\"line\":{}", json_str(path), line),
            PackageError::Unreadable { path, detail } | PackageError::WriteFailed { path, detail } => {
                format!("\"path\":{},\"detail\":{}", json_str(path), json_str(detail))
            }
            PackageError::Page(e) => return e.to_json(),
        };
        format!("{{\"ok\":false,\"error\":{},{}}}", json_str(self.code()), detail)
    }
}

impl Package {
    pub fn from_text(text: &str) -> Result<Package, usize> {
        let mut out = Package::default();
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            match line.split_once('\t') {
                Some(("skill", v)) if out.skill.is_none() => out.skill = Some(v.to_string()),
                Some(("rule", v)) => out.rules.push(v.to_string()),
                Some(("page", v)) => out.pages.push(Slug::parse(v).map_err(|_| i + 1)?),
                _ => return Err(i + 1),
            }
        }
        Ok(out)
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        if let Some(s) = &self.skill {
            out.push_str(&format!("skill\t{s}\n"));
        }
        for r in &self.rules {
            out.push_str(&format!("rule\t{r}\n"));
        }
        for p in &self.pages {
            out.push_str(&format!("page\t{p}\n"));
        }
        out
    }
}

/// The package file of `profession` in `folder`. A profession id is one plain name, so it cannot leave the folder.
pub fn package_path(folder: &Path, profession: &str) -> Result<PathBuf, PackageError> {
    if !root_name_ok(profession) {
        return Err(PackageError::BadProfession(profession.to_string()));
    }
    Ok(folder.join(format!("{profession}.package")))
}

/// The saved package; an empty one when the profession has no file yet.
pub fn read(folder: &Path, profession: &str) -> Result<Package, PackageError> {
    let path = package_path(folder, profession)?;
    let shown = path.display().to_string();
    match fs::read_to_string(&path) {
        Ok(text) => Package::from_text(&text).map_err(|line| PackageError::Invalid { path: shown, line }),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Package::default()),
        Err(e) => Err(PackageError::Unreadable { path: shown, detail: e.to_string() }),
    }
}

/// Holds the profession's lock file until the returned handle is dropped, so two commands at once cannot drop each other's page or
/// cut into each other's history line.
fn lock(folder: &Path, profession: &str) -> Result<fs::File, PackageError> {
    let path = package_path(folder, profession)?;
    let failed = |e: std::io::Error| PackageError::WriteFailed { path: path.display().to_string(), detail: e.to_string() };
    fs::create_dir_all(folder).map_err(failed)?;
    let lock = fs::File::create(folder.join(format!(".{profession}.lock"))).map_err(failed)?;
    lock.lock().map_err(failed)?;
    Ok(lock)
}

/// Writes the events to the profession's history. The caller holds the lock.
fn record(folder: &Path, profession: &str, events: &[Event]) -> Result<(), PackageError> {
    let path = history::history_path(folder, profession);
    history::append(&path, events).map_err(|e| PackageError::WriteFailed { path: path.display().to_string(), detail: e.to_string() })
}

/// Reads the package, lets `change` edit it and, when `change` says it did, writes the event and then the file. The new file is
/// written beside the old one first and replaces it in one step only after the event is in the history: a change that cannot be
/// recorded is not made.
fn update(folder: &Path, profession: &str, event: Event, change: impl FnOnce(&mut Package) -> bool) -> Result<(bool, Package), PackageError> {
    let path = package_path(folder, profession)?;
    let failed = |e: std::io::Error| PackageError::WriteFailed { path: path.display().to_string(), detail: e.to_string() };
    let _lock = lock(folder, profession)?;
    let mut package = read(folder, profession)?;
    let changed = change(&mut package);
    if changed {
        let tmp = folder.join(format!(".{profession}.package.tmp-{}", std::process::id()));
        fs::write(&tmp, package.to_text()).map_err(failed)?;
        let done = record(folder, profession, &[event]).and_then(|()| fs::rename(&tmp, &path).map_err(failed));
        if done.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        done?;
    }
    Ok((changed, package))
}

fn event(kind: Kind, slug: &Slug, who: &str) -> Event {
    Event { at: now_secs(), kind, slug: slug.clone(), who: who.to_string(), reason: String::new(), note: String::new() }
}

/// One page as a load shows it.
struct Card {
    title: String,
    summary: String,
    trust: &'static str,
    /// The reader has no access: the title is all they get.
    restricted: bool,
}

/// The page's one-line summary: `summary:` in a leading `---` block, else the first line of plain text (not a heading, a code fence
/// or a comment). Empty when the page has neither.
pub fn summary_of(text: &str) -> String {
    let mut lines = text.lines().peekable();
    if lines.peek().map(|l| l.trim_end()) == Some("---") {
        lines.next();
        for line in lines.by_ref() {
            if line.trim_end() == "---" {
                break;
            }
            if let Some(v) = line.strip_prefix("summary:") {
                let v = v.trim().trim_matches(['"', '\'']).trim();
                if !v.is_empty() {
                    return v.to_string();
                }
            }
        }
    }
    let mut in_code = false;
    for line in lines {
        let line = line.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            in_code = !in_code;
        } else if !in_code && !line.is_empty() && !line.starts_with('#') && !line.starts_with("<!--") {
            return line.to_string();
        }
    }
    String::new()
}

fn card(reg: &Registry, roots: &Roots, slug: &Slug, reader: Reader) -> Result<Card, ResolveError> {
    let page = reg.page_of(slug).ok_or_else(|| ResolveError::UnknownSlug(slug.to_string()))?;
    let path = match locate(roots, page) {
        Located::One(path) => path,
        Located::NoRoot => return Err(ResolveError::NoRootForKind(slug.kind().prefix().to_string())),
        Located::Clash(files) => {
            let paths = files.iter().map(|f| f.display().to_string()).collect();
            return Err(ResolveError::PageClash { slug: slug.to_string(), paths });
        }
    };
    let bytes = fs::read(&path).map_err(|e| {
        if e.kind() == ErrorKind::NotFound {
            ResolveError::PageMissing { slug: slug.to_string(), path: path.display().to_string() }
        } else {
            ResolveError::Unreadable { path: path.display().to_string(), detail: e.to_string() }
        }
    })?;
    let text = String::from_utf8_lossy(&bytes);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let (trust, _) = trust_of(&text);
    let restricted = !reader.may_read(trust);
    let summary = if restricted { String::new() } else { summary_of(&text) };
    Ok(Card { title: title_of(&text, stem), summary, trust: trust.name(), restricted })
}

/// The canonical slug of what was asked for, or what was asked for when the registry does not know it.
fn canonical(reg: &Registry, slug: &Slug) -> Slug {
    reg.canonical(slug).unwrap_or_else(|| slug.clone())
}

/// Adds a page to the profession's package. The page must be readable now. Adding a page that is there already (under this slug or an
/// alias of it) changes nothing. The addition is recorded with who, why and one sentence; one that cannot be recorded is refused.
pub fn add(reg: &Registry, roots: &Roots, folder: &Path, profession: &str, link: &Slug, why: &Why) -> Result<String, PackageError> {
    let slug = reg.canonical(link).ok_or_else(|| PackageError::Page(ResolveError::UnknownSlug(link.to_string())))?;
    card(reg, roots, &slug, Reader::Owner).map_err(PackageError::Page)?;
    let added_event = Event { reason: why.reason.clone(), note: why.note.clone(), ..event(Kind::Added, &slug, &why.by) };
    let (added, package) = update(folder, profession, added_event, |p| {
        let new = !p.pages.iter().any(|have| canonical(reg, have) == slug);
        if new {
            p.pages.push(slug.clone());
        }
        new
    })?;
    Ok(format!("{{\"ok\":true,\"profession\":{},\"slug\":{},\"added\":{},\"pages\":{}}}", json_str(profession), json_str(slug.as_str()), added, package.pages.len()))
}

/// Takes a page out of the profession's package. It works for a page that can no longer be read, or that the registry no longer knows.
pub fn remove(reg: &Registry, folder: &Path, profession: &str, link: &Slug, why: &Why) -> Result<String, PackageError> {
    let slug = canonical(reg, link);
    // No file means nothing to take out, and nothing is created for it.
    let (removed, package) = if package_path(folder, profession)?.exists() {
        let removed_event = Event { reason: why.reason.clone(), note: why.note.clone(), ..event(Kind::Removed, &slug, &why.by) };
        update(folder, profession, removed_event, |p| {
            let before = p.pages.len();
            p.pages.retain(|have| canonical(reg, have) != slug);
            p.pages.len() != before
        })?
    } else {
        (false, Package::default())
    };
    Ok(format!("{{\"ok\":true,\"profession\":{},\"slug\":{},\"removed\":{},\"pages\":{}}}", json_str(profession), json_str(slug.as_str()), removed, package.pages.len()))
}

/// What a chat of the profession starts with: the skill, the standing rules and each page's title and one-line summary. A page that
/// cannot be read is listed with `readable` false and why. Each page shown is recorded as listed; when that cannot be written the
/// chat still gets its pages and the answer says `recorded` false and why.
pub fn load(reg: &Registry, roots: &Roots, folder: &Path, profession: &str, reader: Reader, source: &str) -> Result<String, PackageError> {
    let package = read(folder, profession)?;
    let mut unreadable = 0;
    let mut listed_events = Vec::new();
    let pages: Vec<String> = package
        .pages
        .iter()
        .map(|listed| {
            let slug = canonical(reg, listed);
            let name = json_str(slug.as_str());
            match card(reg, roots, &slug, reader) {
                Ok(c) => {
                    listed_events.push(event(Kind::Listed, &slug, source));
                    format!(
                    "{{\"slug\":{},\"readable\":true,\"title\":{},\"summary\":{},\"trust\":{},\"restricted\":{}}}",
                    name,
                    json_str(&c.title),
                    json_str(&c.summary),
                    json_str(c.trust),
                    c.restricted
                    )
                }
                Err(e) => {
                    unreadable += 1;
                    format!("{{\"slug\":{},\"readable\":false,\"error\":{}}}", name, json_str(e.code()))
                }
            }
        })
        .collect();
    // A profession with no pages has nothing to record, and nothing is created for it.
    let written = if listed_events.is_empty() { Ok(()) } else { lock(folder, profession).and_then(|_lock| record(folder, profession, &listed_events)) };
    let recorded = match written {
        Ok(()) => "\"recorded\":true".to_string(),
        Err(e) => format!("\"recorded\":false,\"record_error\":{}", e.to_json()),
    };
    let skill = package.skill.as_deref().map(json_str).unwrap_or_else(|| "null".to_string());
    let rules = package.rules.iter().map(|r| json_str(r)).collect::<Vec<_>>().join(",");
    Ok(format!(
        "{{\"ok\":true,\"profession\":{},\"skill\":{},\"rules\":[{}],\"unreadable\":{},{},\"pages\":[{}]}}",
        json_str(profession),
        skill,
        rules,
        unreadable,
        recorded,
        pages.join(",")
    ))
}

/// Loads a page in full, as `resolve` does, and records that the profession opened it, whether or not the page is in its package: that
/// is how a report finds what is missing. A page that cannot be read is not recorded; a record that cannot be written is said.
pub fn open(reg: &Registry, roots: &Roots, folder: &Path, profession: &str, link: &Slug, reader: Reader, source: &str) -> Result<String, PackageError> {
    package_path(folder, profession)?;
    let gated = resolve_for(reg, roots, link.as_str(), reader).map_err(PackageError::Page)?;
    let slug = Slug::parse(&gated.resolved.slug).unwrap_or_else(|_| canonical(reg, link));
    let written = lock(folder, profession).and_then(|_lock| record(folder, profession, &[event(Kind::Opened, &slug, source)]));
    let mut json = gated.to_json(true);
    json.pop();
    match written {
        Ok(()) => json.push_str(",\"recorded\":true}"),
        Err(e) => json.push_str(&format!(",\"recorded\":false,\"record_error\":{}}}", e.to_json())),
    }
    Ok(json)
}

/// Records that the profession cited a page. Recording is all it does, so a record that cannot be written is the failure.
pub fn cite(reg: &Registry, folder: &Path, profession: &str, link: &Slug, source: &str) -> Result<String, PackageError> {
    let slug = reg.canonical(link).ok_or_else(|| PackageError::Page(ResolveError::UnknownSlug(link.to_string())))?;
    let _lock = lock(folder, profession)?;
    record(folder, profession, &[event(Kind::Cited, &slug, source)])?;
    Ok(format!("{{\"ok\":true,\"profession\":{},\"slug\":{},\"recorded\":true}}", json_str(profession), json_str(slug.as_str())))
}

/// The totals of the profession's history, computed now. It changes nothing.
pub fn report(reg: &Registry, folder: &Path, profession: &str) -> Result<String, PackageError> {
    let package = read(folder, profession)?;
    let path = history::history_path(folder, profession);
    let (events, bad) = history::read(&path).map_err(|e| PackageError::Unreadable { path: path.display().to_string(), detail: e.to_string() })?;
    Ok(format!(
        "{{\"ok\":true,\"profession\":{},\"unreadable_lines\":{},{}}}",
        json_str(profession),
        bad,
        history::report_json(&events, &package.pages, |s| canonical(reg, s))
    ))
}
