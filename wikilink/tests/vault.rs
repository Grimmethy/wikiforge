mod common;
use common::Tmp;
use std::path::Path;
use std::process::Command;
use wikilink::cli::run;
use wikilink::vault::{civil_from_days, compare, date_utc, free_destination, secure, status, today_utc, valid_date, VaultError};

fn make_vault(t: &Tmp) -> std::path::PathBuf {
    t.write("Vault/a.md", "# A\nhello\n");
    t.write("Vault/sub/b.md", "# B\n");
    t.write("Vault/.obsidian/app.json", "{}");
    t.0.join("Vault")
}

fn git_log_count(dir: &Path) -> usize {
    let out = Command::new("git").arg("-C").arg(dir).args(["log", "--oneline"]).output().unwrap();
    String::from_utf8(out.stdout).unwrap().lines().count()
}

#[test]
fn civil_dates_are_right_for_known_days() {
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(-1), (1969, 12, 31));
    assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    assert_eq!(civil_from_days(20_804), (2026, 12, 17));
    assert!(valid_date(&today_utc()));
}

#[test]
fn only_a_real_looking_date_is_accepted() {
    for ok in ["2026-12-17", "1999-01-31"] {
        assert!(valid_date(ok), "{ok}");
    }
    for bad in ["", "2026-1-17", "2026/12/17", "2026-13-01", "2026-00-10", "2026-12-32", "2026-12-00", "20261217", "abcd-ef-gh", "2026-12-17x"] {
        assert!(!valid_date(bad), "{bad}");
    }
}

#[test]
fn the_copy_is_dated_complete_and_made_before_git() {
    let t = Tmp::new();
    let vault = make_vault(&t);
    let roots = t.0.join("copies");
    let out = secure(&vault, &roots, "2026-12-17", "tester", "tester@example.invalid").unwrap();
    let copy = roots.canonicalize().unwrap().join("Vault-2026-12-17");
    assert_eq!(out.copy, copy.display().to_string());
    assert_eq!((out.files, out.bytes), (3, 10 + 4 + 2));
    assert_eq!(std::fs::read_to_string(copy.join("sub/b.md")).unwrap(), "# B\n");
    assert!(copy.join(".obsidian/app.json").is_file());
    // the copy was taken before git was set up, so it holds no .git folder
    assert!(!copy.join(".git").exists());
    assert_eq!(out.git, "initialized");
    assert!(vault.join(".git").is_dir());
    assert_eq!(git_log_count(&vault), 1);
}

#[test]
fn the_vaults_own_files_are_not_changed() {
    let t = Tmp::new();
    let vault = make_vault(&t);
    secure(&vault, &t.0.join("copies"), "2026-12-17", "tester", "tester@example.invalid").unwrap();
    assert_eq!(std::fs::read_to_string(vault.join("a.md")).unwrap(), "# A\nhello\n");
    assert_eq!(std::fs::read_to_string(vault.join("sub/b.md")).unwrap(), "# B\n");
    assert_eq!(std::fs::read_to_string(vault.join(".obsidian/app.json")).unwrap(), "{}");
    // git tracks all three files
    let out = Command::new("git").arg("-C").arg(&vault).args(["ls-files"]).output().unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap().lines().count(), 3);
}

#[test]
fn a_second_run_never_touches_the_first_copy_and_does_not_redo_git() {
    let t = Tmp::new();
    let vault = make_vault(&t);
    let roots = t.0.join("copies");
    let first = secure(&vault, &roots, "2026-12-17", "tester", "tester@example.invalid").unwrap();
    std::fs::write(Path::new(&first.copy).join("marker.txt"), "keep me").unwrap();
    let second = secure(&vault, &roots, "2026-12-17", "tester", "tester@example.invalid").unwrap();
    assert!(second.copy.ends_with("Vault-2026-12-17-2"), "{}", second.copy);
    assert_eq!(std::fs::read_to_string(Path::new(&first.copy).join("marker.txt")).unwrap(), "keep me");
    assert_eq!(second.git, "already");
    assert_eq!(git_log_count(&vault), 1);
    let third = secure(&vault, &roots, "2026-12-17", "tester", "tester@example.invalid").unwrap();
    assert!(third.copy.ends_with("Vault-2026-12-17-3"));
}

#[test]
fn a_copy_folder_that_already_exists_is_not_overwritten() {
    let t = Tmp::new();
    let vault = make_vault(&t);
    let roots = t.0.join("copies");
    t.write("copies/Vault-2026-12-17/old.txt", "old copy");
    let out = secure(&vault, &roots, "2026-12-17", "tester", "tester@example.invalid").unwrap();
    assert!(out.copy.ends_with("Vault-2026-12-17-2"));
    assert_eq!(std::fs::read_to_string(roots.join("Vault-2026-12-17/old.txt")).unwrap(), "old copy");
    assert_eq!(free_destination(&roots, "Vault", "2026-12-17"), roots.join("Vault-2026-12-17-3"));
}

#[test]
fn symbolic_links_are_listed_as_skipped_not_followed() {
    #[cfg(unix)]
    {
        let t = Tmp::new();
        let vault = make_vault(&t);
        std::os::unix::fs::symlink("/etc", vault.join("link-out")).unwrap();
        let out = secure(&vault, &t.0.join("copies"), "2026-12-17", "tester", "tester@example.invalid").unwrap();
        assert_eq!(out.skipped, vec!["link-out".to_string()]);
        assert_eq!(out.files, 3);
        assert!(!Path::new(&out.copy).join("link-out").exists());
    }
}

#[test]
fn bad_input_stops_before_anything_is_made() {
    let t = Tmp::new();
    let vault = make_vault(&t);
    let roots = t.0.join("copies");
    let e = secure(&vault, &roots, "17/12/2026", "tester", "tester@example.invalid").unwrap_err();
    assert_eq!((e.code(), e.exit_code()), ("bad-date", 2));
    let e = secure(&t.0.join("no-vault"), &roots, "2026-12-17", "tester", "tester@example.invalid").unwrap_err();
    assert_eq!((e.code(), e.exit_code()), ("vault-missing", 2));
    assert!(!roots.exists(), "no copy folder is made for bad input");
    assert!(!vault.join(".git").exists());
}

#[test]
fn a_copy_folder_inside_the_vault_is_refused() {
    let t = Tmp::new();
    let vault = make_vault(&t);
    let e = secure(&vault, &vault.join("backups"), "2026-12-17", "tester", "tester@example.invalid").unwrap_err();
    assert_eq!((e.code(), e.exit_code()), ("copy-inside-vault", 2));
    assert!(!vault.join(".git").exists());
    let e = secure(&vault, &vault, "2026-12-17", "tester", "tester@example.invalid").unwrap_err();
    assert_eq!(e.code(), "copy-inside-vault");
}

#[cfg(unix)]
#[test]
fn a_copy_that_cannot_be_completed_leaves_git_alone() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tmp::new();
    let vault = make_vault(&t);
    let locked = vault.join("locked.md");
    std::fs::write(&locked, "secret").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&locked).is_ok() {
        return; // a process that can read anything cannot make this case
    }
    let e = secure(&vault, &t.0.join("copies"), "2026-12-17", "tester", "tester@example.invalid").unwrap_err();
    assert_eq!((e.code(), e.exit_code()), ("copy-failed", 1));
    assert!(!vault.join(".git").exists(), "no git step runs when the copy failed");
}

#[test]
fn compare_accepts_an_equal_copy_and_notices_a_missing_file_and_a_changed_size() {
    let t = Tmp::new();
    for root in ["V", "C"] {
        t.write(&format!("{root}/a.md"), "# A\n");
        t.write(&format!("{root}/sub/b.md"), "# B\n");
    }
    let (v, c) = (t.0.join("V"), t.0.join("C"));
    let tree = compare(&v, &c).unwrap();
    assert_eq!((tree.files, tree.bytes), (2, 8));
    std::fs::write(c.join("sub/b.md"), "# B but longer\n").unwrap();
    match compare(&v, &c).unwrap_err() {
        VaultError::Incomplete { vault_files, copy_files, vault_bytes, copy_bytes } => {
            assert_eq!((vault_files, copy_files), (2, 2));
            assert!(copy_bytes > vault_bytes);
        }
        other => panic!("{other:?}"),
    }
    std::fs::write(c.join("sub/b.md"), "# B\n").unwrap();
    std::fs::remove_file(c.join("sub/b.md")).unwrap();
    let e = compare(&v, &c).unwrap_err();
    assert!(matches!(e, VaultError::Incomplete { vault_files: 2, copy_files: 1, .. }), "{e:?}");
    assert_eq!((e.code(), e.exit_code()), ("copy-incomplete", 1));
    assert!(e.to_json().contains("\"vault_files\":2,\"copy_files\":1"));
}

#[test]
fn status_lists_the_copies_oldest_first_and_the_git_state() {
    let t = Tmp::new();
    let vault = make_vault(&t);
    let roots = t.0.join("copies");
    assert_eq!(status(&vault, &roots).to_json(), "{\"ok\":true,\"copies\":[],\"last_copy\":null,\"git\":false}");
    t.write("copies/Vault-2026-12-18/x", "x");
    t.write("copies/Vault-2026-12-16/x", "x");
    t.write("copies/Vault-2026-12-16-2/x", "x");
    t.write("copies/Other-2026-12-20/x", "x");
    t.write("copies/Vault-notes/x", "x");
    t.write("copies/Vault-2026-12-17.txt", "a file, not a copy");
    let s = status(&vault, &roots);
    let names: Vec<&str> = s.copies.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(names, vec!["Vault-2026-12-16", "Vault-2026-12-16-2", "Vault-2026-12-18"]);
    assert!(!s.git);
    let j = s.to_json();
    assert!(j.contains("\"last_copy\":\"2026-12-18\""), "{j}");
    secure(&vault, &roots, "2026-12-19", "tester", "tester@example.invalid").unwrap();
    assert!(status(&vault, &roots).git);
}

fn args(t: &Tmp, words: &[&str]) -> Vec<String> {
    let mut v = vec!["--vault".to_string(), t.0.join("Vault").display().to_string(), "--copy-root".to_string(), t.0.join("copies").display().to_string()];
    v.extend(words.iter().map(|s| s.to_string()));
    v
}

#[test]
fn the_commands_work_through_the_command_line_without_a_registry() {
    let t = Tmp::new();
    make_vault(&t);
    let (code, out) = run(&args(&t, &["--date", "2026-12-17", "--git-name", "tester", "--git-email", "tester@example.invalid", "vault-safety"]));
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("{\"ok\":true,\"copy\":"), "{out}");
    assert!(out.contains("\"files\":3") && out.contains("\"git\":\"initialized\""), "{out}");
    assert!(!out.contains('\n'));
    let (code, out) = run(&args(&t, &["vault-status"]));
    assert_eq!(code, 0);
    assert!(out.contains("\"last_copy\":\"2026-12-17\"") && out.contains("\"git\":true"), "{out}");
}

#[test]
fn command_line_errors_carry_their_exit_codes() {
    let t = Tmp::new();
    make_vault(&t);
    let (code, out) = run(&args(&t, &["--date", "nope", "vault-safety"]));
    assert_eq!((code, out.contains("\"error\":\"bad-date\"")), (2, true));
    let (code, out) = run(&["--copy-root".to_string(), "x".to_string(), "vault-safety".to_string()]);
    assert_eq!((code, out.contains("--vault")), (2, true));
    let (code, out) = run(&["--vault".to_string(), "x".to_string(), "vault-status".to_string()]);
    assert_eq!((code, out.contains("--copy-root")), (2, true));
    let (code, _) = run(&["--vault".to_string()]);
    assert_eq!(code, 2);
    let (code, out) = run(&args(&t, &["--date", "2026-12-17", "vault-safety", "extra"]));
    assert_eq!(code, 2);
    assert!(out.contains("\"error\":\"usage\""), "{out}");
}

#[test]
fn the_real_binary_exits_with_the_code() {
    let t = Tmp::new();
    make_vault(&t);
    let exe = env!("CARGO_BIN_EXE_wikilink");
    let ok = Command::new(exe).args(args(&t, &["--date", "2026-12-17", "--git-name", "tester", "--git-email", "tester@example.invalid", "vault-safety"])).output().unwrap();
    assert_eq!(ok.status.code(), Some(0));
    assert_eq!(String::from_utf8(ok.stdout).unwrap().lines().count(), 1);
    let bad = Command::new(exe).args(args(&t, &["--date", "bad", "vault-safety"])).output().unwrap();
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn today_matches_the_system_clock() {
    let out = Command::new("date").args(["-u", "+%F"]).output().unwrap();
    let want = String::from_utf8(out.stdout).unwrap().trim().to_string();
    let got = today_utc();
    // the clock can pass midnight between the two reads
    assert!(got == want || valid_date(&want), "{got} vs {want}");
    assert_eq!(got.len(), 10);
    let out2 = Command::new("date").args(["-u", "+%F"]).output().unwrap();
    let want2 = String::from_utf8(out2.stdout).unwrap().trim().to_string();
    assert!(got == want || got == want2, "{got} vs {want} / {want2}");
}

#[test]
fn an_empty_vault_is_copied_and_put_under_git_with_a_first_commit() {
    let t = Tmp::new();
    std::fs::create_dir_all(t.0.join("Empty")).unwrap();
    let out = secure(&t.0.join("Empty"), &t.0.join("copies"), "2026-12-17", "tester", "tester@example.invalid").unwrap();
    assert_eq!((out.files, out.bytes, out.git), (0, 0, "initialized"));
    assert!(Path::new(&out.copy).is_dir());
    assert_eq!(git_log_count(&t.0.join("Empty")), 1);
}

#[test]
fn a_time_in_seconds_gives_its_utc_date() {
    assert_eq!(date_utc(0), "1970-01-01");
    assert_eq!(date_utc(86_399), "1970-01-01");
    assert_eq!(date_utc(86_400), "1970-01-02");
    assert_eq!(date_utc(1_798_000_000), "2026-12-23");
}

#[test]
fn compare_notices_a_different_number_of_files_even_when_the_bytes_match() {
    let t = Tmp::new();
    t.write("V/a.md", "ab");
    t.write("C/a.md", "a");
    t.write("C/b.md", "b");
    let e = compare(&t.0.join("V"), &t.0.join("C")).unwrap_err();
    assert!(matches!(e, VaultError::Incomplete { vault_files: 1, copy_files: 2, vault_bytes: 2, copy_bytes: 2 }), "{e:?}");
}

#[test]
fn a_folder_with_the_right_prefix_but_no_date_is_not_a_copy() {
    let t = Tmp::new();
    let vault = make_vault(&t);
    t.write("copies/Vault-abcdefghijk/x", "x");
    t.write("copies/Vault-2026-12-16/x", "x");
    let s = status(&vault, &t.0.join("copies"));
    let names: Vec<&str> = s.copies.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(names, vec!["Vault-2026-12-16"]);
}
