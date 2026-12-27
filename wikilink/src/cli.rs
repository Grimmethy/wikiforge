//! The command line of the shared resolver. Callers (the checker, the map worker, the chat plugin, terminals)
//! run it and read one JSON line.
//!
//! `--root` repeats, also for one kind; `--root <kind>/<name>=<folder>` puts `<name>` into that folder's page ids.
//!
//!   wikilink --registry <file> --root <kind>=<folder> [--root ...] [--no-text] [--reader none|invited|owner] resolve <slug[#heading]>
//!   wikilink --registry <file> --root <kind>=<folder> [--root ...] backlinks <slug>
//!   wikilink --registry <file> --root <kind>=<folder> [--root ...] backlinks --page <kind>/<path>
//!   wikilink --registry <file> --root <kind>=<folder> [--root ...] backlinks --all
//!   wikilink --registry <file> --root <kind>=<folder> [--root ...] validate
//!   wikilink --registry <file> --root <kind>=<folder> [--root ...] --packages <folder> --profession <id> --by <who> --reason <why> --note <sentence> package-add <slug>
//!   wikilink --registry <file> --root <kind>=<folder> [--root ...] --packages <folder> --profession <id> --source <where> [--reader ...] package-load | package-open <slug>
//!   wikilink --registry <file> --packages <folder> --profession <id> [--by <who>] [--reason <why>] [--note <sentence>] package-remove <slug>
//!   wikilink --registry <file> --packages <folder> --profession <id> --source <where> package-cite <slug>
//!   wikilink --registry <file> --packages <folder> --profession <id> package-report
//!   wikilink --records <folder> --root <kind>=<folder> [--root ...] card
//!
//! `validate`, `propose` and the batch commands also take `--records <folder> [--old-callers <name,name>]`: they then keep
//! one check record per root up to date for `card` (see [`crate::card_run`]).
//!
//! Exit 0: answered, `"ok":true`. Exit 1: the link is well formed but there is nothing to read (unknown slug,
//! page file missing or unreadable, heading missing). Exit 2: the call is wrong or the setup is (usage, a kind
//! with no folder, registry unreadable or invalid). Every failure prints `{"ok":false,"error":<code>,...}`.

use crate::unlinked::unlinked;
use crate::resolver::{backlinks, backlinks_all, json_str, resolve, root_name_ok, ResolveError, Roots};
use crate::validate::validate;
use crate::{Kind, Registry, Slug};
use crate::migrate;
use crate::package;
use crate::history::{note_ok, BY, REASONS, SOURCES};
use crate::propose::propose;
use crate::card_run::{self, Keep};
use crate::registry_build;
use crate::trust::{resolve_for, Reader};
use crate::vault;
use std::fs;
use std::path::PathBuf;

const USAGE: &str = "usage: wikilink --registry <file> --root <kind>=<folder> [--root ...] [--no-text] [--reader none|invited|owner] resolve <slug[#heading]> | backlinks <slug> | backlinks --page <kind>/<path> | backlinks --all | unlinked <slug> | unlinked --all | validate | propose [--batches <folder> --ledger <file>] | review|approve|change|apply|restore --batch <id> | auto-apply | status | registry-build --out <file> [--registry <earlier file>] | vault-safety --vault <folder> --copy-root <folder> [--date YYYY-MM-DD] | vault-status --vault <folder> --copy-root <folder> | card --records <folder> | package-add <slug> --by <who> --reason <why> --note <sentence>|package-remove <slug>|package-load --source <where>|package-open <slug> --source <where>|package-cite <slug> --source <where>|package-report --packages <folder> --profession <id>; validate, propose and the batch commands keep the card records with --records <folder> [--old-callers <name,name>]";

fn fail(code: i32, error: &str, detail: &str) -> (i32, String) {
    (code, format!("{{\"ok\":false,\"error\":{},\"detail\":{}}}", json_str(error), json_str(detail)))
}

struct Options {
    registry: Option<PathBuf>,
    roots: Roots,
    no_text: bool,
    reader: Option<String>,
    words: Vec<String>,
    out: Option<PathBuf>,
    batches: Option<PathBuf>,
    ledger: Option<PathBuf>,
    batch: Option<String>,
    note: Option<String>,
    vault: Option<PathBuf>,
    copy_root: Option<PathBuf>,
    date: Option<String>,
    git_name: Option<String>,
    git_email: Option<String>,
    page: Option<String>,
    all: bool,
    records: Option<PathBuf>,
    old_callers: Option<String>,
    packages: Option<PathBuf>,
    profession: Option<String>,
    by: Option<String>,
    reason: Option<String>,
    source: Option<String>,
}

fn parse(args: &[String]) -> Result<Options, (i32, String)> {
    let mut o = Options { registry: None, roots: Roots::new(), no_text: false, reader: None, words: Vec::new(), out: None, batches: None, ledger: None, batch: None, note: None, vault: None, copy_root: None, date: None, git_name: None, git_email: None, page: None, all: false, packages: None, profession: None, by: None, reason: None, source: None, records: None, old_callers: None };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--registry" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| fail(2, "usage", "--registry needs a file"))?;
                o.registry = Some(PathBuf::from(v));
            }
            "--root" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| fail(2, "usage", "--root needs <kind>=<folder>"))?;
                let (kind, dir) = v.split_once('=').ok_or_else(|| fail(2, "usage", &format!("--root {v}: expected <kind>=<folder>")))?;
                let (kind, name) = match kind.split_once('/') {
                    Some((k, n)) if root_name_ok(n) => (k, n),
                    Some((_, n)) => return Err(fail(2, "usage", &format!("--root {v}: {n} is not a folder name (lowercase letters, digits, - _ .)"))),
                    None => (kind, ""),
                };
                let kind = Kind::from_prefix(kind).ok_or_else(|| fail(2, "usage", &format!("--root {v}: {kind} is not a kind (skill, ff, mem, doc, vault)")))?;
                o.roots.add_named(kind, name, PathBuf::from(dir));
            }
            "--no-text" => o.no_text = true,
            "--all" => o.all = true,
            flag @ ("--reader" | "--batches" | "--ledger" | "--batch" | "--note" | "--out" | "--vault" | "--copy-root" | "--date" | "--git-name" | "--git-email" | "--page" | "--packages" | "--profession" | "--by" | "--reason" | "--source" | "--records" | "--old-callers") => {
                i += 1;
                let v = args.get(i).ok_or_else(|| fail(2, "usage", &format!("{flag} needs a value")))?.clone();
                match flag {
                    "--reader" => o.reader = Some(v),
                    "--batches" => o.batches = Some(PathBuf::from(v)),
                    "--ledger" => o.ledger = Some(PathBuf::from(v)),
                    "--batch" => o.batch = Some(v),
                    "--note" => o.note = Some(v),
                    "--out" => o.out = Some(PathBuf::from(v)),
                    "--vault" => o.vault = Some(PathBuf::from(v)),
                    "--copy-root" => o.copy_root = Some(PathBuf::from(v)),
                    "--date" => o.date = Some(v),
                    "--git-name" => o.git_name = Some(v),
                    "--page" => o.page = Some(v),
                    "--packages" => o.packages = Some(PathBuf::from(v)),
                    "--profession" => o.profession = Some(v),
                    "--by" => o.by = Some(v),
                    "--reason" => o.reason = Some(v),
                    "--source" => o.source = Some(v),
                    "--records" => o.records = Some(PathBuf::from(v)),
                    "--old-callers" => o.old_callers = Some(v),
                    _ => o.git_email = Some(v),
                }
            }
            word if word.starts_with("--") => return Err(fail(2, "usage", &format!("{word} is not an option; {USAGE}"))),
            word => o.words.push(word.to_string()),
        }
        i += 1;
    }
    Ok(o)
}

fn load_registry(path: &PathBuf) -> Result<Registry, (i32, String)> {
    let text = fs::read_to_string(path).map_err(|e| fail(2, "registry-unreadable", &format!("{}: {}", path.display(), e)))?;
    Registry::from_text(&text).map_err(|e| fail(2, "registry-invalid", &format!("{}: {}", path.display(), e)))
}

/// Runs one command line (the arguments after the program name) and returns the exit code and the one-line answer.
pub fn run(args: &[String]) -> (i32, String) {
    match run_checked(args) {
        Ok(answer) | Err(answer) => answer,
    }
}

fn run_checked(args: &[String]) -> Result<(i32, String), (i32, String)> {
    let o = parse(args)?;
    if matches!(o.words.as_slice(), [c] if c == "vault-safety" || c == "vault-status") {
        return run_vault(&o);
    }
    if matches!(o.words.as_slice(), [c] if matches!(c.as_str(), "review" | "approve" | "change" | "apply" | "restore" | "auto-apply" | "status")) {
        return run_migrate_and_keep(&o);
    }
    if matches!(o.words.as_slice(), [c] if c == "card") {
        let records = o.records.as_ref().ok_or_else(|| fail(2, "usage", "--records <folder> is required"))?;
        if o.roots.is_empty() {
            return Err(fail(2, "usage", "at least one --root <kind>=<folder> is required"));
        }
        return Ok((0, card_run::card_json(records, &o.roots)));
    }
    if matches!(o.words.as_slice(), [c] if c == "registry-build") {
        return run_registry_build(&o);
    }
    let registry = o.registry.as_ref().ok_or_else(|| fail(2, "usage", &format!("--registry is required; {USAGE}")))?;
    if o.words.first().is_some_and(|c| c.starts_with("package-")) {
        return run_package(&o, &load_registry(registry)?);
    }
    let (command, arg) = match o.words.as_slice() {
        [c] if c == "validate" || c == "propose" => (c.as_str(), ""),
        [c] if (c == "backlinks" || c == "unlinked") && (o.page.is_some() || o.all) => (c.as_str(), ""),
        [c, a] if c != "validate" && c != "propose" => (c.as_str(), a.as_str()),
        _ => return Err(fail(2, "usage", USAGE)),
    };
    let reg = load_registry(registry).map_err(|(code, answer)| match keep(&o) {
        Some(k) if matches!(command, "validate" | "propose") => (code, card_run::with_errors(answer, &card_run::not_checked(&k))),
        _ => (code, answer),
    })?;
    match command {
        "validate" => {
            let report = validate(&reg, &o.roots);
            let errors = keep(&o).map(|k| card_run::after_validate(&k, &report, migrate::now_secs())).unwrap_or_default();
            Ok((0, card_run::with_errors(report.to_json(), &errors)))
        }
        "propose" => run_propose(&o, &reg),
        "resolve" => match &o.reader {
            None => match resolve(&reg, &o.roots, arg) {
                Ok(r) => Ok((0, r.to_json(!o.no_text))),
                Err(e) => Ok((e.exit_code(), e.to_json())),
            },
            Some(name) => {
                let reader = Reader::parse(name).ok_or_else(|| fail(2, "usage", &format!("--reader {name}: expected none, invited or owner")))?;
                match resolve_for(&reg, &o.roots, arg, reader) {
                    Ok(g) => Ok((0, g.to_json(!o.no_text))),
                    Err(e) => Ok((e.exit_code(), e.to_json())),
                }
            }
        },
        "backlinks" => {
            if (o.page.is_some() && o.all) || ((o.page.is_some() || o.all) && !arg.is_empty()) {
                return Err(fail(2, "usage", "backlinks takes one of <slug>, --page <kind>/<path> or --all"));
            }
            if o.all {
                let (map, unreadable) = backlinks_all(&reg, &o.roots);
                let each = map
                    .iter()
                    .map(|(slug, list)| format!("{}:[{}]", json_str(slug.as_str()), list.iter().map(|b| b.to_json()).collect::<Vec<_>>().join(",")))
                    .collect::<Vec<_>>()
                    .join(",");
                let bad = unreadable.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(",");
                return Ok((0, format!("{{\"ok\":true,\"backlinks\":{{{}}},\"unreadable\":[{}]}}", each, bad)));
            }
            let slug = match &o.page {
                // The page named by its id: its own slug, so the answer is the one `backlinks <slug>` gives.
                Some(page) => match reg.slug_of(page) {
                    Some(s) => s.clone(),
                    None => return Ok((1, ResolveError::UnknownSlug(page.clone()).to_json())),
                },
                None => match Slug::parse(arg) {
                    Ok(s) => s,
                    Err(_) => return Ok((2, ResolveError::BadLink(arg.to_string()).to_json())),
                },
            };
            let canon = match reg.canonical(&slug) {
                Some(c) => c,
                None => return Ok((1, ResolveError::UnknownSlug(slug.as_str().to_string()).to_json())),
            };
            let (found, unreadable) = backlinks(&reg, &o.roots, &canon);
            let list = found.iter().map(|b| b.to_json()).collect::<Vec<_>>().join(",");
            let bad = unreadable.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(",");
            Ok((0, format!("{{\"ok\":true,\"slug\":{},\"backlinks\":[{}],\"unreadable\":[{}]}}", json_str(canon.as_str()), list, bad)))
        }
        "unlinked" => run_unlinked(&o, &reg, arg),
        other => Err(fail(2, "usage", &format!("{other} is not a command; {USAGE}"))),
    }
}

/// `unlinked <slug>` or `unlinked --all`: the pages that name a page in plain text without linking it. Without `--reader` nothing is held back
/// (as `resolve` and `backlinks`); with `--reader none|invited` a mention written in a page that reader may not read is only counted.
fn run_unlinked(o: &Options, reg: &Registry, arg: &str) -> Result<(i32, String), (i32, String)> {
    if o.all == !arg.is_empty() || o.page.is_some() {
        return Err(fail(2, "usage", "unlinked takes one of <slug> or --all"));
    }
    let reader = match &o.reader {
        None => Reader::Owner,
        Some(name) => Reader::parse(name).ok_or_else(|| fail(2, "usage", &format!("--reader {name}: expected none, invited or owner")))?,
    };
    if o.all {
        return Ok((0, unlinked(reg, &o.roots, None, reader).to_json_all()));
    }
    let slug = match Slug::parse(arg) {
        Ok(s) => s,
        Err(_) => return Ok((2, ResolveError::BadLink(arg.to_string()).to_json())),
    };
    let canon = match reg.canonical(&slug) {
        Some(c) => c,
        None => return Ok((1, ResolveError::UnknownSlug(slug.as_str().to_string()).to_json())),
    };
    Ok((0, unlinked(reg, &o.roots, Some(&canon), reader).to_json_one(canon.as_str())))
}

/// `vault-safety` and `vault-status`: they need no registry, only the vault folder and the folder the copies go in.
fn run_vault(o: &Options) -> Result<(i32, String), (i32, String)> {
    let vault = o.vault.as_ref().ok_or_else(|| fail(2, "usage", "--vault <folder> is required"))?;
    let copy_root = o.copy_root.as_ref().ok_or_else(|| fail(2, "usage", "--copy-root <folder> is required"))?;
    if o.words[0] == "vault-status" {
        return Ok((0, vault::status(vault, copy_root).to_json()));
    }
    let date = o.date.clone().unwrap_or_else(vault::today_utc);
    let name = o.git_name.clone().unwrap_or_else(|| "wikilink".to_string());
    let email = o.git_email.clone().unwrap_or_else(|| "wikilink@localhost".to_string());
    match vault::secure(vault, copy_root, &date, &name, &email) {
        Ok(outcome) => Ok((0, outcome.to_json())),
        Err(e) => Ok((e.exit_code(), e.to_json())),
    }
}

/// The package commands: the pages a profession carries, in one file per profession under `--packages`.
fn run_package(o: &Options, reg: &Registry) -> Result<(i32, String), (i32, String)> {
    let folder = o.packages.as_ref().ok_or_else(|| fail(2, "usage", "--packages <folder> is required"))?;
    let profession = o.profession.as_ref().ok_or_else(|| fail(2, "usage", "--profession <id> is required"))?;
    let slug = |text: &str| Slug::parse(text).map_err(|_| (2, ResolveError::BadLink(text.to_string()).to_json()));
    // A value from a fixed list: absent is empty, anything else than a listed word is refused.
    let listed = |flag: &str, value: &Option<String>, list: &[&str]| match value {
        Some(v) if list.contains(&v.as_str()) => Ok(v.clone()),
        Some(v) => Err(fail(2, "usage", &format!("{flag} {v}: expected one of {}", list.join(", ")))),
        None => Ok(String::new()),
    };
    let needed = |flag: &str, value: &Option<String>, list: &[&str]| match listed(flag, value, list)? {
        v if v.is_empty() => Err(fail(2, "usage", &format!("{flag} is required: one of {}", list.join(", ")))),
        v => Ok(v),
    };
    let why = || -> Result<package::Why, (i32, String)> {
        let note = o.note.clone().unwrap_or_default();
        if o.note.is_some() && !note_ok(&note) {
            return Err(fail(2, "usage", "--note needs one line of plain text"));
        }
        Ok(package::Why { by: listed("--by", &o.by, &BY)?, reason: listed("--reason", &o.reason, &REASONS)?, note })
    };
    let source = || needed("--source", &o.source, &SOURCES);
    let reader = || match &o.reader {
        None => Ok(Reader::Owner),
        Some(name) => Reader::parse(name).ok_or_else(|| fail(2, "usage", &format!("--reader {name}: expected none, invited or owner"))),
    };
    let answer = match o.words.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["package-add", link] => {
            needed("--by", &o.by, &BY)?;
            needed("--reason", &o.reason, &REASONS)?;
            if o.note.is_none() {
                return Err(fail(2, "usage", "--note is required: one plain sentence saying why"));
            }
            package::add(reg, &o.roots, folder, profession, &slug(link)?, &why()?)
        }
        ["package-remove", link] => package::remove(reg, folder, profession, &slug(link)?, &why()?),
        ["package-load"] => package::load(reg, &o.roots, folder, profession, reader()?, &source()?),
        ["package-open", link] => package::open(reg, &o.roots, folder, profession, &slug(link)?, reader()?, &source()?),
        ["package-cite", link] => package::cite(reg, folder, profession, &slug(link)?, &source()?),
        ["package-report"] => package::report(reg, folder, profession),
        _ => return Err(fail(2, "usage", USAGE)),
    };
    match answer {
        Ok(json) => Ok((0, json)),
        Err(e) => Ok((e.exit_code(), e.to_json())),
    }
}

/// `registry-build`: every page under the roots gets a slug; `--registry` is the earlier registry whose slugs stay, `--out` is where the result is saved.
fn run_registry_build(o: &Options) -> Result<(i32, String), (i32, String)> {
    let out = o.out.as_ref().ok_or_else(|| fail(2, "usage", "--out <file> is required"))?;
    if o.roots.is_empty() {
        return Err(fail(2, "usage", "at least one --root <kind>=<folder> is required"));
    }
    let earlier = match &o.registry {
        Some(path) => Some(load_registry(path)?),
        None => None,
    };
    let built = registry_build::build(&o.roots, earlier.as_ref());
    registry_build::save(&built.registry, out).map_err(|e| fail(1, "write-failed", &format!("{}: {}", out.display(), e)))?;
    Ok((0, built.to_json(&out.display().to_string())))
}

fn migrate_err(e: migrate::MigrateError) -> (i32, String) {
    (e.exit_code(), e.to_json())
}

/// `propose`: the proposals. With `--batches` and `--ledger` the ones that have a slug are also saved as batches (one per basis) and logged.
fn run_propose(o: &Options, reg: &Registry) -> Result<(i32, String), (i32, String)> {
    let proposals = propose(reg, &o.roots);
    let mut json = proposals.to_json();
    let mut saved = Vec::new();
    let at = migrate::now_secs();
    match (&o.batches, &o.ledger) {
        (Some(folder), Some(ledger)) => {
            let (events, _) = migrate::read_events(ledger);
            let (batches, rest) = migrate::make_batches(&proposals, &events);
            let now = at;
            for b in &batches {
                migrate::save_batch(folder, b).map_err(migrate_err)?;
                migrate::append_event(ledger, &migrate::Event { at: now, event: "proposed".into(), batch: b.id.clone(), basis: b.basis.clone(), detail: format!("{} links", b.proposals.len()) }).map_err(migrate_err)?;
            }
            let ids: Vec<String> = batches.iter().map(|b| format!("{{\"id\":{},\"basis\":{},\"links\":{}}}", json_str(&b.id), json_str(&b.basis), b.proposals.len())).collect();
            json.pop();
            json.push_str(&format!(",\"batches\":[{}],\"needs_a_person\":{}}}", ids.join(","), rest.len()));
            saved = batches;
        }
        (None, None) => {}
        _ => return Err(fail(2, "usage", "--batches and --ledger go together")),
    }
    let errors = keep(o).map(|k| card_run::after_propose(&k, &proposals, &saved, at)).unwrap_or_default();
    Ok((0, card_run::with_errors(json, &errors)))
}

/// The records a run was asked to keep, when it was.
fn keep(o: &Options) -> Option<Keep<'_>> {
    let old_callers = o.old_callers.as_ref().map(|list| list.split(',').map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect());
    Some(Keep { records: o.records.as_deref()?, roots: &o.roots, ledger: o.ledger.as_deref(), batches: o.batches.as_deref(), old_callers })
}

/// A batch command, then the records: a refused `approve` or `change` is written beside its batch.
fn run_migrate_and_keep(o: &Options) -> Result<(i32, String), (i32, String)> {
    let done = run_migrate(o);
    let cmd = o.words[0].as_str();
    let Some(k) = keep(o).filter(|_| !matches!(cmd, "review" | "status")) else { return done };
    match done {
        Ok((code, answer)) => Ok((code, card_run::with_errors(answer, &card_run::after_batch(&k, None)))),
        Err((code, answer)) => {
            let why = card_run::detail_of(&answer);
            let refused = o.batch.as_deref().filter(|_| matches!(cmd, "approve" | "change")).map(|id| (id, why.as_str()));
            let errors = refused.map(|r| card_run::after_batch(&k, Some(r))).unwrap_or_default();
            Err((code, card_run::with_errors(answer, &errors)))
        }
    }
}

/// The commands that work on saved batches: they need `--batches` and `--ledger` and no registry.
fn run_migrate(o: &Options) -> Result<(i32, String), (i32, String)> {
    let cmd = o.words[0].as_str();
    let ledger = o.ledger.as_ref().ok_or_else(|| fail(2, "usage", "--ledger <file> is required"))?;
    if cmd == "status" {
        let (events, bad) = migrate::read_events(ledger);
        return Ok((0, migrate::status_json(&events, bad)));
    }
    let folder = o.batches.as_ref().ok_or_else(|| fail(2, "usage", "--batches <folder> is required"))?;
    let now = migrate::now_secs();
    if cmd == "auto-apply" {
        let copy_root = o.copy_root.as_ref().ok_or_else(|| fail(2, "usage", "--copy-root <folder> is required"))?;
        let (events, _) = migrate::read_events(ledger);
        let mut done = Vec::new();
        for id in migrate::due_batches(folder, &events) {
            let a = match migrate::apply(&o.roots, folder, ledger, copy_root, &id, now) {
                Ok(a) => a,
                Err(e) => {
                    let (code, body) = migrate_err(e);
                    done.push(format!("{{\"batch\":{},\"failed\":{}}}", json_str(&id), body));
                    return Err((code, format!("{{\"ok\":false,\"applied\":[{}]}}", done.join(","))));
                }
            };
            done.push(format!("{{\"batch\":{},\"links\":{},\"pages\":{},\"copy\":{}}}", json_str(&id), a.links, a.pages, json_str(&a.copy)));
        }
        return Ok((0, format!("{{\"ok\":true,\"applied\":[{}]}}", done.join(","))));
    }
    let id = o.batch.as_ref().ok_or_else(|| fail(2, "usage", "--batch <id> is required"))?;
    let batch = migrate::load_batch(folder, id).map_err(migrate_err)?;
    match cmd {
        "review" => Ok((0, format!("{{\"ok\":true,\"batch\":{}}}", batch.to_json()))),
        "approve" | "change" => {
            let (events, _) = migrate::read_events(ledger);
            if !events.iter().any(|e| e.event == "proposed" && e.batch == *id) {
                return Err(migrate_err(migrate::MigrateError::BatchMissing(format!("batch {id} is not in the ledger"))));
            }
            let (event, detail) = if cmd == "approve" { ("approved", String::new()) } else { ("changed", o.note.clone().unwrap_or_default()) };
            migrate::append_event(ledger, &migrate::Event { at: now, event: event.into(), batch: id.clone(), basis: batch.basis.clone(), detail }).map_err(migrate_err)?;
            let (events, _) = migrate::read_events(ledger);
            let n = migrate::clean_counts(&events).get(&batch.basis).copied().unwrap_or(0);
            Ok((0, format!("{{\"ok\":true,\"batch\":{},\"event\":{},\"clean_in_a_row\":{}}}", json_str(id), json_str(event), n)))
        }
        "apply" | "restore" => {
            let copy_root = o.copy_root.as_ref().ok_or_else(|| fail(2, "usage", "--copy-root <folder> is required"))?;
            if cmd == "apply" {
                let a = migrate::apply(&o.roots, folder, ledger, copy_root, id, now).map_err(migrate_err)?;
                let stale: Vec<String> = a.stale.iter().map(|(p, l)| format!("{{\"page\":{},\"line\":{}}}", json_str(p), l)).collect();
                Ok((0, format!("{{\"ok\":true,\"batch\":{},\"links\":{},\"pages\":{},\"stale\":[{}],\"copy\":{}}}", json_str(id), a.links, a.pages, stale.join(","), json_str(&a.copy))))
            } else {
                let r = migrate::restore(&o.roots, folder, ledger, copy_root, id, now).map_err(migrate_err)?;
                let since: Vec<String> = r.changed_since.iter().map(|p| json_str(p)).collect();
                Ok((0, format!("{{\"ok\":true,\"batch\":{},\"pages\":{},\"changed_since\":[{}]}}", json_str(id), r.pages, since.join(","))))
            }
        }
        _ => Err(fail(2, "usage", USAGE)),
    }
}
