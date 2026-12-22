//! Unlinked mentions: the pages that name a page in plain words without linking it. A page is named by its title, the name its slug ends in
//! and each alias. A mention is a run of those words in a page's text outside a `[[link]]`, a code span or block and the front matter; case,
//! hyphens, spaces and punctuation between the words do not matter. It only reports: no page is changed. Each mention carries the line as it
//! is and as it would be with a link (the shape of a link proposal), for a person to review; nothing applies it.
//! Closed pages: for a reader without access a mention written in a page the reader may not read is left out and only counted, and a page the
//! reader may not read gets no mentions at all (its title and `closed`).
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;

use crate::resolver::{json_str, scan_pages, title_of, Roots};
use crate::trust::{trust_of, Reader};
use crate::{blank_code, parse_links, Registry, Slug};

/// One place a page is named in plain text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mention {
    /// The page the words are written in (a page id), its slug when it has one, and the line.
    pub page: String,
    pub slug: Option<String>,
    pub kind: String,
    pub line: usize,
    /// The words as written in the text.
    pub written: String,
    /// The line as it is, and with the words made a link to the page (`[[slug|words as written]]`).
    pub before: String,
    pub after: String,
}

/// One page and the places it is named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subject {
    pub slug: String,
    pub title: String,
    /// The reader may not read this page: only its title is given, no mention.
    pub restricted: bool,
    pub mentions: Vec<Mention>,
    /// Mentions written in pages the reader may not read: counted, not shown.
    pub closed_mentions: usize,
}

/// What one scan found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unlinked {
    pub subjects: Vec<Subject>,
    /// Pages that could not be read; their mentions and their own names are not in the answer.
    pub unchecked: Vec<String>,
    /// Mentions per kind of the page they are written in (every kind with a mention).
    pub per_kind: BTreeMap<String, usize>,
}

struct Word {
    text: String,
    start: usize,
    end: usize,
}

fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut cur: Option<(usize, String)> = None;
    for (i, c) in text.char_indices() {
        if c.is_alphanumeric() {
            match &mut cur {
                Some((_, w)) => w.extend(c.to_lowercase()),
                None => cur = Some((i, c.to_lowercase().collect())),
            }
        } else if let Some((start, w)) = cur.take() {
            out.push(Word { text: w, start, end: i });
        }
    }
    if let Some((start, w)) = cur {
        out.push(Word { text: w, start, end: text.len() });
    }
    out
}

fn name_words(name: &str) -> Vec<String> {
    words(name).into_iter().map(|w| w.text).collect()
}

/// `text` with the leading front matter block blanked to spaces (line ends kept).
fn blank_front(text: &str) -> String {
    let mut lines = text.split_inclusive('\n');
    if lines.next().map(|l| l.trim_end()) != Some("---") {
        return text.to_string();
    }
    let mut end = None;
    let mut offset = text.find('\n').map_or(text.len(), |n| n + 1);
    for line in lines {
        if line.trim_end() == "---" {
            end = Some(offset + line.len());
            break;
        }
        offset += line.len();
    }
    let Some(end) = end else { return text.to_string() };
    text.char_indices().map(|(i, c)| if i < end && c != '\n' { ' ' } else { c }).collect()
}

/// `text` with every `[[link]]`, code span and block and the front matter blanked, offsets unchanged.
fn plain_text(text: &str) -> String {
    let mut blanked = blank_front(&blank_code(text)).into_bytes();
    for link in parse_links(text) {
        for x in &mut blanked[link.start..link.end] {
            if *x != b'\n' {
                *x = b' ';
            }
        }
    }
    String::from_utf8(blanked).unwrap_or_default()
}

struct Name {
    subject: usize,
    words: Vec<String>,
}

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset].bytes().filter(|b| *b == b'\n').count() + 1
}

/// The mentions of `only` (a canonical slug) or, with `None`, of every registered page. `reader` gates closed pages.
pub fn unlinked(reg: &Registry, roots: &Roots, only: Option<&Slug>, reader: Reader) -> Unlinked {
    let (pages, mut unchecked) = scan_pages(roots);
    let mut texts: Vec<(usize, String)> = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        match fs::read(&page.path) {
            Ok(b) => texts.push((i, String::from_utf8_lossy(&b).into_owned())),
            Err(_) => unchecked.push(page.path.display().to_string()),
        }
    }
    let mut aliases_of: HashMap<String, Vec<String>> = HashMap::new();
    for (alias, canon) in reg.aliases() {
        aliases_of.entry(canon.as_str().to_string()).or_default().push(alias.as_str().to_string());
    }
    let last_part = |slug: &str| slug.rsplit('/').next().unwrap_or("").to_string();
    let mut subjects: Vec<Subject> = Vec::new();
    let mut names: Vec<Name> = Vec::new();
    let mut subject_page: Vec<String> = Vec::new();
    let mut subject_slug: Vec<String> = Vec::new();
    for (i, text) in &texts {
        let page = &pages[*i];
        let Some(slug) = reg.slug_of(&page.id) else { continue };
        let Some(canon) = reg.canonical(slug) else { continue };
        if only.map_or(false, |o| o != &canon) || reg.page_of(&canon) != Some(page.id.as_str()) {
            continue;
        }
        let stem = page.path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let title = title_of(text, stem);
        let (trust, _) = trust_of(text);
        let idx = subjects.len();
        subjects.push(Subject { slug: canon.as_str().to_string(), title: title.clone(), restricted: !reader.may_read(trust), mentions: Vec::new(), closed_mentions: 0 });
        subject_page.push(page.id.clone());
        subject_slug.push(canon.as_str().to_string());
        if subjects[idx].restricted {
            continue;
        }
        let mut seen: BTreeSet<Vec<String>> = BTreeSet::new();
        let mut candidates = vec![title, last_part(canon.as_str())];
        candidates.extend(aliases_of.get(canon.as_str()).into_iter().flatten().map(|a| last_part(a)));
        for c in candidates {
            let w = name_words(&c);
            if !w.is_empty() && seen.insert(w.clone()) {
                names.push(Name { subject: idx, words: w });
            }
        }
    }
    let mut by_first: HashMap<&str, Vec<&Name>> = HashMap::new();
    for n in &names {
        by_first.entry(n.words[0].as_str()).or_default().push(n);
    }
    let mut per_kind: BTreeMap<String, usize> = BTreeMap::new();
    for (i, text) in &texts {
        let page = &pages[*i];
        let plain = plain_text(text);
        let found = words(&plain);
        let (trust, _) = trust_of(text);
        let may_read = reader.may_read(trust);
        // Of the names of one page that start at the same word the longest wins; of overlapping ones the first.
        let mut hits: Vec<(usize, usize, usize, usize)> = Vec::new(); // (subject, first word, last word, name length)
        for (at, w) in found.iter().enumerate() {
            let Some(list) = by_first.get(w.text.as_str()) else { continue };
            for n in list {
                if subject_page[n.subject] == page.id {
                    continue;
                }
                let len = n.words.len();
                if at + len <= found.len() && (0..len).all(|k| found[at + k].text == n.words[k]) && !plain[found[at].start..found[at + len - 1].end].contains('\n') {
                    hits.push((n.subject, at, at + len - 1, len));
                }
            }
        }
        hits.sort_by(|a, b| (a.0, a.1, std::cmp::Reverse(a.3)).cmp(&(b.0, b.1, std::cmp::Reverse(b.3))));
        let mut reach: HashMap<usize, usize> = HashMap::new();
        for (subject, first, last, _) in hits {
            // Names of one page that overlap (a title with "the" and a slug name without it) give one mention: the first, longest one.
            if reach.get(&subject).map_or(false, |r| first <= *r) {
                continue;
            }
            reach.insert(subject, last);
            if !may_read {
                subjects[subject].closed_mentions += 1;
                continue;
            }
            let (start, end) = (found[first].start, found[last].end);
            let line_start = text[..start].rfind('\n').map_or(0, |n| n + 1);
            let line_end = text[end..].find('\n').map_or(text.len(), |n| end + n);
            let before = text[line_start..line_end].trim_end_matches('\r').to_string();
            let written = text[start..end].to_string();
            let link = format!("[[{}|{}]]", subject_slug[subject], written);
            let after = format!("{}{}{}", &text[line_start..start], link, text[end..line_end].trim_end_matches('\r'));
            *per_kind.entry(page.kind.prefix().to_string()).or_default() += 1;
            subjects[subject].mentions.push(Mention {
                page: page.id.clone(),
                slug: reg.slug_of(&page.id).map(|s| s.as_str().to_string()),
                kind: page.kind.prefix().to_string(),
                line: line_of(text, start),
                written,
                before,
                after,
            });
        }
    }
    for s in &mut subjects {
        s.mentions.sort_by(|a, b| (&a.page, a.line, &a.written).cmp(&(&b.page, b.line, &b.written)));
    }
    Unlinked { subjects, unchecked, per_kind }
}

impl Mention {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"page\":{},\"slug\":{},\"kind\":{},\"line\":{},\"written\":{},\"reason\":\"unlinked-mention\",\"before\":{},\"after\":{}}}",
            json_str(&self.page),
            self.slug.as_ref().map_or("null".to_string(), |s| json_str(s)),
            json_str(&self.kind),
            self.line,
            json_str(&self.written),
            json_str(&self.before),
            json_str(&self.after)
        )
    }
}

impl Subject {
    pub fn to_json(&self) -> String {
        let list = self.mentions.iter().map(Mention::to_json).collect::<Vec<_>>().join(",");
        let mut out = format!("{{\"slug\":{},\"title\":{},\"restricted\":{}", json_str(&self.slug), json_str(&self.title), self.restricted);
        if self.restricted {
            out.push_str(",\"label\":\"closed\"");
        }
        out.push_str(&format!(",\"mentions\":[{}],\"closed_mentions\":{}}}", list, self.closed_mentions));
        out
    }
}

impl Unlinked {
    fn tail(&self) -> String {
        let bad = self.unchecked.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(",");
        let kinds = self.per_kind.iter().map(|(k, n)| format!("{}:{}", json_str(k), n)).collect::<Vec<_>>().join(",");
        format!("\"unchecked\":[{}],\"per_kind\":{{{}}}", bad, kinds)
    }

    /// The answer for one page: its subject object with the unchecked list and the per-kind counts added.
    pub fn to_json_one(&self, slug: &str) -> String {
        match self.subjects.iter().find(|s| s.slug == slug) {
            Some(s) => {
                let mut j = s.to_json();
                j.pop();
                format!("{{\"ok\":true,{},{}}}", &j[1..], self.tail())
            }
            None => format!("{{\"ok\":true,\"slug\":{},\"mentions\":[],\"closed_mentions\":0,{}}}", json_str(slug), self.tail()),
        }
    }

    /// The answer for every page: the pages that have a mention (or a closed count), a restricted page with its label, and the totals.
    pub fn to_json_all(&self) -> String {
        let shown: Vec<&Subject> = self.subjects.iter().filter(|s| !s.mentions.is_empty() || s.closed_mentions > 0 || s.restricted).collect();
        let total: usize = self.subjects.iter().map(|s| s.mentions.len()).sum();
        format!(
            "{{\"ok\":true,\"pages\":{},\"mentions\":{},\"unlinked\":[{}],{}}}",
            self.subjects.len(),
            total,
            shown.iter().map(|s| s.to_json()).collect::<Vec<_>>().join(","),
            self.tail()
        )
    }
}
