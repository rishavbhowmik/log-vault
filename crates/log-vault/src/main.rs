//! Terminal setup and the event loop. All logic lives in the library.
//!
//! Three threads, connected by channels (the UI thread never waits on I/O):
//! - main: owns the state, handles events, draws
//! - input: reads keys and mouse from the terminal
//! - worker: runs database work, one effect at a time, in order

use std::io::stdout;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use color_eyre::eyre::{Result, eyre};
use log_vault::app::{App, Event};
use log_vault::backend::{Backend, Effect};
use log_vault::config::Config;
use log_vault::ui;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;

const TICK: Duration = Duration::from_millis(100);

fn main() -> Result<()> {
    color_eyre::install()?;
    let (config, warning) = Config::load();
    let path = if let Some(path) = std::env::args_os().nth(1) {
        PathBuf::from(path)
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
    let app = App::new(
        config,
        warning,
        today.clone(),
        path.to_string_lossy().into_owned(),
        exists,
    );

    let terminal = ratatui::init();
    execute!(stdout(), EnableMouseCapture)?;
    // On a panic, also give the mouse back before the message is printed.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(stdout(), DisableMouseCapture);
        hook(info);
    }));

    let result = run(terminal, app, today);

    let _ = execute!(stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

/// Creates the folder (and its parents) if missing. Only you can open it.
fn run(mut terminal: ratatui::DefaultTerminal, mut app: App, today: String) -> Result<()> {
    let (events_tx, events) = mpsc::channel::<Event>();
    let (effects, effects_rx) = mpsc::channel::<Effect>();

    let replies = events_tx.clone();
    let worker = thread::spawn(move || {
        let mut backend = Backend::new(today);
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
