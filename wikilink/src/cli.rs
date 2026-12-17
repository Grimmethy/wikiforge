//! The command line of the shared resolver. Callers (the checker, the map worker, the chat plugin, terminals)
//! run it and read one JSON line.
//!
//!   wikilink --registry <file> --root <kind>=<folder> [--root ...] [--no-text] resolve <slug[#heading]>
//!   wikilink --registry <file> --root <kind>=<folder> [--root ...] backlinks <slug>
//!   wikilink --registry <file> --root <kind>=<folder> [--root ...] validate
//!
//! Exit 0: answered, `"ok":true`. Exit 1: the link is well formed but there is nothing to read (unknown slug,
//! page file missing or unreadable, heading missing). Exit 2: the call is wrong or the setup is (usage, a kind
//! with no folder, registry unreadable or invalid). Every failure prints `{"ok":false,"error":<code>,...}`.

use crate::resolver::{backlinks, json_str, resolve, ResolveError, Roots};
use crate::validate::validate;
use crate::{Kind, Registry, Slug};
use crate::registry_build;
use crate::vault;
use std::fs;
use std::path::PathBuf;

const USAGE: &str = "usage: wikilink --registry <file> --root <kind>=<folder> [--root ...] [--no-text] resolve <slug[#heading]> | backlinks <slug> | validate | registry-build --out <file> [--registry <earlier file>] | vault-safety --vault <folder> --copy-root <folder> [--date YYYY-MM-DD] | vault-status --vault <folder> --copy-root <folder>";

fn fail(code: i32, error: &str, detail: &str) -> (i32, String) {
    (code, format!("{{\"ok\":false,\"error\":{},\"detail\":{}}}", json_str(error), json_str(detail)))
}

struct Options {
    registry: Option<PathBuf>,
    roots: Roots,
    no_text: bool,
    words: Vec<String>,
    out: Option<PathBuf>,
    vault: Option<PathBuf>,
    copy_root: Option<PathBuf>,
    date: Option<String>,
    git_name: Option<String>,
    git_email: Option<String>,
}

fn parse(args: &[String]) -> Result<Options, (i32, String)> {
    let mut o = Options { registry: None, roots: Roots::new(), no_text: false, words: Vec::new(), out: None, vault: None, copy_root: None, date: None, git_name: None, git_email: None };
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
                let kind = Kind::from_prefix(kind).ok_or_else(|| fail(2, "usage", &format!("--root {v}: {kind} is not a kind (skill, ff, mem, doc, vault)")))?;
                o.roots.add(kind, PathBuf::from(dir));
            }
            "--no-text" => o.no_text = true,
            flag @ ("--out" | "--vault" | "--copy-root" | "--date" | "--git-name" | "--git-email") => {
                i += 1;
                let v = args.get(i).ok_or_else(|| fail(2, "usage", &format!("{flag} needs a value")))?.clone();
                match flag {
                    "--out" => o.out = Some(PathBuf::from(v)),
                    "--vault" => o.vault = Some(PathBuf::from(v)),
                    "--copy-root" => o.copy_root = Some(PathBuf::from(v)),
                    "--date" => o.date = Some(v),
                    "--git-name" => o.git_name = Some(v),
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
    if matches!(o.words.as_slice(), [c] if c == "registry-build") {
        return run_registry_build(&o);
    }
    let registry = o.registry.as_ref().ok_or_else(|| fail(2, "usage", &format!("--registry is required; {USAGE}")))?;
    let (command, arg) = match o.words.as_slice() {
        [c] if c == "validate" => ("validate", ""),
        [c, a] if c != "validate" => (c.as_str(), a.as_str()),
        _ => return Err(fail(2, "usage", USAGE)),
    };
    let reg = load_registry(registry)?;
    match command {
        "validate" => Ok((0, validate(&reg, &o.roots).to_json())),
        "resolve" => match resolve(&reg, &o.roots, arg) {
            Ok(r) => Ok((0, r.to_json(!o.no_text))),
            Err(e) => Ok((e.exit_code(), e.to_json())),
        },
        "backlinks" => {
            let slug = match Slug::parse(arg) {
                Ok(s) => s,
                Err(_) => return Ok((2, ResolveError::BadLink(arg.to_string()).to_json())),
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
        other => Err(fail(2, "usage", &format!("{other} is not a command; {USAGE}"))),
    }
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
