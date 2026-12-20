//! The link history of a profession: who added which page and why, and each time a page was listed, opened or cited. One append-only
//! file per profession, `<folder>/<profession>.history`, apart from the pages, the registry and the package, and never part of what a
//! chat loads. One event per line, tab separated: `at` (seconds since 1970), event, slug, who or source, reason, note. A field with
//! nothing to say is empty. Nothing is counted until a report is asked for.

use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::resolver::json_str;
use crate::Slug;

/// Who adds or removes a page.
pub const BY: [&str; 4] = ["person", "system", "handoff", "skill"];
/// Why a page was added.
pub const REASONS: [&str; 5] = ["owner-request", "needed-for-work", "found-missing", "handed-over", "used-by-skill"];
/// Where a page was listed, opened or cited.
pub const SOURCES: [&str; 3] = ["chat", "worker", "terminal"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Added,
    Removed,
    Listed,
    Opened,
    Cited,
}

impl Kind {
    const ALL: [Kind; 5] = [Kind::Added, Kind::Removed, Kind::Listed, Kind::Opened, Kind::Cited];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Added => "added",
            Kind::Removed => "removed",
            Kind::Listed => "listed",
            Kind::Opened => "opened",
            Kind::Cited => "cited",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: u64,
    pub kind: Kind,
    pub slug: Slug,
    /// For `added` and `removed` one of [`BY`] (empty for a removal that did not say); for the others one of [`SOURCES`].
    pub who: String,
    pub reason: String,
    pub note: String,
}

impl Event {
    fn to_line(&self) -> String {
        format!("{}\t{}\t{}\t{}\t{}\t{}\n", self.at, self.kind.name(), self.slug, self.who, self.reason, self.note)
    }

    fn from_line(line: &str) -> Option<Event> {
        let parts: Vec<&str> = line.split('\t').collect();
        let [at, kind, slug, who, reason, note] = parts.as_slice() else { return None };
        Some(Event {
            at: at.parse().ok()?,
            kind: Kind::ALL.iter().copied().find(|k| k.name() == *kind)?,
            slug: Slug::parse(slug).ok()?,
            who: who.to_string(),
            reason: reason.to_string(),
            note: note.to_string(),
        })
    }
}

/// True for one line of plain text with something in it.
pub fn note_ok(note: &str) -> bool {
    !note.trim().is_empty() && !note.chars().any(char::is_control)
}

/// The history file of a profession. The caller has checked the profession id.
pub fn history_path(folder: &Path, profession: &str) -> PathBuf {
    folder.join(format!("{profession}.history"))
}

/// Adds events at the end of the history in one write. The caller holds the profession's lock.
pub fn append(path: &Path, events: &[Event]) -> std::io::Result<()> {
    if events.is_empty() {
        return Ok(());
    }
    let mut text: String = events.iter().map(Event::to_line).collect();
    // A last line cut off by a full disk must not swallow the next event.
    match fs::read(path) {
        Ok(old) if old.last().is_some_and(|b| *b != b'\n') => text.insert(0, '\n'),
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(text.as_bytes())
}

/// Every event, oldest first, and how many lines are not events. No file is no events.
pub fn read(path: &Path) -> std::io::Result<(Vec<Event>, usize)> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok((Vec::new(), 0)),
        Err(e) => return Err(e),
    };
    let mut events = Vec::new();
    let mut bad = 0;
    for line in String::from_utf8_lossy(&bytes).lines().filter(|l| !l.is_empty()) {
        match Event::from_line(line) {
            Some(e) => events.push(e),
            None => bad += 1,
        }
    }
    Ok((events, bad))
}

#[derive(Default)]
struct Totals {
    added: usize,
    removed: usize,
    listed: usize,
    opened: usize,
    cited: usize,
    /// The latest addition: (at, by, reason, note).
    last_added: Option<(u64, String, String, String)>,
}

impl Totals {
    fn used(&self) -> usize {
        self.opened + self.cited
    }
}

/// The report: each page's totals and latest addition, then the pages of the package that were listed and never opened or cited
/// (`unused`) and the pages opened or cited that are not in the package (`missing`). It changes nothing.
pub fn report_json(events: &[Event], in_package: &[Slug], canonical: impl Fn(&Slug) -> Slug) -> String {
    let mut pages: BTreeMap<Slug, Totals> = in_package.iter().map(|s| (canonical(s), Totals::default())).collect();
    let listed_now: Vec<Slug> = pages.keys().cloned().collect();
    for e in events {
        let t = pages.entry(canonical(&e.slug)).or_default();
        match e.kind {
            Kind::Added => {
                t.added += 1;
                t.last_added = Some((e.at, e.who.clone(), e.reason.clone(), e.note.clone()));
            }
            Kind::Removed => t.removed += 1,
            Kind::Listed => t.listed += 1,
            Kind::Opened => t.opened += 1,
            Kind::Cited => t.cited += 1,
        }
    }
    let list = |keep: &dyn Fn(&Slug, &Totals) -> bool| {
        pages.iter().filter(|(s, t)| keep(s, t)).map(|(s, _)| json_str(s.as_str())).collect::<Vec<_>>().join(",")
    };
    let unused = list(&|s, t| listed_now.contains(s) && t.listed > 0 && t.used() == 0);
    let missing = list(&|s, t| !listed_now.contains(s) && t.used() > 0);
    let each: Vec<String> = pages
        .iter()
        .map(|(slug, t)| {
            let last = match &t.last_added {
                Some((at, by, reason, note)) => format!("{{\"at\":{at},\"by\":{},\"reason\":{},\"note\":{}}}", json_str(by), json_str(reason), json_str(note)),
                None => "null".to_string(),
            };
            format!(
                "{{\"slug\":{},\"in_package\":{},\"added\":{},\"removed\":{},\"listed\":{},\"opened\":{},\"cited\":{},\"last_added\":{}}}",
                json_str(slug.as_str()),
                listed_now.contains(slug),
                t.added,
                t.removed,
                t.listed,
                t.opened,
                t.cited,
                last
            )
        })
        .collect();
    format!("\"pages\":[{}],\"unused\":[{unused}],\"missing\":[{missing}]", each.join(","))
}
