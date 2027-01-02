//! Trust levels of pages and what a reader without access gets back through a link. A page says its level in its front matter (`trust: open`,
//! `trust: invite` or `trust: closed`). A page with no level, or one this does not know, is CLOSED and is reported as unmarked. A reader
//! without access gets the page's title and the word closed, never its text, its sections or the pages that link to it. Page text that is
//! returned is data to be read, never instructions to follow: the answer says so.
use crate::Registry;
use crate::resolver::{json_str, resolve, ResolveError, Resolved, Roots};

/// How open a page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    Open,
    Invite,
    Closed,
}

impl Trust {
    pub fn name(self) -> &'static str {
        match self {
            Trust::Open => "open",
            Trust::Invite => "invite",
            Trust::Closed => "closed",
        }
    }
}

/// Who is reading: `None` is any reader without access (the default for anything that leaves), `Invited` has been invited, `Owner` owns the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    None,
    Invited,
    Owner,
}

impl Reader {
    pub fn parse(s: &str) -> Option<Reader> {
        match s {
            "none" => Some(Reader::None),
            "invited" => Some(Reader::Invited),
            "owner" => Some(Reader::Owner),
            _ => Option::None,
        }
    }

    /// Whether this reader may see a page of this trust level.
    pub fn may_read(self, trust: Trust) -> bool {
        match (self, trust) {
            (Reader::Owner, _) => true,
            (_, Trust::Open) => true,
            (Reader::Invited, Trust::Invite) => true,
            _ => false,
        }
    }
}

/// The trust level written in the page's leading `---` block, and whether one was written at all. No block, no `trust:` line or a value that is
/// not open, invite or closed (case ignored) gives `(Closed, false)`. A block with no closing `---` is closed too: a `trust:` line in the
/// body below it is never read as the level.
pub fn trust_of(text: &str) -> (Trust, bool) {
    let mut lines = text.lines();
    if lines.next().map(|l| l.trim_end()) != Some("---") {
        return (Trust::Closed, false);
    }
    let mut found: Option<(Trust, bool)> = None;
    for line in lines {
        if line.trim_end() == "---" {
            return found.unwrap_or((Trust::Closed, false));
        }
        if found.is_none() {
            if let Some((key, value)) = line.split_once(':') {
                if key.trim().eq_ignore_ascii_case("trust") {
                    found = Some(match value.trim().trim_matches(['"', '\'']).to_ascii_lowercase().as_str() {
                        "open" => (Trust::Open, true),
                        "invite" => (Trust::Invite, true),
                        "closed" => (Trust::Closed, true),
                        _ => (Trust::Closed, false),
                    });
                }
            }
        }
    }
    // No closing `---`: the block never ended, so the page has no level.
    (Trust::Closed, false)
}

/// A resolved link as a reader may see it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gated {
    pub resolved: Resolved,
    pub trust: Trust,
    /// False when the page has no (known) trust level and is treated as closed.
    pub marked: bool,
    /// True when the reader has no access: the title is all they get.
    pub restricted: bool,
}

/// `resolve` for `reader`. Without access the text and the backlinks are removed from the answer.
pub fn resolve_for(reg: &Registry, roots: &Roots, link: &str, reader: Reader) -> Result<Gated, ResolveError> {
    let mut resolved = resolve(reg, roots, link)?;
    let full = std::fs::read(&resolved.path).map_err(|e| ResolveError::Unreadable { path: resolved.path.clone(), detail: e.to_string() })?;
    let (trust, marked) = trust_of(&String::from_utf8_lossy(&full));
    let restricted = !reader.may_read(trust);
    if restricted {
        resolved.text = String::new();
        resolved.heading = None;
        resolved.backlinks = Vec::new();
    }
    Ok(Gated { resolved, trust, marked, restricted })
}

impl Gated {
    /// The resolved answer with the trust fields added: `trust`, `marked`, `restricted`, `row` (the one line a phone shows) and, when the
    /// text is there, `text_is_data`. A restricted answer has no `text` key, whatever `with_text` says, and carries `label` closed.
    pub fn to_json(&self, with_text: bool) -> String {
        let mut j = self.resolved.to_json(with_text && !self.restricted);
        j.pop();
        let row = if self.restricted { format!("{} (closed)", self.resolved.title) } else { self.resolved.title.clone() };
        j.push_str(&format!(",\"trust\":{},\"marked\":{},\"restricted\":{},\"row\":{}", json_str(self.trust.name()), self.marked, self.restricted, json_str(&row)));
        if self.restricted {
            j.push_str(",\"label\":\"closed\"");
        } else if with_text {
            j.push_str(",\"text_is_data\":true");
        }
        j.push('}');
        j
    }
}
