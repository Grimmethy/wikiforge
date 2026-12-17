//! Vault safety: a dated copy of the vault folder, checked, and only then the vault under git. Nothing is deleted
//! or overwritten: a copy that already exists is never touched (the next free name is used), and the vault's own
//! files are only added to git, never changed. If the copy cannot be completed nothing else runs, so no rewrite of
//! links can start on a vault without a copy.

use crate::resolver::json_str;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Days since 1970-01-01 as (year, month, day), proleptic Gregorian.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Today's date in UTC as `YYYY-MM-DD`.
pub fn today_utc() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    date_utc(secs)
}

/// The date, as `YYYY-MM-DD`, of a time given in seconds since 1970-01-01 UTC.
pub fn date_utc(secs: u64) -> String {
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `YYYY-MM-DD` with a month 01-12 and a day 01-31.
pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| s[r].chars().all(|c| c.is_ascii_digit());
    if !(digits(0..4) && digits(5..7) && digits(8..10)) {
        return false;
    }
    let month: u32 = s[5..7].parse().unwrap_or(0);
    let day: u32 = s[8..10].parse().unwrap_or(0);
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

/// Why vault safety stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultError {
    BadDate(String),
    VaultMissing(String),
    /// The copy folder is the vault or inside it, so a copy would copy itself.
    CopyInsideVault(String),
    /// A file or folder could not be copied.
    CopyFailed { path: String, detail: String },
    /// The copy has a different number of files or bytes than the vault.
    Incomplete { vault_files: usize, copy_files: usize, vault_bytes: u64, copy_bytes: u64 },
    /// A git step failed; the copy is complete and kept.
    GitFailed { step: String, detail: String },
}

impl VaultError {
    pub fn code(&self) -> &'static str {
        match self {
            VaultError::BadDate(_) => "bad-date",
            VaultError::VaultMissing(_) => "vault-missing",
            VaultError::CopyInsideVault(_) => "copy-inside-vault",
            VaultError::CopyFailed { .. } => "copy-failed",
            VaultError::Incomplete { .. } => "copy-incomplete",
            VaultError::GitFailed { .. } => "git-failed",
        }
    }

    /// 2 for what the caller must fix (date, folders), 1 for a copy or git step that did not finish.
    pub fn exit_code(&self) -> i32 {
        match self {
            VaultError::BadDate(_) | VaultError::VaultMissing(_) | VaultError::CopyInsideVault(_) => 2,
            _ => 1,
        }
    }

    pub fn to_json(&self) -> String {
        let detail = match self {
            VaultError::BadDate(d) => format!("\"date\":{}", json_str(d)),
            VaultError::VaultMissing(p) | VaultError::CopyInsideVault(p) => format!("\"path\":{}", json_str(p)),
            VaultError::CopyFailed { path, detail } => format!("\"path\":{},\"detail\":{}", json_str(path), json_str(detail)),
            VaultError::Incomplete { vault_files, copy_files, vault_bytes, copy_bytes } => {
                format!("\"vault_files\":{vault_files},\"copy_files\":{copy_files},\"vault_bytes\":{vault_bytes},\"copy_bytes\":{copy_bytes}")
            }
            VaultError::GitFailed { step, detail } => format!("\"step\":{},\"detail\":{}", json_str(step), json_str(detail)),
        };
        format!("{{\"ok\":false,\"error\":{},{}}}", json_str(self.code()), detail)
    }
}

/// How many files and bytes a folder holds, and the symbolic links and other entries that are not counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    pub files: usize,
    pub bytes: u64,
    pub skipped: Vec<String>,
}

fn io_failed(path: &Path, e: io::Error) -> VaultError {
    VaultError::CopyFailed { path: path.display().to_string(), detail: e.to_string() }
}

/// Counts the regular files below `dir` (dot folders included); symbolic links are listed as skipped, never followed.
pub fn measure(dir: &Path) -> Result<Tree, VaultError> {
    let mut tree = Tree::default();
    measure_into(dir, dir, &mut tree)?;
    tree.skipped.sort();
    Ok(tree)
}

fn measure_into(root: &Path, dir: &Path, tree: &mut Tree) -> Result<(), VaultError> {
    for entry in fs::read_dir(dir).map_err(|e| io_failed(dir, e))? {
        let entry = entry.map_err(|e| io_failed(dir, e))?;
        let ft = entry.file_type().map_err(|e| io_failed(&entry.path(), e))?;
        if ft.is_dir() {
            measure_into(root, &entry.path(), tree)?;
        } else if ft.is_file() {
            tree.files += 1;
            tree.bytes += entry.metadata().map_err(|e| io_failed(&entry.path(), e))?.len();
        } else {
            let rel = entry.path().strip_prefix(root).map(|p| p.display().to_string()).unwrap_or_default();
            tree.skipped.push(rel);
        }
    }
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<(), VaultError> {
    fs::create_dir_all(dst).map_err(|e| io_failed(dst, e))?;
    for entry in fs::read_dir(src).map_err(|e| io_failed(src, e))? {
        let entry = entry.map_err(|e| io_failed(src, e))?;
        let ft = entry.file_type().map_err(|e| io_failed(&entry.path(), e))?;
        let target = dst.join(entry.file_name());
        if ft.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if ft.is_file() {
            fs::copy(entry.path(), &target).map_err(|e| io_failed(&entry.path(), e))?;
        }
    }
    Ok(())
}

/// The copy has the same number of files and the same bytes as the vault.
pub fn compare(vault: &Path, copy: &Path) -> Result<Tree, VaultError> {
    let v = measure(vault)?;
    let c = measure(copy)?;
    if v.files != c.files || v.bytes != c.bytes {
        return Err(VaultError::Incomplete { vault_files: v.files, copy_files: c.files, vault_bytes: v.bytes, copy_bytes: c.bytes });
    }
    Ok(v)
}

fn vault_name(vault: &Path) -> String {
    vault.file_name().and_then(|n| n.to_str()).unwrap_or("vault").to_string()
}

/// `<copy_root>/<vault name>-<date>`, or `-2`, `-3` ... when that name is taken: an existing copy is never reused or touched.
pub fn free_destination(copy_root: &Path, name: &str, date: &str) -> PathBuf {
    let first = copy_root.join(format!("{name}-{date}"));
    if !first.exists() {
        return first;
    }
    let mut n = 2;
    loop {
        let next = copy_root.join(format!("{name}-{date}-{n}"));
        if !next.exists() {
            return next;
        }
        n += 1;
    }
}

/// What happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub copy: String,
    pub files: usize,
    pub bytes: u64,
    pub skipped: Vec<String>,
    /// `initialized` (git was set up and the first commit made) or `already` (the vault already had a .git folder).
    pub git: &'static str,
}

impl Outcome {
    pub fn to_json(&self) -> String {
        let skipped = self.skipped.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(",");
        format!(
            "{{\"ok\":true,\"copy\":{},\"files\":{},\"bytes\":{},\"skipped\":[{}],\"git\":{}}}",
            json_str(&self.copy),
            self.files,
            self.bytes,
            skipped,
            json_str(self.git)
        )
    }
}

fn git(vault: &Path, step: &str, args: &[&str]) -> Result<(), VaultError> {
    let out = Command::new("git")
        .arg("-C")
        .arg(vault)
        .args(args)
        .output()
        .map_err(|e| VaultError::GitFailed { step: step.to_string(), detail: e.to_string() })?;
    if out.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(VaultError::GitFailed { step: step.to_string(), detail })
    }
}

/// Makes the dated copy, checks it, and only then puts the vault under git (first commit of everything in it).
/// The vault's files are not changed; a vault that already has a `.git` folder is left as it is.
pub fn secure(vault: &Path, copy_root: &Path, date: &str, git_name: &str, git_email: &str) -> Result<Outcome, VaultError> {
    if !valid_date(date) {
        return Err(VaultError::BadDate(date.to_string()));
    }
    if !vault.is_dir() {
        return Err(VaultError::VaultMissing(vault.display().to_string()));
    }
    fs::create_dir_all(copy_root).map_err(|e| io_failed(copy_root, e))?;
    let vault_real = fs::canonicalize(vault).map_err(|e| io_failed(vault, e))?;
    let root_real = fs::canonicalize(copy_root).map_err(|e| io_failed(copy_root, e))?;
    if root_real.starts_with(&vault_real) {
        return Err(VaultError::CopyInsideVault(copy_root.display().to_string()));
    }
    let dest = free_destination(&root_real, &vault_name(&vault_real), date);
    copy_tree(&vault_real, &dest)?;
    let tree = compare(&vault_real, &dest)?;
    let git_state = if vault_real.join(".git").exists() {
        "already"
    } else {
        git(&vault_real, "init", &["-c", "init.defaultBranch=main", "init", "-q"])?;
        git(&vault_real, "add", &["add", "-A"])?;
        let name = format!("user.name={git_name}");
        let email = format!("user.email={git_email}");
        let message = format!("Vault under version control: first commit after the dated copy {}", dest.display());
        git(&vault_real, "commit", &["-c", &name, "-c", &email, "commit", "-q", "--allow-empty", "-m", &message])?;
        "initialized"
    };
    Ok(Outcome { copy: dest.display().to_string(), files: tree.files, bytes: tree.bytes, skipped: tree.skipped, git: git_state })
}

/// The copies that exist and whether the vault is under git, for a status card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// (folder name, date) of each copy, oldest first.
    pub copies: Vec<(String, String)>,
    pub git: bool,
}

pub fn status(vault: &Path, copy_root: &Path) -> Status {
    let name = vault_name(&fs::canonicalize(vault).unwrap_or_else(|_| vault.to_path_buf()));
    let prefix = format!("{name}-");
    let mut copies = Vec::new();
    if let Ok(entries) = fs::read_dir(copy_root) {
        for entry in entries.flatten() {
            let folder = entry.file_name().to_string_lossy().to_string();
            if let Some(rest) = folder.strip_prefix(&prefix) {
                if rest.len() >= 10 && rest.is_char_boundary(10) && valid_date(&rest[..10]) && entry.path().is_dir() {
                    copies.push((folder.clone(), rest[..10].to_string()));
                }
            }
        }
    }
    copies.sort_by(|a, b| (&a.1, &a.0).cmp(&(&b.1, &b.0)));
    Status { copies, git: vault.join(".git").exists() }
}

impl Status {
    pub fn to_json(&self) -> String {
        let list = self
            .copies
            .iter()
            .map(|(folder, date)| format!("{{\"folder\":{},\"date\":{}}}", json_str(folder), json_str(date)))
            .collect::<Vec<_>>()
            .join(",");
        let last = match self.copies.last() {
            Some((_, d)) => json_str(d),
            None => "null".to_string(),
        };
        format!("{{\"ok\":true,\"copies\":[{}],\"last_copy\":{},\"git\":{}}}", list, last, self.git)
    }
}
