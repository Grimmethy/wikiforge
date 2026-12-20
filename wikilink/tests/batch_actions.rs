//! The Approve and Change actions (FF-11 step 4).

mod common;

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use common::Tmp;
use wikilink::batch_actions::{act, command_args, run_command, Action, Answer, BatchConfig, Refusal};

fn config(dir: &Path) -> BatchConfig {
    BatchConfig { program: dir.join("wikilink"), ledger: dir.join("ledger.tsv"), batches: dir.join("batches") }
}

fn words(args: &[OsString]) -> Vec<String> {
    args.iter().map(|a| a.to_string_lossy().into_owned()).collect()
}

fn answer(code: Option<i32>, stdout: &str, stderr: &str) -> Answer {
    Answer { code, stdout: stdout.to_string(), stderr: stderr.to_string() }
}

/// What `act` says when the command gives `given`.
fn said(given: Answer) -> Result<String, Refusal> {
    act(&config(Path::new("/c")), Action::Approve, "b1", |_, _| Ok(given))
}

#[test]
fn approve_runs_the_approve_command_with_the_configured_program_and_paths() {
    let seen = RefCell::new(Vec::new());
    let done = act(&config(Path::new("/c")), Action::Approve, "b1", |program, args| {
        seen.borrow_mut().push((program.to_path_buf(), words(args)));
        Ok(answer(Some(0), "{\"ok\":true}\n", ""))
    });
    assert_eq!(done, Ok("{\"ok\":true}".to_string()));
    let expected = ["approve", "--ledger", "/c/ledger.tsv", "--batches", "/c/batches", "--batch", "b1"].map(String::from).to_vec();
    assert_eq!(seen.into_inner(), vec![(PathBuf::from("/c/wikilink"), expected)]);
}

#[test]
fn change_passes_the_note_only_when_there_is_one() {
    let c = config(Path::new("/c"));
    let base = ["change", "--ledger", "/c/ledger.tsv", "--batches", "/c/batches", "--batch", "b1"].map(String::from).to_vec();
    assert_eq!(words(&command_args(&c, Action::Change { note: None }, "b1")), base);
    let mut with_note = base;
    with_note.extend(["--note", "keep the old title"].map(String::from));
    assert_eq!(words(&command_args(&c, Action::Change { note: Some("keep the old title") }, "b1")), with_note);
}

#[test]
fn a_refusal_is_the_commands_own_text() {
    let text = "{\"ok\":false,\"error\":\"batch-missing\",\"detail\":\"no batch b1\"}";
    assert_eq!(said(answer(Some(2), &format!("{text}\n"), "noise")), Err(Refusal(text.to_string())));
    assert_eq!(said(answer(Some(1), " \n", "disk full\n")), Err(Refusal("disk full".to_string())));
}

#[test]
fn a_silent_failure_or_a_signal_is_still_a_refusal_with_a_text() {
    assert_eq!(said(answer(Some(3), "", "")), Err(Refusal("the command ended with exit code 3 and said nothing".to_string())));
    assert_eq!(said(answer(None, "", "")), Err(Refusal("the command was ended by a signal and said nothing".to_string())));
    assert_eq!(said(answer(None, "{\"ok\":true}", "")), Err(Refusal("{\"ok\":true}".to_string())));
}

#[test]
fn a_command_that_cannot_be_run_is_a_refusal_naming_the_program() {
    let got = act(&config(Path::new("/c")), Action::Approve, "b1", |_, _| Err(io::Error::new(io::ErrorKind::NotFound, "not found")));
    assert_eq!(got, Err(Refusal("cannot run /c/wikilink: not found".to_string())));
}

#[test]
fn a_refused_batch_leaves_its_record_unchanged() {
    let t = Tmp::new();
    fs::create_dir_all(t.0.join("batches")).unwrap();
    let dir = t.0.clone();
    let record = dir.join("record.txt");
    let before = "folder: mem\nbatch: b1\nclean-count: 2\n";
    fs::write(&record, before).unwrap();
    let got = act(&config(&dir), Action::Approve, "b1", |_, _| Ok(answer(Some(2), "refused", "")));
    assert_eq!(got, Err(Refusal("refused".to_string())));
    assert_eq!(fs::read(&record).unwrap(), before.as_bytes());
    assert!(!dir.join("ledger.tsv").exists());
    assert_eq!(fs::read_dir(dir.join("batches")).unwrap().count(), 0);
}

/// The real command through the real runner, on a temporary folder.
#[test]
fn the_real_command_approves_a_logged_batch_and_refuses_an_unknown_one() {
    let t = Tmp::new();
    fs::create_dir_all(t.0.join("batches")).unwrap();
    let dir = t.0.clone();
    let c = BatchConfig { program: PathBuf::from(env!("CARGO_BIN_EXE_wikilink")), ..config(&dir) };
    let batch_text = "B\tb1\ttitle\n";
    fs::write(dir.join("batches").join("b1.batch"), batch_text).unwrap();
    let logged = "1\tproposed\tb1\ttitle\t\n";
    fs::write(&c.ledger, logged).unwrap();

    let refused = act(&c, Action::Approve, "b2", run_command).unwrap_err();
    assert!(refused.0.contains("\"ok\":false") && refused.0.contains("no batch b2"), "{refused}");
    assert_eq!(fs::read_to_string(&c.ledger).unwrap(), logged);

    let done = act(&c, Action::Approve, "b1", run_command).unwrap();
    assert!(done.contains("\"event\":\"approved\""), "{done}");
    let changed = act(&c, Action::Change { note: Some("shorter") }, "b1", run_command).unwrap();
    assert!(changed.contains("\"event\":\"changed\""), "{changed}");
    assert!(fs::read_to_string(&c.ledger).unwrap().contains("shorter"));
    assert_eq!(fs::read_to_string(dir.join("batches").join("b1.batch")).unwrap(), batch_text);
}
