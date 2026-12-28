//! The whole UI as plain state. `update` is the only way it changes.

use std::collections::VecDeque;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;

use crate::backend::{Effect, IMPORTING, Reply, graph_name};
use crate::bar::notice;
use crate::config::Config;
use crate::desktop::Work;
use crate::editor::{Editor, Memory, Mode};
use crate::input::LineInput;
use crate::options::{Options, Outcome};
use zeroize::Zeroize;

pub const MIN_PASSWORD_CHARS: usize = 8;
/// Screen row of the database file line, and of the first form field.
/// Shared by drawing and mouse clicks.
pub const FORM_PATH_ROW: u16 = 4;
pub const FORM_FIRST_ROW: u16 = 6;

#[allow(
    clippy::large_enum_variant,
    reason = "only the keys pressed while a page loads are kept, and they are few"
)]
pub enum Event {
    Key(KeyEvent),
    Mouse(MouseEvent),
    /// Text pasted into the terminal, all at once.
    Paste(String),
    Resize(u16, u16),
    /// Every 100 ms: drives the spinner, autosave and alert timeouts.
    Tick,
    Reply(Reply),
    /// Work that is not the backend's is finished, with something to say or
    /// not. Nothing was opened or refused, so a page that is being opened is
    /// still on its way.
    Did(Option<String>),
}

pub enum Screen {
    Database(DbForm),
    Editor(Box<Editor>),
}

/// The "Open database" / "Create database" form. Which one depends only on
/// whether the database file exists.
pub struct DbForm {
    pub create: bool,
    /// The database file. Shown on screen, never typed.
    pub path: String,
    pub fields: Vec<(&'static str, LineInput)>,
    pub focus: usize,
    pub error: Option<String>,
    /// An export file to import on unlocking (`--import`). It goes into the
    /// graph named in the form's "Graph" field.
    pub import: Option<String>,
}

impl DbForm {
    #[must_use]
    pub fn new(create: bool, path: String, import: Option<String>) -> Self {
        let mut fields = vec![("Password", LineInput::masked())];
        if create {
            fields.push(("Confirm", LineInput::masked()));
        }
        // The first graph of a new database, or the graph an import makes.
        // An import offers the file's name.
        if create || import.is_some() {
            let offered = import.as_deref().map(graph_name).unwrap_or_default();
            fields.push(("Graph", LineInput::new(&offered)));
        }
        Self {
            create,
            path,
            fields,
            focus: 0,
            error: None,
            import,
        }
    }

    /// The name in the "Graph" field, if the form has one.
    #[must_use]
    pub fn graph(&self) -> Option<&str> {
        let (label, input) = self.fields.last()?;
        (*label == "Graph").then(|| input.text().trim())
    }

    fn text(&self, field: usize) -> &str {
        self.fields[field].1.text()
    }

    /// Enter: goes to the first field that is still empty, or checks the
    /// form when there is none. On success returns the effect to run.
    fn submit(&mut self) -> Option<Effect> {
        let empty = |(_, input): &(&str, LineInput)| input.text().trim().is_empty();
        let problem = if let Some(next) = self.fields.iter().position(empty) {
            // Enter in an empty field has nowhere better to go: say why.
            if next != self.focus {
                (self.focus, self.error) = (next, None);
                return None;
            }
            Some("Fill in every field")
        } else if self.create && self.text(0).chars().count() < MIN_PASSWORD_CHARS {
            Some("Password must be at least 8 characters")
        } else if self.create && self.text(0) != self.text(1) {
            Some("Passwords don't match")
        } else {
            None
        };
        if let Some(problem) = problem {
            self.error = Some(problem.into());
            return None;
        }
        self.error = None;
        let path = self.path.clone();
        let password = self.fields[0].1.take();
        let graph = self.graph().unwrap_or_default().to_string();
        let import = self.import.clone();
        Some(if self.create {
            self.fields[1].1.clear();
            Effect::CreateDb {
                path,
                password,
                graph,
                import,
            }
        } else {
            Effect::OpenDb {
                path,
                password,
                import: import.map(|file| (file, graph)),
            }
        })
    }

    fn failed(&mut self, message: String) {
        self.error = Some(message);
        for (_, input) in self.fields.iter_mut().filter(|(_, input)| input.masked) {
            input.clear();
        }
        self.focus = 0;
    }

    fn paste(&mut self, text: &str) {
        self.fields[self.focus].1.paste(text);
    }

    fn key(&mut self, key: KeyEvent) -> Option<Effect> {
        let count = self.fields.len();
        match key.code {
            KeyCode::Tab | KeyCode::Down => self.focus = (self.focus + 1) % count,
            KeyCode::BackTab | KeyCode::Up => self.focus = (self.focus + count - 1) % count,
            KeyCode::Enter => return self.submit(),
            _ => {
                self.fields[self.focus].1.key(key);
            }
        }
        None
    }
}

pub struct App {
    pub screen: Screen,
    pub config: Config,
    pub today: String,
    pub size: (u16, u16),
    /// Labels of the effects still running, oldest first. Drives the spinner.
    pub busy: VecDeque<&'static str>,
    pub ticks: usize,
    /// Ticks since the effect that is running was announced. The spinner
    /// waits for it (`bar::SLOW_TICKS`).
    pub working_ticks: usize,
    /// Keys and pasted text that came while a page or graph was being
    /// opened, oldest first. They are used there once it is open.
    waiting: VecDeque<Event>,
    /// A message to show once at start (e.g. a broken config file).
    pub warning: Option<String>,
    /// The options screen, when it is open.
    pub options: Option<Options>,
    /// Set when the app should exit.
    pub quit: bool,
    quitting: bool,
    /// The last save before quitting failed: the next key, if it is Ctrl-Q,
    /// quits without saving. Any other key cancels this.
    quit_unsaved: bool,
}

impl App {
    /// `path` is the database file; `exists` picks the Open or Create screen.
    /// `import` is the export file given with `--import`.
    #[must_use]
    pub fn new(
        config: Config,
        warning: Option<String>,
        today: String,
        path: String,
        exists: bool,
        import: Option<String>,
    ) -> Self {
        let form = DbForm::new(!exists, path, import);
        Self {
            screen: Screen::Database(form),
            config,
            today,
            size: (80, 24),
            busy: VecDeque::new(),
            ticks: 0,
            working_ticks: 0,
            waiting: VecDeque::new(),
            warning,
            options: None,
            quit: false,
            quitting: false,
            quit_unsaved: false,
        }
    }

    /// Applies one event and returns the work to hand to the worker.
    pub fn update(&mut self, event: Event) -> Vec<Work> {
        let mut fx = Vec::new();
        match event {
            Event::Key(key) if key.kind == KeyEventKind::Release => {}
            Event::Key(_) | Event::Paste(_) if self.loading() && !self.quitting => {
                self.waiting.push_back(event);
            }
            Event::Reply(reply) => {
                // What was asked for did not open: the keys were meant for
                // it, not for what is on screen now.
                let refused = matches!(
                    reply,
                    Reply::Error(_)
                        | Reply::Session(Err(_))
                        | Reply::NotSaved { .. }
                        | Reply::NeedsMerge { .. }
                );
                self.reply(reply);
                self.use_waiting(refused, &mut fx);
            }
            Event::Did(message) => {
                self.finished();
                if let (Some(message), Screen::Editor(editor)) = (message, &mut self.screen) {
                    editor.set_alert(message);
                }
                self.use_waiting(false, &mut fx);
            }
            event => self.apply(event, &mut fx),
        }
        self.busy.extend(fx.iter().map(Work::label));
        fx
    }

    /// A page or graph is being opened: keys wait for it.
    fn loading(&self) -> bool {
        matches!(&self.screen, Screen::Editor(editor) if editor.loading)
    }

    /// Uses the keys that waited for a page, until one of them opens the next
    /// page. Drops them if their page was `refused`.
    fn use_waiting(&mut self, refused: bool, fx: &mut Vec<Work>) {
        if refused && !self.loading() {
            self.waiting.clear();
        }
        while !self.loading()
            && let Some(event) = self.waiting.pop_front()
        {
            self.apply(event, fx);
        }
    }

    fn apply(&mut self, event: Event, fx: &mut Vec<Work>) {
        match event {
            Event::Resize(width, height) => {
                self.size = (width, height);
                if let Screen::Editor(editor) = &mut self.screen {
                    editor.keep_cursor_visible(self.size);
                }
            }
            Event::Tick => {
                self.ticks = self.ticks.wrapping_add(1);
                self.working_ticks = if self.busy.iter().any(|label| !label.is_empty()) {
                    self.working_ticks + 1
                } else {
                    0
                };
                if let Screen::Editor(editor) = &mut self.screen {
                    editor.tick(self.size, fx);
                }
            }
            Event::Key(key) if !self.quitting => self.key(key, fx),
            Event::Mouse(mouse) if !self.quitting => self.mouse(mouse, fx),
            Event::Paste(mut text)
                if !self.quitting && !self.importing() && self.options.is_none() =>
            {
                match &mut self.screen {
                    // The form ignores input while the database is being opened.
                    Screen::Database(form) if self.busy.is_empty() => form.paste(&text),
                    Screen::Database(_) => {}
                    Screen::Editor(editor) => editor.paste(&text, self.size, fx),
                }
                // It may have been a password.
                text.zeroize();
            }
            // Replies are handled by `update`.
            Event::Reply(_) | Event::Did(_) | Event::Key(_) | Event::Mouse(_) | Event::Paste(_) => {
            }
        }
    }

    /// While an import runs, input is ignored, so nothing typed lands in
    /// the wrong graph.
    fn importing(&self) -> bool {
        self.busy.contains(&IMPORTING)
    }

    fn key(&mut self, key: KeyEvent, fx: &mut Vec<Work>) {
        let quit_unsaved = std::mem::take(&mut self.quit_unsaved);
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('q') {
            match &mut self.screen {
                Screen::Database(_) => self.quit = true,
                Screen::Editor(_) if quit_unsaved => self.quit = true,
                Screen::Editor(editor) => {
                    // Finish pending saves first; the backend answers `Bye`.
                    editor.flush(fx);
                    fx.push(Work::App(Effect::Quit {
                        leave: Some(editor.page.clone()),
                    }));
                    self.quitting = true;
                }
            }
            return;
        }
        if self.importing() {
            return;
        }
        if let Screen::Editor(editor) = &mut self.screen {
            if let Some(options) = &mut self.options {
                match options.key(key, &mut self.config) {
                    Outcome::Nothing => {}
                    Outcome::Close => self.options = None,
                    // Applied at once, and written to the file at once.
                    Outcome::Changed(change) => {
                        editor.apply(&self.config);
                        editor.keep_cursor_visible(self.size);
                        fx.push(Work::SetConfig(change));
                    }
                }
                return;
            }
            let moving = matches!(editor.mode, Mode::Nav(_))
                && editor.popup.is_none()
                && editor.search.is_none();
            if moving && key.code == KeyCode::Char('o') {
                self.options = Some(Options::default());
                return;
            }
        }
        match &mut self.screen {
            // The form ignores input while the database is being opened.
            Screen::Database(form) if self.busy.is_empty() => {
                fx.extend(form.key(key).map(Work::App));
            }
            Screen::Database(_) => {}
            Screen::Editor(editor) => editor.key(key, self.size, fx),
        }
    }

    fn mouse(&mut self, mouse: MouseEvent, fx: &mut Vec<Work>) {
        if self.importing() || self.options.is_some() {
            return;
        }
        // A click on the message box does nothing: you can't see what is
        // under it. A popup is drawn over it, and has its own clicks.
        let at = Position::new(mouse.column, mouse.row);
        let popup = matches!(&self.screen, Screen::Editor(editor) if editor.popup.is_some());
        if !popup
            && matches!(mouse.kind, MouseEventKind::Down(_))
            && notice(self, self.size).is_some_and(|notice| notice.frame.contains(at))
        {
            return;
        }
        match &mut self.screen {
            Screen::Database(form) => {
                let field = usize::from(mouse.row.saturating_sub(FORM_FIRST_ROW));
                let clicked = mouse.kind == MouseEventKind::Down(MouseButton::Left);
                if clicked
                    && mouse.row >= FORM_FIRST_ROW
                    && field < form.fields.len()
                    && self.busy.is_empty()
                {
                    form.focus = field;
                }
            }
            Screen::Editor(editor) => editor.mouse(mouse, self.size, fx),
        }
    }

    /// The oldest work that was handed out is done.
    fn finished(&mut self) {
        if self.busy.pop_front().is_some_and(|label| !label.is_empty()) {
            self.working_ticks = 0;
        }
    }

    fn reply(&mut self, reply: Reply) {
        self.finished();
        let reply = match (reply, &mut self.screen) {
            (Reply::NotSaved { key, message }, Screen::Editor(editor)) => {
                editor.not_saved(key);
                // Quitting says so itself, below.
                Reply::Error(if self.quitting {
                    message
                } else {
                    couldnt_save(&message)
                })
            }
            (reply, _) => reply,
        };
        match (reply, &mut self.screen) {
            // Only quit if nothing went wrong on the way (see the error arm below).
            (Reply::Bye, _) => self.quit = self.quitting,
            (Reply::Session(Ok(mut session)), _) => {
                let notice = session.notice.take();
                // What was remembered about pages lasts until the app quits.
                let memory = match &mut self.screen {
                    Screen::Editor(old) => {
                        old.remember();
                        std::mem::take(&mut old.memory)
                    }
                    Screen::Database(_) => Memory::default(),
                };
                let mut editor = Editor::new(*session, self.today.clone(), &self.config, memory);
                // What was done first, then what is wrong with the config file.
                let messages: Vec<String> = notice.into_iter().chain(self.warning.take()).collect();
                if !messages.is_empty() {
                    editor.set_alert(messages.join("\n"));
                }
                editor.keep_cursor_visible(self.size);
                self.screen = Screen::Editor(Box::new(editor));
            }
            (Reply::Session(Err(message)) | Reply::Error(message), Screen::Database(form)) => {
                form.failed(message);
            }
            // A save failed while quitting: stay open, say why, and offer a way out.
            (Reply::Error(message), Screen::Editor(editor)) if self.quitting => {
                self.quitting = false;
                self.quit_unsaved = true;
                let problem = couldnt_save(&message);
                editor.set_alert(format!("{problem}. Ctrl-Q again quits without saving"));
            }
            (reply, Screen::Editor(editor)) => editor.reply(reply, self.size),
            (_, Screen::Database(_)) => {}
        }
    }
}

fn couldnt_save(why: &str) -> String {
    format!("Couldn't save: {why}")
}
