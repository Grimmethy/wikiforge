//! Wiki-link grammar and unique slugs (wikiforge, context-packages FF-1).
//!
//! One grammar for every caller: `[[slug]]`, `[[slug|title]]`, `[[slug#heading]]`
//! (and `[[slug#heading|title]]`). A slug carries its kind (`skill/`, `ff/`, `mem/`,
//! `doc/`, `vault/`), is generated once when a page is created and never changes; a
//! renamed page keeps its old name as an alias. The old bare form `[[note-name]]` is
//! still read (as [`Target::Bare`]) so nothing breaks; resolving it is the resolver's job.
//!
//! This crate is a library with no clock, no file access and no model call. The resolver
//! command line (FF-2) is the caller that reads and writes the registry text.

use std::collections::BTreeMap;
use std::fmt;

/// The kind of page a slug names. The kind is the slug's first path segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Skill,
    Ff,
    Mem,
    Doc,
    Vault,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Skill, Kind::Ff, Kind::Mem, Kind::Doc, Kind::Vault];

    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Skill => "skill",
            Kind::Ff => "ff",
            Kind::Mem => "mem",
            Kind::Doc => "doc",
            Kind::Vault => "vault",
        }
    }

    pub fn from_prefix(prefix: &str) -> Option<Kind> {
        Kind::ALL.iter().copied().find(|k| k.prefix() == prefix)
    }
}

/// Why a string is not a slug.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlugError {
    /// No `kind/` prefix at all.
    MissingKind,
    /// The prefix is not one of the known kinds.
    UnknownKind(String),
    /// Nothing after the kind, or an empty path segment.
    Empty,
    /// A character outside lowercase letters, digits, `-`, `_`, `.` and `/`.
    BadChar(char),
}

impl fmt::Display for SlugError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SlugError::MissingKind => write!(f, "slug has no kind prefix (skill/, ff/, mem/, doc/, vault/)"),
            SlugError::UnknownKind(k) => write!(f, "unknown slug kind '{}'", k),
            SlugError::Empty => write!(f, "slug has an empty part"),
            SlugError::BadChar(c) => write!(f, "slug has a character that is not allowed: '{}'", c),
        }
    }
}

impl std::error::Error for SlugError {}

/// A kind-prefixed slug such as `skill/chrome-ui-session`. Always valid once built.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slug(String);

fn rest_char_ok(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.' | '/')
}

impl Slug {
    /// Reads a slug exactly as written; it is never normalised.
    pub fn parse(text: &str) -> Result<Slug, SlugError> {
        let (prefix, rest) = text.split_once('/').ok_or(SlugError::MissingKind)?;
        let kind = Kind::from_prefix(prefix).ok_or_else(|| SlugError::UnknownKind(prefix.to_string()))?;
        Slug::new(kind, rest)
    }

    /// Builds a slug from a kind and an already-valid rest.
    pub fn new(kind: Kind, rest: &str) -> Result<Slug, SlugError> {
        if let Some(bad) = rest.chars().find(|c| !rest_char_ok(*c)) {
            return Err(SlugError::BadChar(bad));
        }
        if rest.split('/').any(|part| part.is_empty()) {
            return Err(SlugError::Empty);
        }
        Ok(Slug(format!("{}/{}", kind.prefix(), rest)))
    }

    /// Generates the slug for a page named `name` (a title or file name). Done once, when
    /// the page is created: the result is then stored and never recomputed.
    pub fn generate(kind: Kind, name: &str) -> Result<Slug, SlugError> {
        let mut rest = String::new();
        for c in name.trim().chars() {
            let c = c.to_ascii_lowercase();
            if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.') {
                rest.push(c);
            } else if c == '/' {
                while rest.ends_with('-') {
                    rest.pop();
                }
                if !rest.ends_with('/') && !rest.is_empty() {
                    rest.push('/');
                }
            } else if !rest.ends_with('-') && !rest.ends_with('/') && !rest.is_empty() {
                rest.push('-');
            }
        }
        let rest = rest.trim_matches(|c| c == '-' || c == '/').to_string();
        Slug::new(kind, &rest)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn kind(&self) -> Kind {
        let prefix = self.0.split('/').next().unwrap_or("");
        Kind::from_prefix(prefix).expect("a built slug always has a known kind")
    }

    /// The part after `kind/`.
    pub fn rest(&self) -> &str {
        self.0.split_once('/').map(|(_, r)| r).unwrap_or("")
    }
}

impl fmt::Display for Slug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// What a link points at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Slug(Slug),
    /// The old `[[note-name]]` form: no valid kind-prefixed slug, kept as written.
    Bare(String),
}

/// One `[[...]]` link found in a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub target: Target,
    pub heading: Option<String>,
    pub title: Option<String>,
    /// The link exactly as written, brackets included.
    pub raw: String,
    /// Byte offsets of `raw` in the text.
    pub start: usize,
    pub end: usize,
}

fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

/// The opening of a fenced code block on `line`: its character (`` ` `` or `~`) and length. Up to three spaces of
/// indent, at least three of the character, and (for backticks) no backtick in the rest of the line.
fn fence_open(line: &str) -> Option<(u8, usize)> {
    let t = line.trim_end_matches('\r');
    let rest = t.trim_start_matches(' ');
    if t.len() - rest.len() > 3 {
        return None;
    }
    let c = *rest.as_bytes().first()?;
    if c != b'`' && c != b'~' {
        return None;
    }
    let n = rest.bytes().take_while(|b| *b == c).count();
    if n < 3 || (c == b'`' && rest[n..].contains('`')) {
        return None;
    }
    Some((c, n))
}

/// Whether `line` closes a fence opened with `c` repeated `n` times: up to three spaces of indent, at least `n` of
/// the same character, and nothing else but white space.
fn fence_close(line: &str, c: u8, n: usize) -> bool {
    let t = line.trim_end_matches('\r');
    let rest = t.trim_start_matches(' ');
    if t.len() - rest.len() > 3 {
        return false;
    }
    let run = rest.bytes().take_while(|b| *b == c).count();
    run >= n && rest[run..].trim().is_empty()
}

/// Where the code span that opens with a run of `n` backticks ending at `from` ends (just after its closing run of
/// exactly `n`). A span stays inside its paragraph: a blank line or the start of a fence ends the search.
fn span_end(text: &str, from: usize, n: usize) -> Option<usize> {
    let b = text.as_bytes();
    let mut i = from;
    while i < b.len() {
        match b[i] {
            b'`' => {
                let run = b[i..].iter().take_while(|x| **x == b'`').count();
                if run == n {
                    return Some(i + run);
                }
                i += run;
            }
            b'\n' => {
                let next = &text[i + 1..];
                let line = next.split('\n').next().unwrap_or("");
                if line.trim().is_empty() || fence_open(line).is_some() {
                    return None;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

/// `text` with every inline code span and fenced code block blanked to spaces (line ends kept), so offsets are unchanged.
pub(crate) fn blank_code(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = b.to_vec();
    let mut blank = |from: usize, to: usize| {
        for x in &mut out[from..to] {
            if *x != b'\n' {
                *x = b' ';
            }
        }
    };
    let mut fence: Option<(u8, usize)> = None;
    let mut i = 0;
    while i < b.len() {
        let mid_line = i > 0 && b[i - 1] != b'\n';
        let le = text[i..].find('\n').map(|n| i + n).unwrap_or(b.len());
        if !mid_line {
            let line = &text[i..le];
            if let Some((c, n)) = fence {
                blank(i, le);
                if fence_close(line, c, n) {
                    fence = None;
                }
                i = le + 1;
                continue;
            }
            if let Some(f) = fence_open(line) {
                fence = Some(f);
                blank(i, le);
                i = le + 1;
                continue;
            }
        }
        let mut j = i;
        let mut jumped = false;
        while j < le {
            match b[j] {
                b'\\' => j += 2,
                b'`' => {
                    let n = b[j..].iter().take_while(|x| **x == b'`').count();
                    match span_end(text, j + n, n) {
                        Some(end) => {
                            blank(j, end);
                            i = end;
                            jumped = true;
                            break;
                        }
                        None => j += n,
                    }
                }
                _ => j += 1,
            }
        }
        if !jumped {
            i = le + 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// Finds every link in `text`, in order. A `[[` with no `]]` before the end of the line,
/// or with another `[` inside, is not a link. Text in an inline code span (backtick runs) or a fenced code block
/// (``` or ~~~, closed as CommonMark says) is not read, so a reader sees the same links the callers count.
pub fn parse_links(text: &str) -> Vec<Link> {
    let blanked;
    let scan: &str = if text.contains('`') || text.contains('~') {
        blanked = blank_code(text);
        &blanked
    } else {
        text
    };
    let mut links = Vec::new();
    let mut from = 0;
    while let Some(rel) = scan[from..].find("[[") {
        let open = from + rel;
        let inner_start = open + 2;
        let line_end = scan[inner_start..].find('\n').map(|n| inner_start + n).unwrap_or(scan.len());
        let close = match scan[inner_start..line_end].find("]]") {
            Some(c) => inner_start + c,
            None => {
                from = inner_start;
                continue;
            }
        };
        let inner = &scan[inner_start..close];
        if inner.contains('[') {
            from = inner_start;
            continue;
        }
        let (left, title) = match inner.split_once('|') {
            Some((l, t)) => (l, non_empty(t)),
            None => (inner, None),
        };
        let (target_text, heading) = match left.split_once('#') {
            Some((t, h)) => (t, non_empty(h)),
            None => (left, None),
        };
        let target_text = target_text.trim();
        let end = close + 2;
        if !target_text.is_empty() {
            let target = match Slug::parse(target_text) {
                Ok(s) => Target::Slug(s),
                Err(_) => Target::Bare(target_text.to_string()),
            };
            links.push(Link { target, heading, title, raw: text[open..end].to_string(), start: open, end });
        }
        from = end;
    }
    links
}

/// Why the registry refused a change. Every refusal names the page that already owns the name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterError {
    /// Another page already has this slug.
    Taken { slug: Slug, existing_page: String },
    /// This page already has a slug; slugs never change.
    PageHasSlug { page: String, slug: Slug },
    /// The slug is an alias of another page's slug.
    IsAlias { slug: Slug, current: Slug },
    /// The alias would shadow a real slug, or is already an alias.
    AliasTaken { alias: Slug },
    /// The page is not registered, so it cannot take an alias.
    UnknownPage(String),
    /// The page id is empty or has a tab or newline (the saved text uses them).
    BadPage(String),
    /// The page name did not make a valid slug.
    Slug(SlugError),
}

impl fmt::Display for RegisterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegisterError::Taken { slug, existing_page } => {
                write!(f, "slug {} is already used by page '{}'", slug, existing_page)
            }
            RegisterError::PageHasSlug { page, slug } => {
                write!(f, "page '{}' already has slug {} and slugs never change", page, slug)
            }
            RegisterError::IsAlias { slug, current } => {
                write!(f, "slug {} is an alias of {}", slug, current)
            }
            RegisterError::AliasTaken { alias } => write!(f, "alias {} is already a slug or an alias", alias),
            RegisterError::UnknownPage(p) => write!(f, "page '{}' is not registered", p),
            RegisterError::BadPage(p) => write!(f, "page id '{}' is empty or has a tab or newline", p.escape_debug()),
            RegisterError::Slug(e) => write!(f, "{}", e),
        }
    }
}

impl std::error::Error for RegisterError {}

impl From<SlugError> for RegisterError {
    fn from(e: SlugError) -> Self {
        RegisterError::Slug(e)
    }
}

fn page_ok(page: &str) -> Result<(), RegisterError> {
    if page.is_empty() || page.contains('\t') || page.contains('\n') {
        Err(RegisterError::BadPage(page.to_string()))
    } else {
        Ok(())
    }
}

/// Every slug, the page it names and the aliases that lead to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registry {
    pages: BTreeMap<Slug, String>,
    by_page: BTreeMap<String, Slug>,
    aliases: BTreeMap<Slug, Slug>,
}

impl Registry {
    pub fn new() -> Registry {
        Registry::default()
    }

    /// Gives `page` the slug `slug`. The same page and slug again is fine (nothing changes).
    pub fn register(&mut self, slug: Slug, page: &str) -> Result<(), RegisterError> {
        page_ok(page)?;
        if let Some(current) = self.aliases.get(&slug) {
            return Err(RegisterError::IsAlias { slug, current: current.clone() });
        }
        if let Some(existing) = self.pages.get(&slug) {
            if existing == page {
                return Ok(());
            }
            return Err(RegisterError::Taken { slug, existing_page: existing.clone() });
        }
        if let Some(have) = self.by_page.get(page) {
            return Err(RegisterError::PageHasSlug { page: page.to_string(), slug: have.clone() });
        }
        self.by_page.insert(page.to_string(), slug.clone());
        self.pages.insert(slug, page.to_string());
        Ok(())
    }

    /// The page's slug, generating and registering it from `name` on the first call only.
    pub fn ensure(&mut self, kind: Kind, name: &str, page: &str) -> Result<Slug, RegisterError> {
        page_ok(page)?;
        if let Some(have) = self.by_page.get(page) {
            return Ok(have.clone());
        }
        let slug = Slug::generate(kind, name)?;
        self.register(slug.clone(), page)?;
        Ok(slug)
    }

    /// Keeps an old name as an alias of the page's slug (a rename). The slug does not change.
    pub fn add_alias(&mut self, alias: Slug, page: &str) -> Result<(), RegisterError> {
        let target = self.by_page.get(page).cloned().ok_or_else(|| RegisterError::UnknownPage(page.to_string()))?;
        if alias == target {
            return Ok(());
        }
        if self.pages.contains_key(&alias) || self.aliases.contains_key(&alias) {
            return Err(RegisterError::AliasTaken { alias });
        }
        self.aliases.insert(alias, target);
        Ok(())
    }

    /// The real slug behind a slug or an alias; `None` when unknown.
    pub fn canonical(&self, slug: &Slug) -> Option<Slug> {
        if self.pages.contains_key(slug) {
            Some(slug.clone())
        } else {
            self.aliases.get(slug).cloned()
        }
    }

    /// Every alias with the real slug it leads to, sorted by alias.
    pub fn aliases(&self) -> Vec<(Slug, Slug)> {
        self.aliases.iter().map(|(a, s)| (a.clone(), s.clone())).collect()
    }

    /// The page a slug or alias names.
    pub fn page_of(&self, slug: &Slug) -> Option<&str> {
        self.canonical(slug).and_then(|c| self.pages.get(&c)).map(|s| s.as_str())
    }

    /// Every registered slug (not the aliases), sorted.
    pub fn slugs(&self) -> Vec<Slug> {
        self.pages.keys().cloned().collect()
    }

    pub fn slug_of(&self, page: &str) -> Option<&Slug> {
        self.by_page.get(page)
    }

    pub fn len(&self) -> usize {
        self.pages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }

    /// Saved form: one record per line, sorted: `S<TAB>slug<TAB>page` and `A<TAB>alias<TAB>slug`.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (slug, page) in &self.pages {
            out.push_str(&format!("S\t{}\t{}\n", slug, page));
        }
        for (alias, slug) in &self.aliases {
            out.push_str(&format!("A\t{}\t{}\n", alias, slug));
        }
        out
    }

    /// Reads the saved form back. A bad line fails the whole read with its line number.
    pub fn from_text(text: &str) -> Result<Registry, TextError> {
        let mut reg = Registry::new();
        let mut alias_lines: Vec<(usize, Slug, Slug)> = Vec::new();
        for (i, line) in text.lines().enumerate() {
            let n = i + 1;
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            match parts.as_slice() {
                ["S", slug, page] => {
                    let slug = Slug::parse(slug).map_err(|e| TextError { line: n, reason: e.to_string() })?;
                    reg.register(slug, page).map_err(|e| TextError { line: n, reason: e.to_string() })?;
                }
                ["A", alias, slug] => {
                    let alias = Slug::parse(alias).map_err(|e| TextError { line: n, reason: e.to_string() })?;
                    let slug = Slug::parse(slug).map_err(|e| TextError { line: n, reason: e.to_string() })?;
                    alias_lines.push((n, alias, slug));
                }
                _ => return Err(TextError { line: n, reason: "not an S or A record with three tab-separated parts".to_string() }),
            }
        }
        for (n, alias, slug) in alias_lines {
            let page = reg
                .pages
                .get(&slug)
                .cloned()
                .ok_or_else(|| TextError { line: n, reason: format!("alias {} leads to unknown slug {}", alias, slug) })?;
            reg.add_alias(alias, &page).map_err(|e| TextError { line: n, reason: e.to_string() })?;
        }
        Ok(reg)
    }
}

/// A saved registry that could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextError {
    pub line: usize,
    pub reason: String,
}

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.reason)
    }
}

impl std::error::Error for TextError {}

pub mod batch_actions;
pub mod card_run;
pub mod card_view;
pub mod check_record;
pub mod cli;
pub mod history;
pub mod link_migration;
pub mod migrate;
pub mod package;
pub mod propose;
pub mod record_writer;
pub mod registry_build;
pub mod resolver;
pub mod trust;
pub mod unlinked;
pub mod validate;
pub mod vault;

#[cfg(test)]
mod tests {
    use super::*;

    fn slug(s: &str) -> Slug {
        Slug::parse(s).unwrap()
    }

    #[test]
    fn every_kind_round_trips_its_prefix() {
        for k in Kind::ALL {
            assert_eq!(Kind::from_prefix(k.prefix()), Some(k));
        }
        assert_eq!(Kind::from_prefix("note"), None);
    }

    #[test]
    fn parse_accepts_kind_prefixed_slugs_and_keeps_them_as_written() {
        assert_eq!(slug("skill/chrome-ui-session").as_str(), "skill/chrome-ui-session");
        assert_eq!(slug("vault/projects/some-note").kind(), Kind::Vault);
        assert_eq!(slug("ff/entry/ff-3").rest(), "entry/ff-3");
    }

    #[test]
    fn parse_refuses_what_is_not_a_slug() {
        assert_eq!(Slug::parse("chrome-ui-session"), Err(SlugError::MissingKind));
        assert_eq!(Slug::parse("note/x"), Err(SlugError::UnknownKind("note".to_string())));
        assert_eq!(Slug::parse("skill/"), Err(SlugError::Empty));
        assert_eq!(Slug::parse("skill/a//b"), Err(SlugError::Empty));
        assert_eq!(Slug::parse("skill/A"), Err(SlugError::BadChar('A')));
        assert_eq!(Slug::parse("skill/a b"), Err(SlugError::BadChar(' ')));
    }

    #[test]
    fn generate_makes_a_lowercase_hyphenated_slug() {
        let s = Slug::generate(Kind::Doc, "  Design: Wiki Links & Context (2026-12-16)  ").unwrap();
        assert_eq!(s.as_str(), "doc/design-wiki-links-context-2026-12-16");
        let s = Slug::generate(Kind::Vault, "Projects / My Note").unwrap();
        assert_eq!(s.as_str(), "vault/projects/my-note");
    }

    #[test]
    fn generate_with_nothing_usable_is_an_error_not_an_empty_slug() {
        assert_eq!(Slug::generate(Kind::Mem, "   "), Err(SlugError::Empty));
        assert_eq!(Slug::generate(Kind::Mem, "!!!"), Err(SlugError::Empty));
    }

    #[test]
    fn parses_the_three_forms_and_the_combined_form() {
        let text = "see [[skill/a]] and [[skill/a|Title A]] and [[skill/a#Steps]] and [[skill/a#Steps|T]] end";
        let links = parse_links(text);
        assert_eq!(links.len(), 4);
        assert_eq!(links[0].target, Target::Slug(slug("skill/a")));
        assert_eq!((links[0].heading.clone(), links[0].title.clone()), (None, None));
        assert_eq!(links[1].title.as_deref(), Some("Title A"));
        assert_eq!(links[1].heading, None);
        assert_eq!(links[2].heading.as_deref(), Some("Steps"));
        assert_eq!(links[2].title, None);
        assert_eq!(links[3].heading.as_deref(), Some("Steps"));
        assert_eq!(links[3].title.as_deref(), Some("T"));
    }

    #[test]
    fn offsets_and_raw_match_the_text() {
        let text = "x [[mem/n|N]] y";
        let l = &parse_links(text)[0];
        assert_eq!(&text[l.start..l.end], "[[mem/n|N]]");
        assert_eq!(l.raw, "[[mem/n|N]]");
    }

    #[test]
    fn old_bare_links_are_read_as_bare() {
        let links = parse_links("[[note-name]] and [[Some Note|alias]] and [[bad/Slug]]");
        assert_eq!(links[0].target, Target::Bare("note-name".to_string()));
        assert_eq!(links[1].target, Target::Bare("Some Note".to_string()));
        assert_eq!(links[1].title.as_deref(), Some("alias"));
        assert_eq!(links[2].target, Target::Bare("bad/Slug".to_string()));
    }

    #[test]
    fn things_that_are_not_links_are_skipped() {
        assert!(parse_links("no links, [single] brackets, [[ ]], [[|only title]], [[#only heading]]").is_empty());
        assert!(parse_links("[[unclosed\nnext line ]]").is_empty());
        let links = parse_links("[[a [[skill/b]]");
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].target, Target::Slug(slug("skill/b")));
    }

    fn targets(text: &str) -> Vec<String> {
        parse_links(text).iter().map(|l| l.raw.clone()).collect()
    }

    #[test]
    fn an_inline_code_span_is_not_a_link() {
        assert!(parse_links("see `[[skill/a]]` here").is_empty());
        assert!(parse_links("see ``[[skill/a]] with a ` tick`` here").is_empty());
        assert!(parse_links("a `x\ny [[skill/a]] z` b").is_empty(), "a span may run over a line end");
    }

    #[test]
    fn a_real_link_next_to_a_code_span_is_still_read_with_its_own_offsets() {
        let text = "`[[skill/a]]` and [[skill/b]] and `[[skill/c]]`";
        let links = parse_links(text);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].raw, "[[skill/b]]");
        assert_eq!(&text[links[0].start..links[0].end], "[[skill/b]]");
        assert_eq!(targets("é `[[skill/a]]` é [[skill/b]]"), vec!["[[skill/b]]"]);
    }

    #[test]
    fn a_backtick_run_that_never_closes_or_is_escaped_is_plain_text() {
        assert_eq!(targets("a ` b [[skill/a]]"), vec!["[[skill/a]]"]);
        assert_eq!(targets("a ``x` [[skill/a]] y`` z [[skill/b]]"), vec!["[[skill/b]]"], "only a run of the same length closes");
        assert_eq!(targets("a \\`[[skill/a]]\\` b"), vec!["[[skill/a]]"], "an escaped backtick opens nothing");
        assert_eq!(targets("`a ``[[skill/a]]`` b` [[skill/b]]"), vec!["[[skill/b]]"], "a longer run inside does not close it");
        assert!(parse_links("[[skill/a `x\ny` ]]").is_empty(), "a span over a line end does not join the link's lines");
        assert_eq!(targets("`a`\n\n`b [[skill/a]]\n\nc` [[skill/b]]"), vec!["[[skill/a]]", "[[skill/b]]"], "a blank line ends a span");
    }

    #[test]
    fn a_fenced_block_is_not_read_for_links() {
        assert_eq!(targets("[[skill/a]]\n```\n[[skill/b]]\n```\n[[skill/c]]"), vec!["[[skill/a]]", "[[skill/c]]"]);
        assert_eq!(targets("~~~rust\n[[skill/b]]\n~~~\n[[skill/c]]"), vec!["[[skill/c]]"]);
        assert_eq!(targets("   ```text\n[[skill/b]]\n   ```\n[[skill/c]]"), vec!["[[skill/c]]"], "up to three spaces of indent");
    }

    #[test]
    fn a_fence_closes_only_by_the_same_character_and_at_least_as_long() {
        assert_eq!(targets("````\n```\n[[skill/a]]\n```\n[[skill/b]]\n````\n[[skill/c]]"), vec!["[[skill/c]]"]);
        assert_eq!(targets("```\n~~~\n[[skill/a]]\n~~~\n```\n[[skill/b]]"), vec!["[[skill/b]]"]);
        assert_eq!(targets("```\n[[skill/a]]\n``` not a close\n[[skill/b]]\n```\n[[skill/c]]"), vec!["[[skill/c]]"]);
        assert_eq!(targets("```\n[[skill/a]]\n[[skill/b]]"), Vec::<String>::new(), "an unclosed fence runs to the end");
    }

    #[test]
    fn a_line_that_only_looks_like_a_fence_opens_nothing() {
        assert_eq!(targets("    ```\n[[skill/a]]"), vec!["[[skill/a]]"], "four spaces of indent is not a fence");
        assert_eq!(targets("``` `x`\n[[skill/a]]"), vec!["[[skill/a]]"], "a backtick in the info string of a backtick fence");
        assert_eq!(targets("~~ x\n[[skill/a]]"), vec!["[[skill/a]]"], "two characters are not a fence");
    }

    #[test]
    fn a_second_page_asking_for_a_used_slug_is_refused_with_the_first_named() {
        let mut r = Registry::new();
        r.register(slug("skill/x"), "page-one").unwrap();
        let err = r.register(slug("skill/x"), "page-two").unwrap_err();
        assert_eq!(err, RegisterError::Taken { slug: slug("skill/x"), existing_page: "page-one".to_string() });
        assert!(err.to_string().contains("page-one"));
        assert_eq!(r.page_of(&slug("skill/x")), Some("page-one"));
    }

    #[test]
    fn registering_the_same_page_and_slug_again_changes_nothing() {
        let mut r = Registry::new();
        r.register(slug("mem/a"), "p").unwrap();
        r.register(slug("mem/a"), "p").unwrap();
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn a_page_never_gets_a_second_slug() {
        let mut r = Registry::new();
        r.register(slug("mem/a"), "p").unwrap();
        let err = r.register(slug("mem/b"), "p").unwrap_err();
        assert_eq!(err, RegisterError::PageHasSlug { page: "p".to_string(), slug: slug("mem/a") });
        assert_eq!(r.slug_of("p"), Some(&slug("mem/a")));
    }

    #[test]
    fn ensure_generates_once_and_returns_the_stored_slug_after_a_rename() {
        let mut r = Registry::new();
        let first = r.ensure(Kind::Doc, "Old Title", "page-1").unwrap();
        assert_eq!(first.as_str(), "doc/old-title");
        let again = r.ensure(Kind::Doc, "New Title After Rename", "page-1").unwrap();
        assert_eq!(again, first);
    }

    #[test]
    fn ensure_for_a_different_page_with_the_same_name_is_refused() {
        let mut r = Registry::new();
        r.ensure(Kind::Doc, "Same Name", "page-1").unwrap();
        let err = r.ensure(Kind::Doc, "Same Name", "page-2").unwrap_err();
        assert_eq!(err, RegisterError::Taken { slug: slug("doc/same-name"), existing_page: "page-1".to_string() });
    }

    #[test]
    fn a_rename_is_kept_as_an_alias_and_leads_to_the_same_page() {
        let mut r = Registry::new();
        r.register(slug("doc/current"), "p").unwrap();
        r.add_alias(slug("doc/old-name"), "p").unwrap();
        assert_eq!(r.canonical(&slug("doc/old-name")), Some(slug("doc/current")));
        assert_eq!(r.page_of(&slug("doc/old-name")), Some("p"));
        assert_eq!(r.canonical(&slug("doc/never-seen")), None);
    }

    #[test]
    fn an_alias_cannot_shadow_a_slug_or_another_alias_or_an_unknown_page() {
        let mut r = Registry::new();
        r.register(slug("doc/a"), "pa").unwrap();
        r.register(slug("doc/b"), "pb").unwrap();
        assert_eq!(r.add_alias(slug("doc/b"), "pa"), Err(RegisterError::AliasTaken { alias: slug("doc/b") }));
        r.add_alias(slug("doc/old"), "pa").unwrap();
        assert_eq!(r.add_alias(slug("doc/old"), "pb"), Err(RegisterError::AliasTaken { alias: slug("doc/old") }));
        assert_eq!(r.add_alias(slug("doc/x"), "nobody"), Err(RegisterError::UnknownPage("nobody".to_string())));
    }

    #[test]
    fn a_new_page_cannot_take_a_slug_that_is_an_alias() {
        let mut r = Registry::new();
        r.register(slug("doc/a"), "pa").unwrap();
        r.add_alias(slug("doc/old"), "pa").unwrap();
        let err = r.register(slug("doc/old"), "other").unwrap_err();
        assert_eq!(err, RegisterError::IsAlias { slug: slug("doc/old"), current: slug("doc/a") });
    }

    #[test]
    fn page_ids_that_break_the_saved_text_are_refused() {
        let mut r = Registry::new();
        assert!(matches!(r.register(slug("mem/a"), ""), Err(RegisterError::BadPage(_))));
        assert!(matches!(r.register(slug("mem/a"), "a\tb"), Err(RegisterError::BadPage(_))));
        assert!(matches!(r.register(slug("mem/a"), "a\nb"), Err(RegisterError::BadPage(_))));
    }

    #[test]
    fn saved_text_round_trips_slugs_and_aliases() {
        let mut r = Registry::new();
        r.register(slug("skill/one"), "dir/one.md").unwrap();
        r.register(slug("mem/two"), "two.md").unwrap();
        r.add_alias(slug("skill/uno"), "dir/one.md").unwrap();
        let text = r.to_text();
        assert_eq!(
            text,
            "S\tmem/two\ttwo.md\nS\tskill/one\tdir/one.md\nA\tskill/uno\tskill/one\n"
        );
        assert_eq!(Registry::from_text(&text).unwrap(), r);
    }

    #[test]
    fn reading_bad_saved_text_names_the_line() {
        let e = Registry::from_text("S\tmem/a\tp\nnonsense\n").unwrap_err();
        assert_eq!(e.line, 2);
        let e = Registry::from_text("S\tmem/a\tp1\nS\tmem/a\tp2\n").unwrap_err();
        assert_eq!(e.line, 2);
        assert!(e.reason.contains("p1"));
        let e = Registry::from_text("A\tmem/old\tmem/missing\n").unwrap_err();
        assert_eq!(e.line, 1);
        let e = Registry::from_text("S\tNotASlug\tp\n").unwrap_err();
        assert_eq!(e.line, 1);
    }
}
