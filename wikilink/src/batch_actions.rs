//! The actions behind the card's Approve and Change buttons (wikiforge FF-11, step 4 of 4).
//!
//! It runs the existing `wikilink approve` and `wikilink change` commands, by the program and paths given in
//! [`BatchConfig`]. It opens no file itself: the command checks the batch and records the answer. A command that does not
//! end with exit code 0 is a refusal, and its text is handed back to the caller.

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where the command and its files are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchConfig {
    /// The `wikilink` program to run.
    pub program: PathBuf,
    pub ledger: PathBuf,
    /// The folder that holds the batch files.
    pub batches: PathBuf,
}

/// Which button was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action<'a> {
    Approve,
    Change { note: Option<&'a str> },
}

/// What a command run gave back. `code` is `None` when the command was ended by a signal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Why the action was not taken, in the command's own words when it said any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal(pub String);

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for Refusal {}

/// The words after the program name for this action on this batch.
pub fn command_args(config: &BatchConfig, action: Action, batch_id: &str) -> Vec<OsString> {
    let (word, note) = match action {
        Action::Approve => ("approve", None),
        Action::Change { note } => ("change", note),
    };
    let mut args: Vec<OsString> = vec![
        word.into(),
        "--ledger".into(),
        config.ledger.clone().into(),
        "--batches".into(),
        config.batches.clone().into(),
        "--batch".into(),
        batch_id.into(),
    ];
    if let Some(note) = note {
        args.push("--note".into());
        args.push(note.into());
    }
    args
}

/// Runs `program` with `args`, with no shell in between.
pub fn run_command(program: &Path, args: &[OsString]) -> io::Result<Answer> {
    let out = Command::new(program).args(args).output()?;
    Ok(Answer {
        code: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// Takes the action with `run` (normally [`run_command`]). `Ok` is the command's answer line.
pub fn act(
    config: &BatchConfig,
    action: Action,
    batch_id: &str,
    run: impl FnOnce(&Path, &[OsString]) -> io::Result<Answer>,
) -> Result<String, Refusal> {
    let answer = run(&config.program, &command_args(config, action, batch_id))
        .map_err(|e| Refusal(format!("cannot run {}: {e}", config.program.display())))?;
    if answer.code == Some(0) {
        return Ok(answer.stdout.trim().to_string());
    }
    let said = [&answer.stdout, &answer.stderr].into_iter().map(|t| t.trim()).find(|t| !t.is_empty());
    Err(Refusal(match (said, answer.code) {
        (Some(text), _) => text.to_string(),
        (None, Some(code)) => format!("the command ended with exit code {code} and said nothing"),
        (None, None) => "the command was ended by a signal and said nothing".to_string(),
    }))
}
