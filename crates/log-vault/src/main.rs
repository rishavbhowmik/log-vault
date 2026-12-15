//! Terminal setup and the event loop. All logic lives in the library.
//!
//! Three threads, connected by channels (the UI thread never waits on I/O):
//! - main: owns the state, handles events, draws
//! - input: reads keys and mouse from the terminal
//! - worker: runs database work, one effect at a time, in order

use std::ffi::OsString;
use std::io::stdout;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use color_eyre::eyre::{Result, eyre};
use log_vault::app::{App, Event};
use log_vault::backend::{Backend, Effect, read_export};
use log_vault::config::{Config, KeyBind};
use log_vault::ui;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::supports_keyboard_enhancement;

const TICK: Duration = Duration::from_millis(100);

fn main() -> Result<()> {
    color_eyre::install()?;
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--keys")
    {
        return show_keys();
    }
    let (config, warning) = Config::load();
    let Some((import, database)) = arguments(std::env::args_os().skip(1)) else {
        eprintln!("Usage: log-vault [--import <file.edn>] [<database>]\n       log-vault --keys");
        std::process::exit(2);
    };
    // Don't ask for the password if the file can't be read anyway.
    if let Some(Err(problem)) = import.as_deref().map(read_export) {
        eprintln!("{problem}");
        std::process::exit(1);
    }
    let path = if let Some(path) = database {
        path
    } else {
        let path = Config::default_database()
            .ok_or_else(|| eyre!("can't find your home folder (HOME is not set)"))?;
        if let Some(folder) = path.parent() {
            Config::create_private_folder(folder)
                .map_err(|e| eyre!("can't create {}: {e}", folder.display()))?;
        }
        path
    };
    let exists = path.exists();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut app = App::new(
        config,
        warning,
        today.clone(),
        path.to_string_lossy().into_owned(),
        exists,
    );
    app.import = import;

    let terminal = ratatui::init();
    let ready = execute!(stdout(), EnableMouseCapture, EnableBracketedPaste);
    // Ask the terminal to tell Shift+Enter from Enter, where it can.
    let enhanced = supports_keyboard_enhancement().unwrap_or(false);
    if enhanced {
        let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES;
        let _ = execute!(stdout(), PushKeyboardEnhancementFlags(flags));
    }
    let give_back = move || {
        if enhanced {
            let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
        }
        let _ = execute!(stdout(), DisableBracketedPaste, DisableMouseCapture);
    };
    // On a panic, also give the terminal back before the message is printed.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        give_back();
        hook(info);
    }));

    // Whatever fails, the terminal is given back below.
    let result = ready
        .map_err(Into::into)
        .and_then(|()| run(terminal, app, today));

    give_back();
    ratatui::restore();
    result
}

/// The export file to import and the database file, as given on the command
/// line. `None` if the arguments make no sense.
/// `--keys`: shows what the terminal sends for each key, to find out
/// whether a key (Cmd+Z, Shift+Enter) can reach the app at all. Opens no
/// database.
fn show_keys() -> Result<()> {
    use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};
    enable_raw_mode()?;
    let enhanced = supports_keyboard_enhancement().unwrap_or(false);
    if enhanced {
        let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES;
        let _ = execute!(stdout(), PushKeyboardEnhancementFlags(flags));
    }
    let answer = if enhanced { "yes" } else { "no" };
    print!("Extended key reports: {answer}\r\n");
    print!("Press keys to see what arrives. q quits.\r\n\r\n");
    let shown = loop {
        match event::read() {
            Ok(event::Event::Key(key)) => {
                let bind = KeyBind::pressed(key).map(KeyBind::label);
                print!(
                    "{:?} + {:?}   as a key to set: {bind:?}\r\n",
                    key.modifiers, key.code
                );
                if key.code == event::KeyCode::Char('q') && key.modifiers.is_empty() {
                    break Ok(());
                }
            }
            Ok(_) => {}
            Err(error) => break Err(error),
        }
    };
    if enhanced {
        let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
    }
    disable_raw_mode()?;
    Ok(shown?)
}

fn arguments(
    mut args: impl Iterator<Item = OsString>,
) -> Option<(Option<String>, Option<PathBuf>)> {
    let (mut import, mut database) = (None, None);
    while let Some(arg) = args.next() {
        if arg == "--import" && import.is_none() {
            import = Some(args.next()?.to_string_lossy().into_owned());
        } else if database.is_none() && !arg.to_string_lossy().starts_with('-') {
            database = Some(PathBuf::from(arg));
        } else {
            return None;
        }
    }
    Some((import, database))
}

fn run(mut terminal: ratatui::DefaultTerminal, mut app: App, today: String) -> Result<()> {
    let (events_tx, events) = mpsc::channel::<Event>();
    let (effects, effects_rx) = mpsc::channel::<Effect>();

    let replies = events_tx.clone();
    let worker = thread::spawn(move || {
        let mut backend = Backend::new(today);
        backend.config_path = Config::path();
        for effect in effects_rx {
            if replies.send(Event::Reply(backend.handle(effect))).is_err() {
                break;
            }
        }
    });
    thread::spawn(move || {
        while let Ok(input) = event::read() {
            let event = match input {
                event::Event::Key(key) => Event::Key(key),
                event::Event::Mouse(mouse) => Event::Mouse(mouse),
                event::Event::Paste(text) => Event::Paste(text),
                event::Event::Resize(width, height) => Event::Resize(width, height),
                _ => continue,
            };
            if events_tx.send(event).is_err() {
                break;
            }
        }
    });

    let size = terminal.size()?;
    app.update(Event::Resize(size.width, size.height));
    let mut next_tick = Instant::now() + TICK;
    while !app.quit {
        terminal.draw(|frame| ui::render(&app, frame))?;

        // Wait for the next event (at most until the next tick), then also
        // take whatever else is queued, so a burst (e.g. a paste) is drawn once.
        let mut pending = Vec::new();
        match events.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
            Ok(event) => pending.push(event),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(eyre!("the input thread stopped")),
        }
        pending.extend(events.try_iter());
        if Instant::now() >= next_tick {
            next_tick = Instant::now() + TICK;
            pending.push(Event::Tick);
        }
        for event in pending {
            for effect in app.update(event) {
                effects
                    .send(effect)
                    .map_err(|_| eyre!("the background worker stopped"))?;
            }
        }
        if worker.is_finished() {
            return Err(eyre!("the background worker stopped"));
        }
    }
    Ok(())
}
