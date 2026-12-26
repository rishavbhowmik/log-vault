//! The harness of the end-to-end tests: the built `log-vault` runs in a
//! terminal session without a window. A test sends keys and mouse, reads the
//! screen, and afterwards opens the database file itself.
//!
//! Every [`App`] has its own temp folder, which is also its home folder, so
//! the real database and config can't be reached. No browser opens and your
//! clipboard stays as it is: the system's commands for them are scripts in
//! that folder, which only note what they were given.
//!
//! A failed expectation panics with the screen, which is what a test wants.
//! The [`report`] then shows it, with a GIF of what the program did.
#![allow(clippy::missing_panics_doc, clippy::must_use_candidate)]

pub mod manual;
pub mod report;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use lv_store::Db;
use report::Case;
pub use tui_test::Cell;
use tui_test::{
    KeyAction, LocatorClickOptions, LocatorExpectOptions, MouseAction, MouseButton, MouseOptions,
    Operation, OperationResult, RunOptions, Session,
};

pub const PASSWORD: &str = "calm breath at dawn";
/// The graph [`App::create`] makes.
pub const GRAPH: &str = "Yoga";
pub const COLS: u16 = 100;
pub const ROWS: u16 = 30;

/// How long the program gets to exit, and a save to reach the file.
const PATIENCE: Duration = Duration::from_secs(10);
/// Between two typed characters while a GIF is recorded.
const TYPING: Duration = Duration::from_millis(55);

/// The journal page of the day `days` before today, as the program names it.
#[must_use]
pub fn day(days: i64) -> String {
    let date = chrono::Local::now().date_naive() - chrono::Duration::days(days);
    date.format("%Y-%m-%d").to_string()
}

/// Today's journal page.
#[must_use]
pub fn today() -> String {
    day(0)
}

/// Whether the GIFs of the README are to be recorded.
fn recording_the_readme() -> bool {
    std::env::var_os("LV_RECORD").is_some()
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The built program. It is built once for each test file.
fn program() -> PathBuf {
    static BUILD: Once = Once::new();
    BUILD.call_once(|| {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let built = Command::new(cargo)
            .args(["build", "--quiet", "-p", "log-vault"])
            .current_dir(root())
            .status();
        assert!(built.is_ok_and(|status| status.success()), "build failed");
    });
    let target =
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root().join("target"), PathBuf::from);
    target.join("debug/log-vault")
}

/// One run of the program, or several in a row on one database.
pub struct App {
    session: Session,
    dir: PathBuf,
    /// The program is started without a path and finds its own.
    default_place: bool,
    /// How often the program was started.
    runs: usize,
    /// A GIF for the README is being recorded.
    recording: bool,
    /// Where the terminal crate keeps the recording for the report. Not in
    /// `dir`: it is plain text, and nothing there may be.
    recorded: PathBuf,
    /// Last, so that it is dropped after everything the report needs.
    case: Case,
}

impl App {
    /// A new temp folder, and nothing running yet. `name` is the name of the
    /// test function: the report uses it.
    #[must_use]
    #[track_caller]
    pub fn new(name: &str) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        // First: it refuses a wrong name, before there is a folder.
        let case = Case::new(name);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let unique = format!("lv-e2e-{}-{number}-{name}", std::process::id());
        let dir = std::env::temp_dir().join(&unique);
        let _ = std::fs::remove_dir_all(&dir);
        let recorded = std::env::temp_dir().join(format!("{unique}-recorded"));
        std::fs::create_dir_all(&recorded).unwrap();
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let browser = "#!/bin/sh\nprintf '%s\\n' \"$1\" >> \"$LV_OPENED\"\n";
        let clipboard = "#!/bin/sh\ncat > \"$LV_COPIED\"\n";
        for (command, script) in [
            ("open", browser),
            ("xdg-open", browser),
            ("pbcopy", clipboard),
            ("wl-copy", clipboard),
            ("xclip", clipboard),
        ] {
            use std::os::unix::fs::PermissionsExt;
            let path = bin.join(command);
            std::fs::write(&path, script).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Self {
            session: Session::new(unique),
            dir,
            default_place: false,
            runs: 0,
            recording: false,
            recorded,
            case,
        }
    }

    /// A new database with the graph [`GRAPH`], open on today's journal.
    #[must_use]
    #[track_caller]
    pub fn create(name: &str) -> Self {
        let mut app = Self::new(name);
        app.start();
        app.see("Create database");
        for field in [PASSWORD, PASSWORD, GRAPH] {
            app.type_text(field);
            app.key("Enter");
        }
        app.see(" EDIT ");
        app
    }

    /// A database that already holds `pages` (name, and blocks as `- text`
    /// rows) in the graph [`GRAPH`], written through the store. Nothing is
    /// running yet. For scenarios that need more days than one would type.
    #[must_use]
    #[track_caller]
    pub fn with_pages(name: &str, pages: &[(String, String)]) -> Self {
        let app = Self::new(name);
        let mut db = Db::create(&app.database(), PASSWORD, GRAPH).unwrap();
        let graph = db.graphs().unwrap()[0].id;
        for (page, blocks) in pages {
            db.save_page(graph, page, &lv_core::parse(blocks), None)
                .unwrap();
        }
        app
    }

    /// The temp folder: the home folder of the program.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    #[must_use]
    pub fn database(&self) -> PathBuf {
        if self.default_place {
            self.dir.join("data/log-vault/log-vault.db")
        } else {
            self.dir.join("journal.db")
        }
    }

    /// From here on the program is started without a path, and its database
    /// is at the default place in this home folder.
    pub fn use_the_default_place(&mut self) {
        self.default_place = true;
    }

    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.dir.join("config/log-vault/config.toml")
    }

    /// Starts the program on the database of this folder.
    #[track_caller]
    pub fn start(&mut self) {
        if self.default_place {
            return self.start_with(&[]);
        }
        let database = self.database().to_string_lossy().into_owned();
        self.start_with(&[&database]);
    }

    /// Starts the program to import `file` into the database of this folder.
    #[track_caller]
    pub fn start_import(&mut self, file: &Path) {
        let database = self.database().to_string_lossy().into_owned();
        self.start_with(&["--import", &file.to_string_lossy(), &database]);
    }

    /// Starts the program with exactly these arguments.
    #[track_caller]
    pub fn start_with(&mut self, args: &[&str]) {
        let program = program().to_string_lossy().into_owned();
        self.run_program(&program, args);
    }

    /// Starts a plain shell in the temp folder, with `log-vault` on its
    /// path and `$ ` as its prompt.
    #[track_caller]
    pub fn start_shell(&mut self) {
        self.run_program("/bin/bash", &["--noprofile", "--norc"]);
        self.see("$ ");
    }

    #[track_caller]
    fn run_program(&mut self, command: &str, args: &[&str]) {
        let built = program();
        let built = built.parent().unwrap().to_string_lossy();
        let folder = |name: &str| self.dir.join(name).to_string_lossy().into_owned();
        let home = self.dir.to_string_lossy().into_owned();
        let env = [
            ("HOME", home.clone()),
            ("XDG_CONFIG_HOME", folder("config")),
            ("XDG_DATA_HOME", folder("data")),
            ("LV_OPENED", folder("opened.txt")),
            ("LV_COPIED", folder("copied.txt")),
            ("PATH", format!("{}:{built}:/usr/bin:/bin", folder("bin"))),
            ("PS1", "$ ".to_string()),
            ("BASH_SILENCE_DEPRECATION_WARNING", "1".to_string()),
        ];
        let mut style = tui_test::render::style::Style::default();
        style.window.title_bar = false;
        // A new session for each run: an old one remembers how the last
        // program ended.
        let _ = self.session.close();
        self.runs += 1;
        let name = self.dir.file_name().unwrap_or_default().to_string_lossy();
        self.session = Session::new(format!("{name}-{}", self.runs));
        let started = self.session.run(RunOptions {
            backend: tui_test::Backend::default(),
            program: command.to_string(),
            args: args.iter().map(ToString::to_string).collect(),
            profile: tui_test::profile::Profile::default(),
            cols: COLS,
            rows: ROWS,
            cwd: Some(home),
            env: env.map(|(name, value)| (name.to_string(), value)).into(),
            wait_ready: None,
            restart: false,
            timeouts: tui_test::Timeouts::default(),
            recording: tui_test::AutomaticRecording::default(),
            style,
        });
        if let Err(error) = started {
            panic!("can't start the program: {error:?}");
        }
        // Kept in the `recorded` folder, and made into a GIF only if the test fails. The
        // README's GIFs are recorded in the same way, one at a time.
        if !recording_the_readme() {
            self.run(Operation::StartRecording {
                path: self.recorded.join("run.gif").to_string_lossy().into(),
                format: None,
                fps: Some(10),
                speed: None,
                idle_time_limit: Some(1.0),
                zoom: Some(0.5),
                background: None,
            });
        }
    }

    /// Where the report goes, for the test of the report itself.
    pub fn report_to(&mut self, folder: PathBuf) {
        self.case.report_to(folder);
    }

    /// Types the password on the *Open database* screen and waits for the
    /// editor.
    #[track_caller]
    pub fn unlock(&self) {
        self.see("Open database");
        self.type_text(PASSWORD);
        self.key("Enter");
        self.see(" EDIT ");
    }

    #[track_caller]
    fn run(&self, operation: Operation) -> OperationResult {
        match self.session.execute(operation) {
            Ok(result) => result,
            Err(error) => panic!("{}\n\n{}", error.message, self.screen()),
        }
    }

    /// The text on the screen, row by row.
    #[must_use]
    pub fn screen(&self) -> String {
        match self.session.execute(Operation::Text { full: false }) {
            Ok(OperationResult::Text(text)) => text,
            other => format!("(no screen: {other:?})"),
        }
    }

    /// Waits until `text` is on the screen.
    #[track_caller]
    pub fn see(&self, text: &str) {
        let seen = self.session.get_by_text(text).first().expect();
        assert!(
            seen.is_ok(),
            "not on the screen: {text:?}\n\n{}",
            self.screen()
        );
    }

    /// Waits until `holds` is true of the screen.
    #[track_caller]
    pub fn wait_for(&self, what: &str, holds: impl Fn(&str) -> bool) {
        let start = Instant::now();
        while !holds(&self.screen()) {
            assert!(
                start.elapsed() < PATIENCE,
                "not on the screen: {what}\n\n{}",
                self.screen()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Waits until `text` is on the screen at least `times` times: for a
    /// text that a list shows a second time.
    #[track_caller]
    pub fn see_times(&self, text: &str, times: usize) {
        let what = format!("{text:?}, {times} times");
        self.wait_for(&what, |screen| screen.matches(text).count() >= times);
    }

    /// Waits until a row of the screen is exactly `text`.
    #[track_caller]
    pub fn see_row(&self, text: &str) {
        let what = format!("the row {text:?}");
        self.wait_for(&what, |screen| {
            screen.lines().any(|row| row.trim_end() == text)
        });
    }

    /// Waits until `text` is not on the screen.
    #[track_caller]
    pub fn gone(&self, text: &str) {
        let options = LocatorExpectOptions {
            not: true,
            timeout_ms: None,
        };
        let gone = self.session.get_by_text(text).expect_with(options);
        assert!(
            gone.is_ok(),
            "still on the screen: {text:?}\n\n{}",
            self.screen()
        );
    }

    /// Whether `text` is on the screen right now. Use it only after a
    /// [`see`](Self::see) of something that comes with it.
    #[must_use]
    #[track_caller]
    pub fn shows(&self, text: &str) -> bool {
        self.screen().contains(text)
    }

    /// Types `text`, as letters. A line break in it is not `Enter`.
    #[track_caller]
    pub fn type_text(&self, text: &str) {
        if self.recording {
            for letter in text.chars() {
                self.run(Operation::Write {
                    data: letter.into(),
                });
                std::thread::sleep(TYPING);
            }
        } else {
            self.run(Operation::Write { data: text.into() });
        }
    }

    /// Presses a key: `Enter`, `Escape`, `Tab`, `Up`, `Ctrl+]`, `Shift+Enter`.
    /// A plain letter is a key too: `f`.
    #[track_caller]
    pub fn key(&self, key: &str) {
        self.run(Operation::Key {
            keys: vec![key.into()],
            action: KeyAction::Press,
        });
        self.pause(250);
    }

    /// Presses `key` `times` times.
    #[track_caller]
    pub fn keys(&self, key: &str, times: usize) {
        for _ in 0..times {
            self.key(key);
        }
    }

    /// What the terminal sends when text is pasted into it.
    #[track_caller]
    pub fn paste(&self, text: &str) {
        self.run(Operation::Write {
            data: format!("\x1b[200~{text}\x1b[201~"),
        });
    }

    /// Where `text` first is on the screen: column and row, from 0.
    #[must_use]
    #[track_caller]
    pub fn find(&self, text: &str) -> (u16, u16) {
        self.see(text);
        match self.session.get_by_text(text).first().location() {
            Ok(found) => (found.start.column, u16::try_from(found.start.row).unwrap()),
            Err(error) => panic!("{}\n\n{}", error.message, self.screen()),
        }
    }

    /// The cell at a column and row: its letter, colours and style.
    #[must_use]
    #[track_caller]
    pub fn cell(&self, x: u16, y: u16) -> Cell {
        match self.run(Operation::Cells { x, y, w: 1, h: 1 }) {
            OperationResult::Cells(mut cells) if !cells.is_empty() => cells.remove(0),
            other => panic!("no cell at {x}, {y}: {other:?}"),
        }
    }

    /// The first cell of `text` on the screen.
    #[must_use]
    #[track_caller]
    pub fn cell_of(&self, text: &str) -> Cell {
        let (x, y) = self.find(text);
        self.cell(x, y)
    }

    #[track_caller]
    fn click_on(&self, text: &str, button: MouseButton) {
        let options = LocatorClickOptions {
            mouse: MouseOptions::new(button),
            ..LocatorClickOptions::default()
        };
        if let Err(error) = self.session.get_by_text(text).first().click_with(options) {
            panic!(
                "can't click {text:?}: {}\n\n{}",
                error.message,
                self.screen()
            );
        }
        self.pause(400);
    }

    /// A left click on the first place `text` is on the screen, in the
    /// middle of it. For one exact cell: [`find`](Self::find) and
    /// [`click_at`](Self::click_at).
    #[track_caller]
    pub fn click(&self, text: &str) {
        self.click_on(text, MouseButton::Left);
    }

    /// A right click on the first place `text` is on the screen.
    #[track_caller]
    pub fn right_click(&self, text: &str) {
        self.click_on(text, MouseButton::Right);
    }

    /// A left click on a cell.
    #[track_caller]
    pub fn click_at(&self, x: u16, y: u16) {
        self.run(Operation::Mouse {
            action: MouseAction::Click {
                x: Some(x),
                y: Some(y),
                on_text: None,
                options: MouseOptions::default(),
                clicks: 1,
            },
        });
    }

    /// Turns the wheel `steps` steps, `"up"` or `"down"`, with the pointer on
    /// `text`. The report is written as a terminal sends it: the terminal
    /// crate's own wheel always reports the top left cell.
    #[track_caller]
    pub fn wheel(&self, text: &str, direction: &str, steps: usize) {
        let (x, y) = self.find(text);
        let button = if direction == "up" { 64 } else { 65 };
        let step = format!("\x1b[<{button};{};{}M", x + 1, y + 1);
        self.run(Operation::Write {
            data: step.repeat(steps),
        });
    }

    /// Drags the mouse along row `y` with the left button, from one column
    /// to another, as a terminal reports it.
    #[track_caller]
    pub fn drag(&self, y: u16, from: u16, to: u16) {
        let (row, from, to) = (y + 1, from + 1, to + 1);
        self.run(Operation::Write {
            data: format!("\x1b[<0;{from};{row}M\x1b[<32;{to};{row}M\x1b[<0;{to};{row}m"),
        });
    }

    #[track_caller]
    pub fn resize(&self, cols: u16, rows: u16) {
        self.run(Operation::Resize { cols, rows });
    }

    /// The addresses the program asked the browser to open.
    #[must_use]
    pub fn opened(&self) -> Vec<String> {
        let noted = std::fs::read_to_string(self.dir.join("opened.txt")).unwrap_or_default();
        noted.lines().map(str::to_string).collect()
    }

    /// What the program last put on the system's clipboard.
    #[must_use]
    pub fn copied(&self) -> String {
        std::fs::read_to_string(self.dir.join("copied.txt")).unwrap_or_default()
    }

    /// Waits until the program has asked the browser for exactly these
    /// addresses. Nothing on the screen shows it.
    #[track_caller]
    pub fn wait_opened(&self, addresses: &[&str]) {
        let start = Instant::now();
        while self.opened() != addresses {
            assert!(
                start.elapsed() < PATIENCE,
                "the browser was asked for {:?}",
                self.opened()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Sends the program a signal: `TERM` or `KILL`.
    #[track_caller]
    pub fn signal(&self, name: &str) {
        self.run(Operation::Signal { name: name.into() });
    }

    /// Takes the terminal away from the program, as closing its window does.
    pub fn close_terminal(&self) {
        let _ = self.session.close();
    }

    /// Waits for the program to end. Gives its exit code, or `None` if a
    /// signal ended it.
    #[track_caller]
    pub fn wait_exit(&self) -> Option<i32> {
        let timeout_ms = Some(u64::try_from(PATIENCE.as_millis()).unwrap());
        self.run(Operation::WaitExit { timeout_ms });
        match self.run(Operation::State) {
            OperationResult::State(state) if state.exit_signal.is_some() => None,
            OperationResult::State(state) => state.exited,
            other => panic!("no state: {other:?}"),
        }
    }

    /// Whether the program has not ended yet.
    #[track_caller]
    pub fn is_running(&self) -> bool {
        match self.run(Operation::State) {
            OperationResult::State(state) => state.exited.is_none(),
            other => panic!("no state: {other:?}"),
        }
    }

    /// `Ctrl-Q`: the program ends with exit code 0 and gives the terminal
    /// back.
    #[track_caller]
    pub fn quit(&self) {
        self.key("Ctrl+Q");
        assert_eq!(self.wait_exit(), Some(0), "{}", self.screen());
        self.terminal_is_given_back();
    }

    /// The program left the terminal as it found it: no second screen, no
    /// mouse reports, no paste marks.
    #[track_caller]
    pub fn terminal_is_given_back(&self) {
        let OperationResult::State(state) = self.run(Operation::State) else {
            panic!("no state");
        };
        let on = |mode: &str| state.modes.get(mode).copied().unwrap_or(false);
        assert!(!on("alternate_screen"), "still on its own screen");
        assert!(!on("bracketed_paste"), "paste marks are still on");
        assert_eq!(state.mouse_mode, "none", "the mouse is still taken");
    }

    #[track_caller]
    fn open_database(&self) -> Db {
        match Db::open(&self.database(), PASSWORD) {
            Ok(db) => db,
            Err(error) => panic!("the database doesn't open: {error}"),
        }
    }

    /// Opens the database file and checks every integrity rule in every
    /// graph.
    #[track_caller]
    pub fn check_database(&self) {
        let db = self.open_database();
        for graph in db.graphs().unwrap() {
            if let Err(broken) = db.check_integrity(graph.id, None) {
                panic!("graph {:?} is broken: {broken}", graph.name);
            }
        }
    }

    /// The names of the graphs in the database file, A→Z.
    #[must_use]
    #[track_caller]
    pub fn stored_graphs(&self) -> Vec<String> {
        let graphs = self.open_database().graphs().unwrap();
        graphs.into_iter().map(|graph| graph.name).collect()
    }

    /// The names of the pages of `graph` in the database file.
    #[must_use]
    #[track_caller]
    pub fn stored_pages(&self, graph: &str) -> Vec<String> {
        let db = self.open_database();
        let Some(graph) = db.graphs().unwrap().into_iter().find(|g| g.name == graph) else {
            return Vec::new();
        };
        let pages = db.pages(graph.id).unwrap();
        pages.into_iter().map(|page| page.name).collect()
    }

    /// The blocks of a page as they are in the database file: one row for
    /// each, `- text`, two spaces deeper for each level. Empty if there is no
    /// such page or graph.
    #[must_use]
    #[track_caller]
    pub fn stored(&self, graph: &str, page: &str) -> String {
        let db = self.open_database();
        let Some(graph) = db.graphs().unwrap().into_iter().find(|g| g.name == graph) else {
            return String::new();
        };
        let blocks = db.load_page(graph.id, page).unwrap().blocks;
        let rows: Vec<String> = blocks
            .iter()
            .map(|block| format!("{}- {}", "  ".repeat(block.depth), block.content))
            .collect();
        rows.join("\n")
    }

    /// Waits until the database file holds `blocks` for the page. The program
    /// may be running: it saves shortly after the typing stops.
    #[track_caller]
    pub fn wait_stored(&self, graph: &str, page: &str, blocks: &str) {
        let start = Instant::now();
        while self.stored(graph, page) != blocks {
            assert!(
                start.elapsed() < PATIENCE,
                "not saved. In the file:\n{}\n\nOn the screen:\n{}",
                self.stored(graph, page),
                self.screen()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Fails if a file of the temp folder holds `text` as plain text.
    #[track_caller]
    pub fn nowhere_in_plain_text(&self, text: &str) {
        fn files(dir: &Path, found: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    files(&entry.path(), found);
                } else {
                    found.push(entry.path());
                }
            }
        }
        let mut found = Vec::new();
        files(&self.dir, &mut found);
        for file in found {
            let bytes = std::fs::read(&file).unwrap_or_default();
            let there = bytes
                .windows(text.len())
                .any(|part| part == text.as_bytes());
            assert!(!there, "{text:?} is readable in {}", file.display());
        }
    }

    /// The closing check of a scenario, with the program still running:
    ///
    /// 1. `Ctrl-Q` ends it with exit code 0 and the terminal is given back.
    /// 2. The database file opens, every integrity rule holds, and `page` of
    ///    `graph` holds exactly `blocks` (the form of [`stored`](Self::stored)).
    /// 3. No block of them, and not the password, is in a file as plain text.
    /// 4. The program is started again and shows every text of `shown`.
    #[track_caller]
    pub fn finish(mut self, graph: &str, page: &str, blocks: &str, shown: &[&str]) {
        self.quit();
        self.check_database();
        assert_eq!(
            self.stored(graph, page),
            blocks,
            "page {page:?} in the file"
        );
        self.nowhere_in_plain_text(PASSWORD);
        for block in blocks.lines() {
            let text = block.trim_start().trim_start_matches("- ");
            if text.len() >= 8 {
                self.nowhere_in_plain_text(text);
            }
        }
        self.start();
        self.unlock();
        for text in shown {
            self.see(text);
        }
        self.quit();
    }

    /// Starts recording a GIF for the README, `docs/demo/<name>.gif`, if the
    /// variable `LV_RECORD` is set. Then typing is slowed to a speed one can
    /// read. Without the variable nothing changes.
    #[track_caller]
    pub fn record(&mut self, name: &str) {
        if !recording_the_readme() {
            return;
        }
        let folder = root().join("docs/demo");
        std::fs::create_dir_all(&folder).unwrap();
        self.run(Operation::StartRecording {
            path: folder
                .join(format!("{name}.gif"))
                .to_string_lossy()
                .into_owned(),
            format: None,
            fps: Some(15),
            speed: None,
            idle_time_limit: Some(2.0),
            zoom: Some(0.5),
            background: None,
        });
        self.recording = true;
    }

    /// Ends the recording, if there is one.
    #[track_caller]
    pub fn stop_recording(&mut self) {
        if self.recording {
            self.run(Operation::StopRecording);
            self.recording = false;
        }
    }

    /// Lets a viewer read the screen. Waits only while a GIF is recorded: a
    /// test never needs it.
    pub fn pause(&self, millis: u64) {
        if self.recording {
            std::thread::sleep(Duration::from_millis(millis));
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let gif = match self.session.execute(Operation::StopRecording) {
                Ok(OperationResult::Recording(path)) => Some(PathBuf::from(path)),
                _ => None,
            };
            self.case.failed_with(&self.screen(), gif.as_deref());
        }
        let _ = self.session.close();
        let _ = std::fs::remove_dir_all(&self.recorded);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
