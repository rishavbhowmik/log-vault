//! All work the app hands to the worker thread, and what of it the backend
//! doesn't do: the browser, the system's clipboard and the config file.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

use crate::app::Event;
use crate::backend::{Backend, Effect};
use crate::config::{Change, Config};

/// One thing for the worker to do.
pub enum Work {
    /// The backend does it, and answers with a reply.
    App(Effect),
    /// Open a web address in the browser.
    OpenWeb { address: String },
    /// Copy a web address to the system's clipboard.
    CopyWeb { address: String },
    /// Write one changed setting into the config file.
    SetConfig(Change),
}

impl Work {
    /// What the spinner says while this runs.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::App(effect) => effect.label(),
            // Too quick to announce.
            Self::OpenWeb { .. } | Self::CopyWeb { .. } | Self::SetConfig(_) => "",
        }
    }
}

/// Does one piece of work, and gives the event that tells the app about it.
/// `config_path` is the config file the options screen writes to.
pub fn run(work: Work, backend: &mut Backend, config_path: Option<&Path>) -> Event {
    Event::Did(match work {
        Work::App(effect) => return Event::Reply(backend.handle(effect)),
        Work::OpenWeb { address } => open_web(&address)
            .err()
            .map(|problem| format!("Can't open the browser: {problem}")),
        Work::CopyWeb { address } => Some(match copy_web(&address) {
            Ok(()) => "Copied the address".to_string(),
            Err(problem) => format!("Can't copy the address: {problem}"),
        }),
        Work::SetConfig(change) => {
            let written = match config_path {
                Some(path) => Config::write(path, &change),
                None => Err("Can't find where config.toml goes".into()),
            };
            let updated = |()| "config.toml updated".to_string();
            Some(written.map_or_else(|problem| problem, updated))
        }
    })
}

/// Opens a web address in the browser, with the system's own command. Only
/// the address leaves the app. It is passed as it is, not through a shell.
///
/// # Errors
/// If the command can't be started.
pub fn open_web(address: &str) -> std::io::Result<()> {
    let command = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut running = Command::new(command)
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // It may run for as long as the browser does.
    std::thread::spawn(move || running.wait());
    Ok(())
}

/// Copies a web address to the system's clipboard, with the system's own
/// command. The address goes in through its input, so that it is not in the
/// list of running programs.
///
/// # Errors
/// If no command could do it: what the last one said.
pub fn copy_web(address: &str) -> Result<(), String> {
    // On Linux it depends on the desktop which of the two works.
    let commands: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else {
        &[("wl-copy", &[]), ("xclip", &["-selection", "clipboard"])]
    };
    let mut problem = String::new();
    for (command, arguments) in commands {
        match give(command, arguments, address) {
            Ok(status) if status.success() => return Ok(()),
            Ok(status) => problem = format!("{command} failed ({status})"),
            // Says more than a command that isn't there, if one was.
            Err(_) if !problem.is_empty() => {}
            Err(error) => problem = format!("{command}: {error}"),
        }
    }
    Err(problem)
}

/// Runs a command with `text` as its input, and waits for it.
fn give(command: &str, arguments: &[&str], text: &str) -> std::io::Result<ExitStatus> {
    let mut running = Command::new(command)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Dropped after writing: that ends the input.
    let written = running
        .stdin
        .take()
        .map_or(Ok(()), |mut input| input.write_all(text.as_bytes()));
    let status = running.wait()?;
    // A command that ended without reading says why with its status.
    if status.success() {
        written?;
    }
    Ok(status)
}
