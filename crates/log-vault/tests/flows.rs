//! Whole user flows, without a terminal: key events go in, and the state (and
//! the real, encrypted database behind it) is checked. Effects run inline, in
//! the same order the worker thread would run them.

#![allow(clippy::unwrap_used, reason = "tests, and their helpers")]

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use log_vault::app::{App, Event, Screen};
use log_vault::backend::{Backend, Effect, Reply};
use log_vault::bar::{SLOW_TICKS, notice};
use log_vault::config::Config;
use log_vault::desktop::{self, Work};
use log_vault::editor::{Column, Editor, Mode, Popup, SAVE_AFTER_TICKS};
use log_vault::history::Place;
use log_vault::suggest::Offers;
use log_vault::ui;
use lv_core::{Block, Uuid};
use lv_store::Db;
use proptest::prelude::*;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

const TODAY: &str = "2026-12-06";
const PASSWORD: &str = "correct horse";

struct Harness {
    app: App,
    backend: Backend,
    path: PathBuf,
    /// The web addresses that were sent to the browser. Tests open none.
    web: Vec<String>,
    /// The web addresses that were copied. Tests leave your clipboard alone.
    copied: Vec<String>,
}

impl Harness {
    /// The app as started with `log-vault <path>`.
    fn start(path: PathBuf) -> Self {
        Self::importing(path, None)
    }

    /// The app as started with `log-vault --import <import> <path>`.
    fn importing(path: PathBuf, import: Option<String>) -> Self {
        let (text, exists) = (path.to_string_lossy().into_owned(), path.exists());
        let app = App::new(Config::default(), None, TODAY.into(), text, exists, import);
        let backend = Backend::new(TODAY.into());
        Self {
            app,
            backend,
            path,
            web: Vec::new(),
            copied: Vec::new(),
        }
    }

    /// Where the options screen writes its settings.
    fn config_file(&self) -> PathBuf {
        self.path.with_extension("toml")
    }

    fn new_path() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "lv-{}-{}.db",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_file(&path);
        path
    }

    /// A fresh database, unlocked, in the editor on today's journal.
    fn in_editor() -> Self {
        let mut h = Self::start(Self::new_path());
        h.type_text(&format!("{PASSWORD}\t{PASSWORD}\tPersonal\n"));
        h
    }

    /// Closes the database, as quitting does. The file stays until the end of
    /// the test. Gives its path.
    fn quit(&mut self) -> PathBuf {
        self.backend = Backend::new(TODAY.into());
        self.path.clone()
    }

    /// The app closed and started again on the same database.
    fn restarted(mut self) -> Self {
        let path = std::mem::take(&mut self.path);
        drop(self);
        let mut h = Self::start(path);
        h.type_text(&format!("{PASSWORD}\n"));
        h
    }

    fn send(&mut self, event: Event) {
        let mut queue = VecDeque::from([event]);
        while let Some(event) = queue.pop_front() {
            for work in self.app.update(event) {
                let done = match work {
                    Work::OpenWeb { address } => {
                        self.web.push(address);
                        Event::Did(None)
                    }
                    Work::CopyWeb { address } => {
                        self.copied.push(address);
                        Event::Did(None)
                    }
                    work => self.run(work),
                };
                queue.push_back(done);
            }
        }
    }

    /// Does the work as the worker thread would.
    fn run(&mut self, work: Work) -> Event {
        let config = self.config_file();
        desktop::run(work, &mut self.backend, Some(&config))
    }

    fn key(&mut self, code: KeyCode) {
        self.send(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
    }

    fn with(&mut self, modifiers: KeyModifiers, code: KeyCode) {
        self.send(Event::Key(KeyEvent::new(code, modifiers)));
    }

    fn ctrl(&mut self, c: char) {
        self.send(Event::Key(KeyEvent::new(
            KeyCode::Char(c),
            KeyModifiers::CONTROL,
        )));
    }

    /// Types text. `\n` is Enter, `\t` is Tab, `\x08` is Backspace.
    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(match c {
                '\n' => KeyCode::Enter,
                '\t' => KeyCode::Tab,
                '\x08' => KeyCode::Backspace,
                c => KeyCode::Char(c),
            });
        }
    }

    /// Lets enough time pass for the automatic save.
    fn wait_for_save(&mut self) {
        for _ in 0..SAVE_AFTER_TICKS {
            self.send(Event::Tick);
        }
    }

    fn click(&mut self, column: u16, row: u16) {
        self.mouse(MouseEventKind::Down(MouseButton::Left), column, row);
    }

    /// The link key, and the link it has chosen.
    fn follow(&mut self) {
        self.ctrl(']');
        assert!(matches!(self.editor().popup, Some(Popup::Links { .. })));
        self.key(KeyCode::Enter);
    }

    fn mouse(&mut self, kind: MouseEventKind, column: u16, row: u16) {
        self.send(Event::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }));
    }

    fn editor(&self) -> &Editor {
        match &self.app.screen {
            Screen::Editor(editor) => editor,
            Screen::Database(form) => panic!("still on the database screen: {:?}", form.error),
        }
    }

    fn form_error(&self) -> Option<&str> {
        match &self.app.screen {
            Screen::Database(form) => form.error.as_deref(),
            Screen::Editor(_) => panic!("already in the editor"),
        }
    }

    /// What the lists have loaded: the written days in view, then the pages in view.
    fn side(&self) -> Vec<String> {
        let lists = &self.editor().lists;
        [lists.journals.clone(), lists.pages.clone()].concat()
    }

    /// The text of every section of the page area, as typed. Empty blocks at
    /// the end are left out.
    fn sections(&self) -> Vec<String> {
        self.editor()
            .sections
            .iter()
            .map(|section| {
                let mut rows: Vec<Block> = section
                    .rows
                    .iter()
                    .map(|row| Block {
                        id: Some(row.id),
                        depth: row.depth,
                        content: row.text.clone(),
                    })
                    .collect();
                while rows.pop_if(|row| row.content.trim().is_empty()).is_some() {}
                lv_core::render(&rows)
            })
            .collect()
    }

    /// Opens a page through NAV mode, like a user would: to its list, then
    /// up or down to it.
    fn open(&mut self, page: &str) {
        if matches!(self.editor().mode, Mode::Edit) {
            self.key(KeyCode::Esc);
        }
        if lv_core::is_journal_name(page) {
            self.key(KeyCode::Left);
            self.key(KeyCode::Left);
            while self.editor().page != page {
                let open = self.editor().page.as_str();
                let newer = lv_core::is_journal_name(open) && open < page;
                self.key(if newer { KeyCode::Up } else { KeyCode::Down });
            }
        } else {
            self.key(KeyCode::Right);
            self.key(KeyCode::Right);
            for _ in 0..=self.editor().lists.pages_total {
                // Above the first page is the box with the task states.
                let lists = &self.editor().lists;
                if lists.pages_top == 0 && lists.pages.first() == Some(&self.editor().page) {
                    break;
                }
                self.key(KeyCode::Up);
            }
            while self.editor().page != page {
                let before = self.editor().page.clone();
                self.key(KeyCode::Down);
                assert_ne!(self.editor().page, before, "no page named {page}");
            }
        }
        self.key(KeyCode::Esc);
    }

    fn screen(&self) -> String {
        self.screen_at(80, 20)
    }

    fn screen_at(&self, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| ui::render(&self.app, frame)).unwrap();
        let buffer = terminal.backend().buffer();
        let rows = buffer
            .content()
            .chunks(usize::from(buffer.area.width.max(1)));
        rows.map(|row| {
            row.iter()
                .map(ratatui::buffer::Cell::symbol)
                .collect::<String>()
                + "\n"
        })
        .collect()
    }
}

impl Harness {
    /// Where `text` starts on the screen (column, row), and its colour there.
    fn find(&self, text: &str) -> (u16, u16, ratatui::style::Color) {
        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        terminal.draw(|frame| ui::render(&self.app, frame)).unwrap();
        let buffer = terminal.backend().buffer();
        let found = buffer
            .content()
            .chunks(80)
            .enumerate()
            .find_map(|(y, row)| {
                let line: String = row.iter().map(ratatui::buffer::Cell::symbol).collect();
                let x = line[..line.find(text)?].chars().count();
                Some((
                    u16::try_from(x).unwrap(),
                    u16::try_from(y).unwrap(),
                    row[x].fg,
                ))
            });
        found.unwrap_or_else(|| panic!("no {text:?} in:\n{}", self.screen()))
    }

    /// Clicks `into` characters into `text` on the screen.
    fn click_on(&mut self, text: &str, into: u16) {
        let (x, y, _) = self.find(text);
        self.click(x + into, y);
    }

    /// The same with the right button: asks to open a link.
    fn right_click_on(&mut self, text: &str, into: u16) {
        let (x, y, _) = self.find(text);
        self.mouse(MouseEventKind::Down(MouseButton::Right), x + into, y);
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_file(self.config_file());
        let _ = std::fs::remove_file(self.path.with_extension("db.lock"));
    }
}

/// While one app has the database open, a second one is refused.
#[test]
fn one_app_at_a_time() {
    let mut first = Harness::in_editor();
    let mut second = Harness::start(first.path.clone());
    // A wrong password takes nothing away from the others.
    for password in ["wrong password", PASSWORD] {
        second.type_text(&format!("{password}\n"));
        assert_eq!(
            second.form_error(),
            Some("This database is already open in another log-vault")
        );
    }
    first.quit();
    second.type_text("wrong password\n");
    let mut third = Harness::start(second.path.clone());
    third.type_text(&format!("{PASSWORD}\n"));
    assert_eq!(third.editor().page, TODAY);
}

#[test]
fn create_then_open_a_database() {
    // No file yet: the Create screen, showing which file it will be.
    let mut h = Harness::start(Harness::new_path());
    let file = h.path.file_name().unwrap().to_string_lossy().into_owned();
    let screen = h.screen();
    assert!(
        screen.contains("Create database") && screen.contains(&file),
        "{screen}"
    );

    h.type_text("short77\tshort77\tPersonal\n");
    assert_eq!(
        h.form_error(),
        Some("Password must be at least 8 characters")
    );
    assert!(!h.path.exists());

    let mut h = Harness::start(h.quit());
    h.type_text(&format!("{PASSWORD}\tanother password\tPersonal\n"));
    assert_eq!(h.form_error(), Some("Passwords don't match"));
    assert!(!h.path.exists());
    assert!(h.screen().contains("✗ Passwords don't match"));

    // Enter goes to the first field that is still empty, with no error.
    // Only Enter in an empty field says what is missing.
    let mut h = Harness::start(h.quit());
    h.type_text("\n");
    assert_eq!(h.form_error(), Some("Fill in every field"));
    h.type_text(&format!("{PASSWORD}\n"));
    assert_eq!(h.form_error(), None);
    h.type_text(&format!("{PASSWORD}\n"));
    assert_eq!(h.form_error(), None);
    assert!(!h.path.exists());
    h.type_text("Personal\n");
    assert_eq!(
        (h.editor().graph.name.as_str(), h.editor().page.as_str()),
        ("Personal", TODAY)
    );
    assert!(h.path.exists());

    // The file exists now: the Open screen, password only. A wrong password
    // is refused and wiped, and the cursor stays in the password field.
    let mut h = Harness::start(h.quit());
    let screen = h.screen();
    assert!(
        screen.contains("Open database") && screen.contains(&file),
        "{screen}"
    );
    h.type_text("wrong password\n");
    assert_eq!(
        h.form_error(),
        Some("Wrong password, or not a log-vault database")
    );
    let Screen::Database(form) = &h.app.screen else {
        panic!()
    };
    assert_eq!((form.fields[0].1.text(), form.focus), ("", 0));
    // A pasted password (from a password manager) goes into the field.
    h.send(Event::Paste(format!("{PASSWORD}\n")));
    h.type_text("\n");
    assert_eq!(h.editor().page, TODAY);

    let mut h = Harness::start(h.quit());
    h.ctrl('q');
    assert!(h.app.quit);
}

#[test]
fn references_create_and_remove_pages() {
    let mut h = Harness::in_editor();
    h.type_text("- see [[Alice]]");
    assert!(h.side().is_empty(), "nothing is saved until typing pauses");
    h.wait_for_save();
    assert_eq!(h.side(), [TODAY, "Alice"]);

    // Removed again during the same visit: gone, without an alert.
    h.type_text("\x08\x08");
    h.wait_for_save();
    assert_eq!(h.side(), [TODAY]);
    assert_eq!(h.editor().alert, None);

    // A page from an earlier visit: its removal is announced.
    h.type_text("]]");
    h.open("Alice");
    h.open(TODAY);
    h.type_text("\x08\x08");
    h.wait_for_save();
    assert_eq!(h.side(), [TODAY]);
    assert_eq!(
        h.editor().alert.as_deref(),
        Some("Removed page \"Alice\": no content, no references")
    );

    // A page with its own content stays when the reference goes.
    h.type_text("]]");
    h.follow(); // follow the reference under the cursor
    assert_eq!(h.editor().page, "Alice");
    h.type_text("- met at RustConf");
    h.ctrl('o'); // back
    assert_eq!(h.editor().page, TODAY);
    h.type_text("\x08\x08");
    h.wait_for_save();
    assert_eq!(h.side(), [TODAY, "Alice"]);

    // An emptied page is removed when you leave it, not while you are in it.
    h.key(KeyCode::Esc); // closes the suggestions that `[[Alice` opened
    h.open("Alice");
    h.ctrl('a'); // start of line
    h.ctrl('k'); // delete to end of line: the page is empty again
    h.wait_for_save();
    assert_eq!(h.side(), [TODAY, "Alice"]);
    h.open(TODAY);
    assert_eq!(h.side(), [TODAY]);
}

#[test]
fn tags_are_links() {
    let mut h = Harness::in_editor();
    h.type_text("lunch with #Alice, then #[[Rust book]]");
    h.wait_for_save();
    assert_eq!(h.side(), [TODAY, "Alice", "Rust book"]);
    // A tag opens like any reference, and the block is linked from its page.
    // The one under the cursor is chosen.
    h.follow();
    assert_eq!(h.editor().page, "Rust book");
    assert_eq!(
        h.sections(),
        ["", "- lunch with #Alice, then #[[Rust book]]"]
    );
}

#[test]
fn editing_a_linked_reference_edits_the_journal() {
    let mut h = Harness::in_editor();
    h.type_text("Morning\n\tcoffee with [[Alice]]\n");
    h.key(KeyCode::BackTab);
    h.type_text("call mom");
    h.open("Alice");
    assert_eq!(h.sections(), ["", "- coffee with [[Alice]]"]);
    assert!(h.screen().contains("Linked references"));

    // Down from the last line of the page's own text moves into the reference.
    h.key(KeyCode::Down);
    assert_eq!(h.editor().cursor.section, 1);
    h.key(KeyCode::End);
    h.type_text(" at noon");
    h.wait_for_save();
    h.open(TODAY);
    assert_eq!(
        h.sections()[0],
        "- Morning\n  - coffee with [[Alice]] at noon\n- call mom"
    );

    // Emptying a linked reference deletes the block, but only when you
    // leave the page: until then it can be retyped, or undone.
    h.open("Alice");
    h.ctrl('a');
    h.ctrl('k');
    h.wait_for_save();
    h.key(KeyCode::Up);
    assert_eq!(h.sections(), ["", ""], "still there while on the page");
    // Leaving that doesn't happen (no page below Alice) still deleted it:
    // its box goes, so nothing is typed into a block that no longer exists.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Right);
    h.key(KeyCode::Down);
    assert_eq!(
        (h.editor().page.as_str(), h.sections()),
        ("Alice", vec![String::new()])
    );
    assert_eq!(h.editor().alert, None);
    h.open(TODAY);
    assert_eq!(h.sections()[0], "- Morning\n- call mom");
    assert_eq!(h.side(), [TODAY], "Alice had nothing left");

    // Editing the reference out of a linked block: it stays on screen while
    // you are on the page, and the journal gets the edit.
    h.type_text("tea with [[Bob]]");
    h.open("Bob");
    h.key(KeyCode::Down);
    h.key(KeyCode::End);
    h.type_text(&"\x08".repeat("[[Bob]]".len()));
    h.wait_for_save();
    h.key(KeyCode::Up); // move off it: still listed
    assert_eq!(h.sections(), ["", "- tea with "]);
    h.open(TODAY);
    assert_eq!(h.sections()[0], "- Morning\n- call mom\n- tea with");
}

#[test]
fn rename_and_merge_from_nav_mode() {
    let mut h = Harness::in_editor();
    h.type_text("- [[Alice]] and [[Bob]]");
    h.open("Alice");
    h.key(KeyCode::Esc);

    // Journals can't be renamed; pages can.
    h.key(KeyCode::Char('r'));
    assert!(matches!(h.editor().popup, Some(Popup::Rename { .. })));
    assert!(h.screen().contains("Rename page"));
    h.type_text("\x08"); // Alice -> Alicia, the end of it pasted
    h.send(Event::Paste("ia\nonly the first line".into()));
    h.type_text("\n");
    assert!(h.editor().popup.is_none());
    assert_eq!(
        (h.editor().page.as_str(), h.side()),
        (
            "Alicia",
            vec![TODAY.to_string(), "Alicia".into(), "Bob".into()]
        )
    );

    // A date is refused in the popup.
    h.key(KeyCode::Char('r'));
    h.type_text("\x08\x08\x08\x08\x08\x082026-01-01\n");
    let Some(Popup::Rename { error, .. }) = &h.editor().popup else {
        panic!()
    };
    assert_eq!(error.as_deref(), Some("A page can't be renamed to a date"));

    // An existing name asks before merging.
    h.type_text("\x08\x08\x08\x08\x08\x08\x08\x08\x08\x08Bob\n");
    assert!(matches!(h.editor().popup, Some(Popup::Merge { .. })));
    assert!(h.screen().contains("Merge \"Alicia\" into it?"));
    h.key(KeyCode::Char('y'));
    assert_eq!(h.side(), [TODAY, "Bob"]);
    assert_eq!(h.editor().page, "Bob");

    h.open(TODAY);
    assert_eq!(h.sections()[0], "- [[Bob]] and [[Bob]]");
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('r'));
    assert_eq!(
        h.editor().alert.as_deref(),
        Some("Journals can't be renamed")
    );
}

#[test]
fn names_ignore_case_and_slashes_make_a_hierarchy() {
    let mut h = Harness::in_editor();
    h.type_text("- [[Rust]] [[rust/Book]] [[RUST/book/ch1]] [[rUST]]");
    // A link in another case opens the page under its own name.
    h.follow();
    assert_eq!(h.editor().page, "Rust");
    assert_eq!(
        h.side(),
        [TODAY, "Rust", "rust/Book", "RUST/book/ch1"],
        "one page for Rust, in A to Z order whatever the case"
    );

    // The pages under it are listed as a tree, between its text and the
    // linked references.
    let screen = h.screen();
    let at = |text: &str| {
        screen
            .find(text)
            .unwrap_or_else(|| panic!("{text}\n{screen}"))
    };
    assert!(at("Hierarchy") < at("   Book") && at("   Book") < at("     ch1"));
    assert!(at("     ch1") < at("Linked references"));
    assert_eq!(
        h.editor().children,
        [
            (0, "rust/Book".to_string()),
            (1, "RUST/book/ch1".to_string())
        ]
    );

    // In NAV, down walks from the page's box through the list; Enter opens a row.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Down);
    h.key(KeyCode::Down);
    assert_eq!(h.editor().child, Some(1));
    assert!(h.screen().contains("▶   ch1"));
    h.key(KeyCode::Down);
    assert_eq!((h.editor().child, h.editor().cursor.section), (None, 1));
    h.key(KeyCode::Up);
    assert_eq!((h.editor().child, h.editor().cursor.section), (Some(1), 0));
    // A click in the text leaves the hierarchy list: the row is no longer
    // selected, and the view follows the cursor.
    let screen = h.screen();
    let row = screen
        .lines()
        .position(|l| l.contains("Hierarchy"))
        .unwrap()
        - 2;
    h.click(20, u16::try_from(row).unwrap());
    assert_eq!(h.editor().child, None);
    assert!(matches!(h.editor().mode, Mode::Edit));
    assert!(!h.screen().contains("▶   ch1"));
    h.key(KeyCode::Esc);
    h.key(KeyCode::Up);
    h.key(KeyCode::Up);
    h.key(KeyCode::Down);
    h.key(KeyCode::Down);
    assert_eq!(h.editor().child, Some(1));

    h.key(KeyCode::Enter);
    assert_eq!(h.editor().page, "RUST/book/ch1");
    assert!(h.screen().contains("RUST / book / ch1"));

    // `u` goes up.
    h.key(KeyCode::Char('u'));
    assert_eq!(h.editor().page, "rust/Book");
    // A click on a part of the title opens that parent.
    let screen = h.screen();
    let (row, line) = screen
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains("rust / Book"))
        .unwrap();
    let column = line[..line.find("rust / Book").unwrap()].chars().count();
    h.click(u16::try_from(column).unwrap(), u16::try_from(row).unwrap());
    assert_eq!(h.editor().page, "Rust");
    h.key(KeyCode::Char('u'));
    assert_eq!(
        h.editor().alert.as_deref(),
        Some("This page is not under another")
    );

    // A rename takes the pages under it along, and every link to them.
    h.key(KeyCode::Char('r'));
    h.type_text("\x08\x08\x08\x08Go\n");
    assert_eq!(h.editor().page, "Go");
    assert_eq!(h.editor().alert.as_deref(), Some("Renamed 3 pages"));
    assert_eq!(h.side(), [TODAY, "Go", "Go/Book", "Go/book/ch1"]);
    assert_eq!(
        h.sections()[1],
        "- [[Go]] [[Go/Book]] [[Go/book/ch1]] [[Go]]"
    );

    // When only a page under it is taken, the question says so: nothing is
    // merged into a page but the one with its new name.
    h.open(TODAY);
    h.type_text("\n[[Q/Book]]");
    h.open("Go");
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('r'));
    h.type_text("\x08\x08Q\n");
    assert!(matches!(
        h.editor().popup,
        Some(Popup::Merge { alone: false, .. })
    ));
    let screen = h.screen();
    assert!(screen.contains("\"Q/Book\" already exists."), "{screen}");
    assert!(screen.contains("Merge each into the page with its name?"));
    h.key(KeyCode::Char('n'));
    assert_eq!(h.editor().page, "Go");

    // A rename that only changes the case is a rename, not a merge.
    h.key(KeyCode::Char('r'));
    h.type_text("\x08\x08go\n");
    assert!(h.editor().popup.is_none());
    assert_eq!(h.side(), [TODAY, "go", "go/Book", "go/book/ch1", "Q/Book"]);
}

#[test]
fn graphs_are_switched_from_the_side_panel() {
    let mut h = Harness::in_editor();
    h.type_text("- personal note");

    // NAV, then g shows the graphs. "+ New graph" opens a name field.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('g'));
    assert!(h.screen().contains("+ New graph"));
    h.key(KeyCode::Down);
    h.key(KeyCode::Enter);
    h.type_text("Personal\n");
    let Mode::Graphs { error, .. } = &h.editor().mode else {
        panic!()
    };
    assert_eq!(error.as_deref(), Some("That name is already used"));
    h.type_text("\x08\x08\x08\x08\x08\x08\x08\x08Work\n");
    assert_eq!(
        (h.editor().graph.name.as_str(), h.sections()),
        ("Work", vec![String::new()])
    );
    h.type_text("- work note");
    h.ctrl('q');
    assert!(h.app.quit, "quitting saves first");

    // Reopening lands in the last graph used, with what was typed before quitting.
    let mut h = Harness::start(h.quit());
    h.type_text(&format!("{PASSWORD}\n"));
    assert_eq!(
        (h.editor().graph.name.as_str(), h.sections()[0].as_str()),
        ("Work", "- work note")
    );

    // Back to the first graph: its journal is untouched.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('g'));
    h.key(KeyCode::Up);
    h.key(KeyCode::Enter);
    assert_eq!(
        (h.editor().graph.name.as_str(), h.sections()[0].as_str()),
        ("Personal", "- personal note")
    );

    // r renames the selected graph. Its pages stay, and the list is A→Z again.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('g'));
    h.key(KeyCode::Char('r'));
    h.type_text("\x08\x08\x08\x08\x08\x08\x08\x08Work\n");
    let Mode::Graphs { error, .. } = &h.editor().mode else {
        panic!()
    };
    assert_eq!(error.as_deref(), Some("That name is already used"));
    h.type_text("\x08\x08\x08\x08Zoo\n");
    let names: Vec<&str> = h.editor().graphs.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(
        (
            h.editor().graph.name.as_str(),
            names,
            h.sections()[0].as_str()
        ),
        ("Zoo", vec!["Work", "Zoo"], "- personal note")
    );
    assert!(matches!(
        h.editor().mode,
        Mode::Graphs {
            selected: 1,
            input: None,
            ..
        }
    ));
}

#[test]
fn layout_mouse_and_spinner() {
    let mut h = Harness::in_editor();
    h.send(Event::Resize(80, 20));
    h.type_text("see [[Alice]]\nsecond line");
    h.wait_for_save();
    let screen = h.screen();
    for expected in [
        "Personal",
        "Journals",
        "▶ 2026-12-06",
        "Pages",
        "  # Alice",
        "┌ 2026-12-06 ",
        "│ - see [[Alice]]",
        "Linked references",
        "(none)",
        "EDIT",
    ] {
        assert!(
            screen.contains(expected),
            "missing {expected:?} in:\n{screen}"
        );
    }

    // Full screen: the focused column takes the whole width.
    let width = |h: &Harness| {
        let regions = h.editor().regions((80, 20));
        (
            regions.journals_frame.width,
            regions.page.width,
            regions.pages_frame.width,
        )
    };
    assert_eq!(width(&h), (14, 44, 22));
    h.ctrl('f');
    assert_eq!(width(&h), (0, 80, 0));
    h.key(KeyCode::Esc);
    h.key(KeyCode::Left);
    assert_eq!(width(&h), (80, 0, 0));
    assert!(h.screen().contains("NAV"));
    h.ctrl('f');
    h.key(KeyCode::Esc);

    // Click in the text, on a link too: the cursor moves there.
    h.click(14 + 2 + 2 + 3, 2); // second block, 4th character
    let at = |section, row, at| Place { section, row, at };
    assert_eq!(h.editor().cursor, at(0, 1, 3));
    h.click(14 + 2 + 2 + 7, 1); // inside [[Alice]]
    assert_eq!(
        (h.editor().page.as_str(), h.editor().cursor),
        (TODAY, at(0, 0, 7))
    );
    // The right button asks to open the link.
    h.right_click_on("[[Alice]]", 2);
    assert_eq!(h.editor().page, TODAY);
    h.key(KeyCode::Enter);
    assert_eq!(h.editor().page, "Alice");
    // Click a row of a list: that page opens. The first journal is today's.
    h.click(3, 1);
    assert_eq!(h.editor().page, TODAY);
    h.click(80 - 22 + 3, 6 + 1); // under the box with the task states
    assert_eq!(h.editor().page, "Alice");
    h.click(3, 1);

    // The wheel scrolls the page area without moving the cursor.
    let scroll = MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 40,
        row: 5,
        modifiers: KeyModifiers::NONE,
    };
    h.send(Event::Mouse(scroll));
    assert_eq!(h.editor().top, 3);

    // While work is running, the spinner says what it is. Here the effect is
    // produced but not run yet, as when the worker thread is busy.
    h.key(KeyCode::Down);
    h.key(KeyCode::End);
    h.type_text("!");
    let pending: Vec<_> = (0..SAVE_AFTER_TICKS)
        .flat_map(|_| h.app.update(Event::Tick))
        .collect();
    assert_eq!(pending.len(), 1);
    // Quick work would only make it flash.
    assert!(!h.screen().contains("Saving…"), "{}", h.screen());
    for _ in 0..SLOW_TICKS {
        assert!(h.app.update(Event::Tick).is_empty());
    }
    assert!(!h.screen().contains("Saving…"), "{}", h.screen());
    assert!(h.app.update(Event::Tick).is_empty());
    assert!(h.screen().contains("Saving…"), "{}", h.screen());
    // Typing is not blocked meanwhile.
    h.type_text("?");
    assert!(h.sections()[0].ends_with("!?"));
}

/// A journal with a link three levels deep, and what is above that block.
const INDIA: &str = "India has many [[National Park]]s";
const MP: &str = "MP has a few.\nsecond line";

fn nested() -> Harness {
    let mut h = Harness::in_editor();
    h.type_text(&format!("visit the [[Zoo]]\n{INDIA}\n\tMP has a few."));
    h.with(KeyModifiers::ALT, KeyCode::Enter);
    h.type_text("second line\n\tPeople spot a [[Tiger]] there.\nKanha is known.");
    h
}

/// Whether a block view is open, and of which page.
fn view(h: &Harness) -> (bool, String) {
    (h.editor().block_view, h.editor().page.clone())
}

fn above(h: &Harness) -> Vec<String> {
    let above = &h.editor().sections.last().unwrap().above;
    above.iter().map(|(_, text)| text.clone()).collect()
}

#[test]
fn a_nested_block_shows_the_blocks_above_it() {
    let mut h = nested();
    let journal = "- visit the [[Zoo]]\n- India has many [[National Park]]s\n  - MP has a few.\n    second line\n    \
                   - People spot a [[Tiger]] there.\n    - Kanha is known.";
    let (india, mp) = (INDIA, MP);

    // On the Tiger page the linked block comes with the blocks above it:
    // dim, one row each, indented as on their page.
    h.open("Tiger");
    assert_eq!(h.sections(), ["", "- People spot a [[Tiger]] there."]);
    assert_eq!(above(&h), [india, mp]);
    let (dim, left) = (h.app.config.border, 14 + 2);
    assert_eq!(h.find("India has many [[National Park]]s "), (left, 5, dim));
    assert_eq!(
        h.find("MP has a few.… "),
        (left + 2, 6, dim),
        "more lines: cut"
    );
    let (x, y, color) = h.find("- People spot a [[Tiger]]");
    assert_eq!((x, y, color == dim), (left + 4, 7, false));
    // They can't be edited: the cursor steps over them.
    h.key(KeyCode::Down);
    assert_eq!((h.editor().cursor.section, h.editor().cursor.row), (1, 0));
    h.key(KeyCode::Up);
    assert_eq!(h.editor().cursor.section, 0);

    // The right button on a link in one of them asks to open it.
    h.right_click_on("National Park", 2);
    h.key(KeyCode::Enter);
    assert_eq!(view(&h), (false, "National Park".to_string()));
    h.ctrl('o');
    assert_eq!(h.editor().page, "Tiger");

    // A click on it opens that block alone: itself and what
    // is under it to edit, and what is above it, dim.
    h.click_on("MP has a few", 3);
    assert_eq!(view(&h), (true, TODAY.to_string()));
    let under_mp = "second line\n  - People spot a [[Tiger]] there.\n  - Kanha is known.";
    assert_eq!(h.sections(), [format!("- MP has a few.\n  {under_mp}")]);
    assert_eq!(above(&h), [india]);
    let screen = h.screen();
    assert!(screen.contains(&format!("▶ {TODAY}")), "{screen}");
    assert!(!screen.contains("Linked references") && !screen.contains("visit the"));
    assert_eq!(h.find("- MP has a few.").0, left + 2);
    // An edit there goes into the journal.
    h.type_text("Oh, ");
    h.wait_for_save();

    // `u` goes one level out, and from the top block to the whole page,
    // with the cursor in that block.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('u'));
    assert_eq!((view(&h).0, above(&h)), (true, vec![]));
    assert_eq!(
        h.sections(),
        [format!(
            "- {india}\n  - Oh, MP has a few.\n    {}",
            under_mp.replace('\n', "\n  ")
        )]
    );
    h.key(KeyCode::Char('u'));
    let journal = journal.replace("MP has", "Oh, MP has");
    assert_eq!(
        (view(&h), &h.sections()[0]),
        ((false, TODAY.to_string()), &journal)
    );
    assert_eq!(h.editor().cursor.row, 1);
    assert!(matches!(h.editor().mode, Mode::Edit));
    // Back leads to where the block views were entered.
    h.ctrl('o');
    assert_eq!(view(&h), (false, "Tiger".to_string()));
}

#[test]
fn a_block_opens_alone() {
    let mut h = nested();
    h.open("Tiger");

    // Ctrl-B opens the block with the cursor, in a linked reference too.
    h.key(KeyCode::Down);
    h.ctrl('b');
    assert_eq!(view(&h), (true, TODAY.to_string()));
    assert_eq!(above(&h), [INDIA, MP]);
    assert_eq!(h.sections(), ["- People spot a [[Tiger]] there."]);
    // On the open block itself it only says so.
    h.ctrl('b');
    assert_eq!(
        (h.editor().loading, h.editor().alert.as_deref()),
        (false, Some("This block is already open"))
    );
    // A click on the title opens the whole page, at that block.
    h.click_on(&format!("┌ {TODAY}"), 3);
    assert_eq!(
        (view(&h), h.editor().cursor.row),
        ((false, TODAY.to_string()), 3)
    );

    // A click on a block's `- ` opens it too. Emptied there, the block is
    // deleted on leaving, as in a linked reference.
    h.click_on("- Kanha", 0);
    assert_eq!(
        (view(&h).0, h.sections()),
        (true, vec!["- Kanha is known.".to_string()])
    );
    h.ctrl('a');
    h.ctrl('k');
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('u'));
    assert_eq!(
        h.sections(),
        ["- MP has a few.\n  second line\n  - People spot a [[Tiger]] there."]
    );
    h.key(KeyCode::Esc);
    h.ctrl('o');
    assert_eq!(view(&h), (false, TODAY.to_string()));

    // An empty block has nothing to open.
    h.key(KeyCode::Enter);
    h.key(KeyCode::Enter);
    h.ctrl('b');
    assert_eq!(
        h.editor().alert.as_deref(),
        Some("An empty block can't be opened")
    );
    assert!(!h.editor().block_view);

    // A leave that doesn't happen (no page below Zoo) still deleted an
    // emptied block: with nothing left to show, the whole page opens.
    h.open("Zoo");
    h.type_text("see a [[Tiger]]");
    h.ctrl('b');
    assert_eq!(
        (view(&h), h.sections()),
        (
            (true, "Zoo".to_string()),
            vec!["- see a [[Tiger]]".to_string()]
        )
    );
    h.ctrl('a');
    h.ctrl('k');
    h.key(KeyCode::Esc);
    h.key(KeyCode::Right);
    h.key(KeyCode::Down);
    assert!(h.editor().block_view);
    h.send(Event::Tick);
    assert_eq!(
        (view(&h), h.sections()),
        (
            (false, "Zoo".to_string()),
            vec![String::new(), "- visit the [[Zoo]]".to_string()]
        )
    );
}

#[test]
fn tasks_move_through_their_states() {
    let mut h = Harness::in_editor();
    h.type_text("buy milk\ncall [[Bob]]");
    h.key(KeyCode::Up);
    h.key(KeyCode::End);
    h.key(KeyCode::Left);
    let row = |h: &Harness| h.editor().sections[0].rows[0].text.clone();
    let cursor_after = |h: &Harness| row(h)[..h.editor().cursor.at].to_string();

    // Ctrl-T, or Cmd+Enter: the next state. The cursor stays on the `k`.
    h.ctrl('t');
    assert_eq!(cursor_after(&h), "TODO buy mil");
    h.with(KeyModifiers::SUPER, KeyCode::Enter);
    assert_eq!(cursor_after(&h), "DOING buy mil");
    h.ctrl('t');
    assert_eq!(row(&h), "DONE buy milk");
    h.ctrl('t');
    assert_eq!(cursor_after(&h), "buy mil");
    // Each press is one step to undo.
    h.ctrl('z');
    h.ctrl('z');
    assert_eq!(row(&h), "DOING buy milk");

    // The box counts the blocks of each state after a save.
    h.wait_for_save();
    assert_eq!(h.editor().lists.tasks, [0, 0, 1, 0]);
    let screen = h.screen();
    for expected in [" Tasks ", "  LATER           0 │", "  DOING           1 │"] {
        assert!(
            screen.contains(expected),
            "missing {expected:?} in:\n{screen}"
        );
    }

    // While a link is typed the key still works, and closes the suggestions.
    h.key(KeyCode::Down);
    h.key(KeyCode::End);
    h.type_text(" #TO");
    h.ctrl('t');
    assert!(h.editor().suggest.is_none());
    assert_eq!(h.sections()[0], "- DOING buy milk\n- TODO call [[Bob]] #TO");

    // A finished block is dim, but not while the cursor is in it.
    h.ctrl('t');
    h.ctrl('t');
    let color = |h: &Harness, text: &str| {
        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        terminal.draw(|frame| ui::render(&h.app, frame)).unwrap();
        let rows: Vec<_> = terminal.backend().buffer().content().chunks(80).collect();
        let row = rows.iter().find(|row| {
            let line: String = row.iter().map(ratatui::buffer::Cell::symbol).collect();
            line.contains(text)
        });
        row.unwrap()[14 + 2 + 2].fg
    };
    let (dim, plain) = (h.app.config.border, ratatui::style::Color::Reset);
    assert_eq!(color(&h, "DONE call"), plain);
    h.key(KeyCode::Up);
    assert_eq!(
        (color(&h, "DONE call"), color(&h, "DOING buy")),
        (dim, plain)
    );

    // A click on a state opens its page. Its tasks are changed there too.
    h.click(80 - 22 + 3, 3);
    assert_eq!(h.editor().page, "DOING");
    // The pointer is in the tasks box only while that has the focus.
    let pointers = |h: &Harness| {
        let screen = h.screen();
        let has = |text: &str| screen.contains(text);
        (has("▶ DOING"), has("▶ # DOING"))
    };
    assert_eq!(pointers(&h), (false, true));
    h.key(KeyCode::Esc);
    h.key(KeyCode::Right);
    assert_eq!(pointers(&h), (false, true));
    while !matches!(h.editor().mode, Mode::Nav(Column::Tasks)) {
        h.key(KeyCode::Up);
    }
    h.key(KeyCode::Up);
    assert_eq!(h.editor().page, "DOING");
    assert_eq!(pointers(&h), (true, false));
    h.key(KeyCode::Left);
    assert_eq!(pointers(&h), (false, true));
    h.key(KeyCode::Enter);
    assert_eq!(h.sections(), ["", "- DOING buy milk"]);
    h.key(KeyCode::Down);
    h.ctrl('t');
    h.wait_for_save();
    assert_eq!(h.editor().lists.tasks, [0, 0, 0, 2]);

    // The link index holds the plain word, so it is a link to follow.
    h.follow();
    assert_eq!(h.editor().page, "DONE");
    // A state's page keeps its name.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('r'));
    h.type_text("x\n");
    assert!(
        h.screen().contains("✗ A task state can't be renamed"),
        "{}",
        h.screen()
    );
    h.key(KeyCode::Esc);
}

#[test]
fn task_tracking_can_be_turned_off() {
    let mut h = Harness::in_editor();
    h.type_text("DONE one\ntwo");
    h.wait_for_save();
    h.key(KeyCode::Esc);
    h.key(KeyCode::Right);
    h.key(KeyCode::Down); // from the journal to the first page
    h.key(KeyCode::Up);
    assert!(matches!(h.editor().mode, Mode::Nav(Column::Tasks)));

    // Off: the box goes, and the pages list has the focus and the whole column.
    h.key(KeyCode::Char('o'));
    for _ in 0..8 {
        h.key(KeyCode::Down);
    }
    h.key(KeyCode::Right);
    h.key(KeyCode::Esc);
    let written = std::fs::read_to_string(h.config_file()).unwrap();
    assert_eq!(written, "[tasks]\nenabled = false\n");
    h.send(Event::Tick);
    assert!(matches!(h.editor().mode, Mode::Nav(Column::Pages)));
    let regions = h.editor().regions((80, 20));
    assert_eq!((regions.tasks_frame.height, regions.pages_frame.y), (0, 0));
    assert!(!h.screen().contains(" Tasks "));

    // The keys only say so: no change, and no new block.
    h.open(TODAY);
    let before = h.sections();
    h.ctrl('t');
    assert_eq!(h.editor().alert.as_deref(), Some("Task tracking is off"));
    h.with(KeyModifiers::SUPER, KeyCode::Enter);
    assert_eq!(h.sections(), before);
    // The words are links all the same.
    assert_eq!(h.editor().lists.pages, ["DONE"]);
}

#[test]
fn the_tasks_box_needs_room() {
    let mut h = Harness::in_editor();
    h.type_text("- [[A]]");
    h.open("A");
    let boxes = |h: &Harness, height: u16| {
        let regions = h.editor().regions((80, height));
        (regions.tasks.height, regions.pages.height)
    };
    // The last row is the status bar.
    assert_eq!((boxes(&h, 14), boxes(&h, 13)), ((4, 5), (0, 10)));

    // The box goes away while it has the focus: the pages list gets it.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Right);
    h.key(KeyCode::Up);
    assert_eq!(h.editor().page, "DONE");
    h.send(Event::Resize(80, 13));
    h.key(KeyCode::Up);
    assert!(matches!(h.editor().mode, Mode::Nav(Column::Pages)));
    assert_eq!(h.editor().page, "A");
}

#[test]
fn arrows_reach_every_day_page_and_box() {
    let mut h = Harness::in_editor();
    h.type_text("- [[A]] [[B]] [[C]] [[D]] [[E]]");

    // Esc: the arrows now move around the screen, starting in the page.
    h.key(KeyCode::Esc);
    assert!(matches!(h.editor().mode, Mode::Nav(Column::Editor)));

    // ←: the journals. ↑↓ go from day to day, written or not. Today is the newest.
    h.key(KeyCode::Left);
    h.key(KeyCode::Up);
    assert_eq!(h.editor().page, TODAY);
    h.key(KeyCode::Down);
    h.key(KeyCode::Down);
    assert_eq!(h.editor().page, "2026-12-04");
    h.key(KeyCode::Enter);
    h.type_text("- written late");

    // A day left empty is not kept; the written one is.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Left);
    h.key(KeyCode::Down);
    assert_eq!(h.editor().page, "2026-12-03");
    h.key(KeyCode::Up);
    assert_eq!(h.sections()[0], "- written late");
    assert_eq!(h.editor().lists.journals, [TODAY, "2026-12-04"]);

    // Emptying a journal removes it when you leave, without an alert.
    h.key(KeyCode::Enter);
    h.ctrl('a');
    h.ctrl('k');
    h.key(KeyCode::Esc);
    h.key(KeyCode::Left);
    h.key(KeyCode::Down);
    assert_eq!(h.editor().lists.journals, [TODAY]);
    assert_eq!(h.editor().alert, None);

    // →→: the pages. ↑↓ go from page to page and stop at the ends.
    h.key(KeyCode::Right);
    h.key(KeyCode::Right);
    for (key, expected) in [
        (KeyCode::Down, "A"),
        (KeyCode::Down, "B"),
        (KeyCode::Up, "A"),
        // Above the first page: the task states, and back.
        (KeyCode::Up, "DONE"),
        (KeyCode::Up, "DOING"),
        (KeyCode::PageUp, "LATER"),
        (KeyCode::Up, "LATER"),
        (KeyCode::Down, "TODO"),
        (KeyCode::Down, "DOING"),
        (KeyCode::Down, "DONE"),
        (KeyCode::Down, "A"),
    ] {
        h.key(key);
        assert_eq!(h.editor().page, expected);
    }

    // ←: the page. ↑↓ go from box to box; Enter writes in the selected one.
    h.key(KeyCode::Left);
    h.key(KeyCode::Down);
    h.key(KeyCode::Enter);
    assert!(matches!(h.editor().mode, Mode::Edit));
    assert_eq!(h.editor().cursor.section, 1);
    let screen = h.screen();
    for expected in ["┌ A ", "┌ 2026-12-06 ", "▶ # A", "  2026-12-05"] {
        assert!(
            screen.contains(expected),
            "missing {expected:?} in:\n{screen}"
        );
    }

    // Only the rows in view are loaded, yet every page can be reached.
    h.send(Event::Resize(80, 6));
    h.send(Event::Tick);
    let loaded = |h: &Harness| (h.editor().lists.pages.clone(), h.editor().lists.pages_total);
    assert_eq!(loaded(&h), (vec!["A".into(), "B".into(), "C".into()], 5));
    h.key(KeyCode::Esc);
    h.key(KeyCode::Right);
    h.key(KeyCode::PageDown);
    h.key(KeyCode::Down);
    assert_eq!(h.editor().page, "E");
    assert_eq!(loaded(&h), (vec!["C".into(), "D".into(), "E".into()], 5));
    h.key(KeyCode::Down);
    assert_eq!(h.editor().page, "E", "the list stops at the last page");
}

#[test]
fn the_journals_list_starts_today_at_a_fixed_width() {
    let mut h = Harness::in_editor();
    // A journal after today is reached by its link, not listed.
    h.type_text("- plan [[2027-01-01]]");
    h.wait_for_save();
    assert_eq!(h.editor().day_at(0).as_deref(), Some(TODAY));
    h.follow();
    assert_eq!(h.editor().page, "2027-01-01");

    // The journals column stays as wide as a date, whatever the page width.
    let widths = |h: &Harness| {
        let r = h.editor().regions((100, 20));
        (r.journals_frame.width, r.page.width, r.pages_frame.width)
    };
    assert_eq!(widths(&h), (14, 57, 29));
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('o'));
    for _ in 0..4 {
        h.key(KeyCode::Down);
    }
    for _ in 0..10 {
        h.key(KeyCode::Right);
    }
    assert_eq!(widths(&h), (14, 66, 20));
}

/// Every screen must survive any terminal size, including none at all.
#[test]
fn tiny_terminals_do_not_crash() {
    const SIZES: [(u16, u16); 6] = [(0, 0), (1, 1), (3, 2), (12, 4), (30, 3), (200, 60)];
    let check = |h: &mut Harness| {
        for (width, height) in SIZES {
            h.send(Event::Resize(width, height));
            h.type_text("x");
            h.click(width / 2, height / 2);
            h.ctrl('v'); // the editor's own page-down, which knows nothing of our layout
            h.key(KeyCode::PageUp);
            h.screen_at(width, height);
        }
    };
    check(&mut Harness::start(Harness::new_path())); // Create database

    let mut h = Harness::in_editor();
    h.type_text("some text");
    check(&mut h); // EDIT
    h.send(Event::Resize(80, 20));
    h.type_text("\n[[Alice]] [[Bob]]");
    h.open("Alice");
    check(&mut h); // a page with linked references
    h.send(Event::Resize(30, 3));
    h.open("Bob"); // no rows at all for the lists
    h.open("Alice");
    h.type_text(&"long ".repeat(40));
    check(&mut h); // a block that wraps over many rows
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('o'));
    check(&mut h); // options screen
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('r'));
    check(&mut h); // rename popup
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('g'));
    check(&mut h); // graphs list
    h.key(KeyCode::Down);
    h.key(KeyCode::Down);
    h.key(KeyCode::Enter);
    check(&mut h); // new graph field
}

/// If saving fails (e.g. macOS blocks the folder), Ctrl-Q must still get you out:
/// the first press shows why, pressing it again quits without saving.
#[test]
fn quit_works_even_when_saving_fails() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Harness::new_path().with_extension("dir");
    std::fs::create_dir(&folder).unwrap();
    let mut h = Harness::start(folder.join("journal.db"));
    h.type_text(&format!("{PASSWORD}\t{PASSWORD}\tPersonal\n"));
    h.type_text("- written");
    h.wait_for_save();

    // From now on SQLite can't create its journal file next to the database,
    // which is exactly "unable to open database file".
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    h.type_text(" more");
    h.ctrl('q');
    let stuck = !h.app.quit;
    let alert = h.editor().alert.clone().unwrap_or_default();
    h.ctrl('q');
    let quit = h.app.quit;

    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(
        stuck,
        "the first Ctrl-Q must not silently drop unsaved text"
    );
    assert!(
        alert.contains("Ctrl-Q again"),
        "the user must be told how to get out: {alert:?}"
    );
    assert!(quit, "the second Ctrl-Q must quit");
}

#[test]
fn a_failed_save_keeps_you_on_the_page() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Harness::new_path().with_extension("dir");
    std::fs::create_dir(&folder).unwrap();
    let writable = |on: bool| {
        let mode = if on { 0o755 } else { 0o555 };
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let mut h = Harness::start(folder.join("journal.db"));
    h.type_text(&format!("{PASSWORD}\t{PASSWORD}\tPersonal\n"));
    h.type_text("see [[Zoo]]");
    h.wait_for_save();

    // The database can't be written: following a link stays here, with the
    // text, and says why. Every way out of the page does.
    writable(false);
    h.ctrl('a');
    h.type_text("more, ");
    h.key(KeyCode::End);
    h.follow();
    let after_link = (h.editor().page.clone(), h.sections(), h.editor().loading);
    let alert = h.editor().alert.clone();
    h.ctrl('b');
    let after_block = h.editor().block_view;
    // Ctrl-Q warns each time, not only the first: the text is still unsaved.
    let mut warned = Vec::new();
    for _ in 0..2 {
        h.ctrl('q');
        warned.push((h.app.quit, h.editor().alert.clone().unwrap_or_default()));
        h.key(KeyCode::End);
    }

    // It can be written again: the text is saved, and the page opens.
    writable(true);
    h.follow();
    let opened = (h.editor().page.clone(), h.sections());
    h.ctrl('o');
    let back = h.sections();

    // A linked reference that was emptied, but could not be deleted: its box
    // stays, and undo brings the text back.
    h.key(KeyCode::End);
    h.follow();
    h.key(KeyCode::Down);
    h.ctrl('a');
    h.ctrl('k');
    writable(false);
    for code in [KeyCode::Esc, KeyCode::Left, KeyCode::Up] {
        h.key(code);
    }
    let emptied = (h.editor().page.clone(), h.sections());
    writable(true);
    h.key(KeyCode::Esc);
    h.ctrl('z');
    for code in [KeyCode::Esc, KeyCode::Left, KeyCode::Up] {
        h.key(code);
    }
    let undone = (h.editor().page.clone(), h.sections());

    // A block that is gone can't be saved anywhere: it holds nobody back.
    let (key, blocks) = (0, lv_core::parse("- x"));
    let gone = h.backend.handle(Effect::SaveLinked { key, blocks });
    let (name, leave) = ("Zoo".to_string(), TODAY.to_string());
    let left = h.backend.handle(Effect::OpenPage { name, leave });
    std::fs::remove_dir_all(&folder).unwrap();

    let text = vec!["- more, see [[Zoo]]".to_string()];
    assert_eq!(after_link, (TODAY.to_string(), text.clone(), false));
    assert!(alert.is_some());
    assert!(!after_block);
    for (quit, alert) in warned {
        assert!(!quit && alert.contains("Ctrl-Q again"), "{alert:?}");
    }
    let linked = vec![String::new(), text[0].clone()];
    assert_eq!(opened, ("Zoo".to_string(), linked));
    assert_eq!(back, text);
    let blank = vec![String::new(), String::new()];
    assert_eq!(emptied, ("Zoo".to_string(), blank));
    assert_eq!(undone, (TODAY.to_string(), text));
    assert!(matches!(gone, Reply::Error(_)) && matches!(left, Reply::Page { .. }));
}

#[test]
fn the_way_back_skips_the_open_page_and_follows_a_rename() {
    let mut h = Harness::in_editor();
    h.type_text("[[Tiger]]");
    h.follow();
    // Into a block and out again: the way back holds the open page too.
    h.type_text("[[Zoo]]");
    h.ctrl('b');
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('u'));
    assert_eq!(view(&h), (false, "Tiger".to_string()));
    h.ctrl('o');
    assert_eq!(h.editor().page, TODAY);

    // Tiger, Zoo, and Tiger again, which gets another name.
    h.key(KeyCode::Up);
    h.follow();
    h.follow();
    assert_eq!(h.editor().page, "Zoo");
    h.type_text("[[Tiger]]");
    h.follow();
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('r'));
    h.type_text("\x08\x08\x08\x08\x08Lion\n");
    assert_eq!(h.editor().page, "Lion");
    h.key(KeyCode::Esc);
    h.ctrl('o');
    assert_eq!(h.editor().page, "Zoo");
    h.type_text(" [[");
    let offered = names_offered(&h).unwrap();
    assert_eq!(offered, &["Lion", TODAY]);
    h.type_text("\x08\x08");
    h.ctrl('o');
    assert_eq!(h.editor().page, "Lion");
}

/// A fixture export, as given to `--import`.
fn export(name: &str) -> String {
    format!("{}/../lv-edn/tests/{name}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn import_into_a_new_database_fills_its_first_graph() {
    let mut h = Harness::importing(Harness::new_path(), Some(export("sample.edn")));
    // The file's name is offered as the graph's name. The screen says what will happen.
    assert!(
        h.screen_at(250, 20)
            .contains("sample.edn → new graph \"sample\"")
    );
    h.type_text(&format!(
        "{PASSWORD}\t{PASSWORD}\t\x08\x08\x08\x08\x08\x08Notes"
    ));
    assert!(
        h.screen_at(250, 20)
            .contains("sample.edn → new graph \"Notes\"")
    );
    h.type_text("\n");

    // One graph only, under the name typed.
    let editor = h.editor();
    let names: Vec<&str> = editor.graphs.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(
        (editor.graph.name.as_str(), names),
        ("Notes", vec!["Notes"])
    );
    assert_eq!(
        editor.alert.as_deref(),
        Some("Imported 4 pages, 4 blocks into \"Notes\"")
    );
    // "Dec 6th, 2026" became today's journal, and its references became pages.
    h.send(Event::Tick);
    assert_eq!(h.side(), ["2026-12-06", "2026-12-05", "p1", "p2"]);
    assert_eq!(
        h.sections(),
        ["- abcded g\n- [[p1]] page 1\n- [[p2]] page 2\n- [[2026-12-05]] was yesterday"]
    );
    h.open("p1");
    assert_eq!(h.sections(), ["", "- [[p1]] page 1"]);
}

#[test]
fn import_into_an_existing_database_asks_for_the_graph_name() {
    let mut made = Harness::in_editor();
    made.ctrl('q');

    // A name in use is refused on the form, and nothing is imported.
    let mut h = Harness::importing(made.quit(), Some(export("sample.edn")));
    h.type_text(&format!("{PASSWORD}\t\x08\x08\x08\x08\x08\x08Personal\n"));
    let Screen::Database(form) = &h.app.screen else {
        panic!("the form stays")
    };
    assert_eq!(form.error.as_deref(), Some("That name is already used"));

    // Another name: the import becomes a second graph, and it is the open one.
    h.type_text(&format!(
        "{PASSWORD}\t\x08\x08\x08\x08\x08\x08\x08\x08Notes\n"
    ));
    let editor = h.editor();
    let names: Vec<&str> = editor.graphs.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(
        (editor.graph.name.as_str(), names),
        ("Notes", vec!["Notes", "Personal"])
    );

    // It is the graph that opens next time, and nothing is imported twice.
    let mut h = Harness::start(h.quit());
    h.type_text(&format!("{PASSWORD}\n"));
    assert_eq!(h.editor().graph.name, "Notes");
    assert_eq!(h.editor().graphs.len(), 2);
}

#[test]
fn a_file_that_cannot_be_imported_changes_nothing() {
    // A new database is not created.
    let mut h = Harness::importing(Harness::new_path(), Some(export("db-human.edn")));
    h.type_text(&format!("{PASSWORD}\t{PASSWORD}\t\n"));
    let Screen::Database(form) = &h.app.screen else {
        panic!("the form stays")
    };
    let error = form.error.clone().unwrap_or_default();
    assert!(
        error.contains("This is a Logseq DB-graph export"),
        "{error}"
    );
    assert!(!h.path.exists());

    // An existing database opens as it was, and says why.
    for (file, problem) in [
        ("missing.edn", "missing.edn: no such file"),
        ("db-human.edn", "This is a Logseq DB-graph export"),
    ] {
        let mut made = Harness::in_editor();
        made.ctrl('q');
        let mut h = Harness::importing(made.quit(), Some(export(file)));
        h.type_text(&format!("{PASSWORD}\n"));
        let editor = h.editor();
        let alert = editor.alert.clone().unwrap_or_default();
        assert!(alert.contains(problem), "{alert}");
        assert_eq!(editor.graph.name, "Personal");
        assert_eq!(editor.graphs.len(), 1);
    }
}

/// The text of the open page's own blocks.
fn own(h: &Harness) -> String {
    h.sections().remove(0)
}

#[test]
fn blocks_are_typed_without_markers() {
    let mut h = Harness::in_editor();
    // Enter: a new block. Tab: under the block above. Shift+Enter: a new
    // line in the same block. Shift+Tab: back out.
    h.type_text("standup\n\task [[Alice]]");
    h.with(KeyModifiers::SHIFT, KeyCode::Enter);
    h.type_text("about rent\n");
    h.key(KeyCode::BackTab);
    h.type_text("milk");
    assert_eq!(
        own(&h),
        "- standup\n  - ask [[Alice]]\n    about rent\n- milk"
    );

    // Enter breaks a block at the cursor. Selected text goes first.
    let texts = |h: &Harness| -> Vec<String> {
        let rows = h.editor().sections[0].rows[2..].iter();
        rows.map(|row| row.text.clone()).collect()
    };
    h.key(KeyCode::Left);
    h.with(KeyModifiers::SHIFT, KeyCode::Left);
    h.type_text("\n");
    assert_eq!(texts(&h), ["mi", "k"]);
    h.ctrl('z');
    h.ctrl('z');
    assert_eq!(texts(&h), ["milk"]);
    // At the start, an empty block goes above. The cursor stays with the text.
    h.key(KeyCode::Home);
    h.type_text("\noat");
    assert_eq!(texts(&h), ["", "oatmilk"]);
    h.ctrl('z');
    h.ctrl('z');
    // At the end, it goes below.
    h.key(KeyCode::End);
    h.type_text("\neggs");
    assert_eq!(
        own(&h),
        "- standup\n  - ask [[Alice]]\n    about rent\n- milk\n- eggs"
    );

    // Up and Down walk lines, then blocks. On a block with children, Enter
    // at the end opens its first child: the row right below.
    for _ in 0..4 {
        h.key(KeyCode::Up);
    }
    assert_eq!(h.editor().cursor.row, 0);
    h.key(KeyCode::End);
    h.type_text("\nfirst");
    assert!(own(&h).starts_with("- standup\n  - first\n  - ask [[Alice]]\n    about rent"));

    // `- ` at the start of a line starts a block there too; `-x` is text.
    h.ctrl('j'); // a new line, for terminals that can't tell Shift+Enter
    h.type_text("- second");
    h.with(KeyModifiers::ALT, KeyCode::Enter);
    h.type_text("-third");
    assert!(own(&h).starts_with("- standup\n  - first\n  - second\n    -third\n  - ask"));

    // Backspace at the start of a block joins it to the one above; Delete
    // at the end of a block pulls the next one in.
    h.ctrl('a');
    h.key(KeyCode::Up);
    h.key(KeyCode::Home);
    h.key(KeyCode::Backspace);
    assert!(own(&h).starts_with("- standup\n  - firstsecond\n    -third\n  - ask"));
    h.key(KeyCode::Down);
    h.key(KeyCode::End);
    h.key(KeyCode::Delete);
    assert!(
        own(&h).starts_with("- standup\n  - firstsecond\n    -thirdask [[Alice]]\n    about rent")
    );

    // Select inside a block, copy, paste.
    h.key(KeyCode::Home);
    for _ in 0..6 {
        h.with(KeyModifiers::SHIFT, KeyCode::Right);
    }
    h.ctrl('c');
    h.key(KeyCode::End);
    h.ctrl('y');
    assert!(own(&h).contains("-thirdask [[Alice]]-third\n"));
    h.with(KeyModifiers::SHIFT, KeyCode::Home);
    h.type_text("x"); // typing replaces the selection
    assert!(own(&h).contains("- firstsecond\n    x\n    about rent"));

    // Text pasted into the terminal: lines stay in the block, `- ` lines are blocks.
    let before = own(&h);
    h.send(Event::Paste("1\n2\n- b\n  - c".into()));
    assert_eq!(
        own(&h),
        before.replace(
            "    x\n    about rent",
            "    x1\n    2\n    about rent\n  - b\n    - c"
        )
    );

    // What is stored is what is shown.
    let shown = own(&h);
    h.open("2026-12-05");
    h.open(TODAY);
    assert_eq!(own(&h), shown);
}

#[test]
fn ctrl_c_copies_a_reference_to_the_block() {
    // The ids the references in a block point at.
    let points_at = |h: &Harness, section: usize, row: usize| -> Vec<Uuid> {
        let refs = lv_core::block_refs(&h.editor().sections[section].rows[row].text);
        refs.into_iter().map(|r| r.id).collect()
    };
    let mut h = Harness::in_editor();
    h.type_text("buy milk [[Alice]]\nsee ");
    h.key(KeyCode::Up);
    let milk = h.editor().sections[0].rows[0].id;
    h.ctrl('c');
    assert!(h.screen().contains("Copied a reference to this block"));
    h.key(KeyCode::Down);
    h.key(KeyCode::End);
    h.ctrl('y');
    assert_eq!(points_at(&h, 0, 1), [milk]);

    // Neither an empty block nor Ctrl-X replaces what was copied.
    h.type_text("\n");
    h.ctrl('c');
    assert!(h.screen().contains("An empty block can't be referred to"));
    h.type_text("and ");
    h.ctrl('x');
    h.ctrl('y');
    assert_eq!(points_at(&h, 0, 2), [milk]);

    // It is stored. In a linked reference it is the linked block that is
    // copied, and it has the same id there.
    h.open("Alice");
    h.type_text("from Alice: ");
    h.key(KeyCode::Down);
    assert_eq!(h.editor().cursor.section, 1);
    h.ctrl('c');
    h.key(KeyCode::Up);
    h.key(KeyCode::End);
    h.ctrl('y');
    h.open(TODAY);
    assert_eq!(h.editor().sections[0].rows[0].id, milk);
    assert_eq!(points_at(&h, 0, 1), [milk]);
    h.open("Alice");
    assert_eq!(points_at(&h, 0, 0), [milk]);

    // Another graph starts with nothing to paste.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('g'));
    h.key(KeyCode::Down);
    h.key(KeyCode::Enter);
    h.type_text("Work\n");
    assert_eq!(h.editor().graph.name, "Work");
    h.ctrl('y');
    assert_eq!(h.sections(), [""]);
}

#[test]
fn undo_and_redo_cover_the_page_and_outlive_leaving_it() {
    let mut h = Harness::in_editor();
    h.type_text("one");
    h.wait_for_save(); // a pause ends the run of typing
    h.type_text(" two\nthree");

    // A run of typing is one step; so is the new block.
    h.ctrl('z');
    assert_eq!((own(&h).as_str(), h.editor().cursor.row), ("- one two", 1));
    h.ctrl('z');
    assert_eq!((own(&h).as_str(), h.editor().cursor.row), ("- one two", 0));
    h.ctrl('z');
    assert_eq!(own(&h), "- one");
    h.ctrl('r');
    h.ctrl('r');
    h.ctrl('r');
    h.ctrl('r'); // nothing more to redo
    assert_eq!(own(&h), "- one two\n- three");

    // The steps are still there after going to another page and back, and
    // so is the cursor.
    h.type_text("!");
    let cursor = h.editor().cursor;
    h.open("2026-12-05");
    h.open(TODAY);
    assert_eq!(h.editor().cursor, cursor);
    for _ in 0..3 {
        h.ctrl('z');
    }
    assert_eq!((own(&h).as_str(), h.editor().cursor.row), ("- one two", 0));
    h.type_text(" [[Bob]]"); // a new edit: nothing left to redo
    h.ctrl('r');
    assert_eq!(own(&h), "- one two [[Bob]]");

    // What undo put back is what is stored.
    h.open("Bob");
    assert_eq!(h.sections(), ["", "- one two [[Bob]]"]);

    // Changed from another page (here through a linked reference): the
    // steps no longer fit, so they are dropped, not guessed at.
    h.key(KeyCode::Down);
    h.type_text("see ");
    h.open(TODAY);
    h.ctrl('z');
    assert_eq!(own(&h), "- see one two [[Bob]]");
    let alert = h.editor().alert.clone().unwrap_or_default();
    assert!(alert.contains("changed from another page"), "{alert}");

    // The edit made through the linked reference is undone where it was made.
    h.open("Bob");
    h.ctrl('z');
    assert_eq!(h.sections(), ["", "- one two [[Bob]]"]);
    h.open(TODAY);
    assert_eq!(own(&h), "- one two [[Bob]]");

    // A line that is only `-` is stored as an empty block. That is not
    // "changed from another page": undo still works after coming back.
    h.with(KeyModifiers::SHIFT, KeyCode::Enter);
    h.type_text("-");
    h.open("Bob");
    h.open(TODAY);
    // Cmd+Z and Cmd+Shift+Z always work too, where the terminal sends them.
    let last = |h: &Harness| h.editor().sections[0].rows.last().unwrap().text.clone();
    h.with(KeyModifiers::SUPER, KeyCode::Char('z'));
    assert_eq!(last(&h), "\n");
    h.with(
        KeyModifiers::SUPER | KeyModifiers::SHIFT,
        KeyCode::Char('z'),
    );
    assert_eq!(last(&h), "\n-");
    // A Cmd key that does nothing is not typed as its letter.
    h.with(KeyModifiers::SUPER, KeyCode::Char('w'));
    assert_eq!(last(&h), "\n-");
}

#[test]
fn pages_open_where_you_write_next() {
    let mut h = Harness::in_editor();
    h.type_text("yesterday's [[Plan]]\nmore");
    h.open("Plan");
    // A page opens on its first block.
    assert_eq!(h.editor().cursor, Place::default());
    h.type_text("step one");
    h.ctrl('q');

    // A journal opens in a new empty block at its end, ready to write.
    let mut h = Harness::start(h.quit());
    h.type_text(&format!("{PASSWORD}\n"));
    assert_eq!(h.editor().sections[0].rows.len(), 3);
    assert_eq!(h.editor().cursor.row, 2);
    h.type_text("today");
    assert_eq!(own(&h), "- yesterday's [[Plan]]\n- more\n- today");
    // An empty block at the end is not stored.
    h.type_text("\n\n");
    h.wait_for_save();
    h.open("Plan");
    h.open(TODAY);
    assert_eq!(own(&h), "- yesterday's [[Plan]]\n- more\n- today");
}

#[test]
fn long_blocks_wrap_or_scroll() {
    let mut h = Harness::in_editor();
    h.send(Event::Resize(60, 12));
    let long = "alpha beta gamma delta epsilon zeta eta theta iota kappa";
    h.type_text(&format!("{long}\nshort"));
    let rows = |h: &Harness| -> Vec<String> {
        let screen = h.screen_at(60, 12);
        let page = screen
            .lines()
            .map(|line| line.chars().skip(14).take(30).collect::<String>());
        page.filter(|line| line.starts_with("│ "))
            .map(|line| line.trim_end().to_string())
            .collect()
    };
    // The page area is 31 columns: 25 for a block's text.
    assert_eq!(
        rows(&h),
        [
            "│ - alpha beta gamma delta",
            "│   epsilon zeta eta theta",
            "│   iota kappa",
            "│ - short"
        ]
    );

    // Up and Down move by the rows you see.
    h.key(KeyCode::Up);
    h.key(KeyCode::Up);
    h.key(KeyCode::Home);
    let at = h.editor().cursor;
    assert_eq!((at.row, &long[at.at..at.at + 7]), (0, "epsilon"));

    // Options (o in NAV): no wrapping for other blocks, then for this one.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('o'));
    assert!(h.screen_at(60, 12).contains("Wrap blocks"));
    h.key(KeyCode::Right);
    h.key(KeyCode::Esc);
    h.key(KeyCode::Enter);
    h.key(KeyCode::Down);
    h.key(KeyCode::Down);
    assert_eq!(rows(&h), ["│ - alpha beta gamma delta e…", "│ - short"]);
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('o'));
    h.key(KeyCode::Down);
    h.key(KeyCode::Left);
    h.key(KeyCode::Esc);
    h.key(KeyCode::Enter);
    h.key(KeyCode::Up);
    h.key(KeyCode::End);
    // One row, scrolled sideways to keep the cursor in view.
    assert_eq!(
        rows(&h),
        [
            format!("│ - {}", &long[long.len() - 24..]),
            "│ - short".into()
        ]
    );
    assert!(!h.editor().wrap.blocks && !h.editor().wrap.focused_block);

    // A name too long for its box is cut, or continues below when titles wrap.
    h.type_text("\n[[A page with a very long name that does not fit]]");
    h.follow();
    assert!(
        h.screen_at(60, 12)
            .contains("┌ A page with a very long na… ┐")
    );
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('o'));
    h.key(KeyCode::Down);
    h.key(KeyCode::Down);
    h.key(KeyCode::Right);
    h.key(KeyCode::Esc);
    assert!(
        h.screen_at(60, 12)
            .contains("┌ A page with a very long  ───┐")
    );
    assert_eq!(rows(&h)[0], "│ name that does not fit");
    assert!(h.screen_at(60, 12).contains("│▶ # A page w…│"));

    // The pages list: `# ` before each name; a long name is cut, or wraps.
    h.key(KeyCode::Char('o'));
    for _ in 0..3 {
        h.key(KeyCode::Down);
    }
    h.key(KeyCode::Right);
    h.key(KeyCode::Esc);
    let screen = h.screen_at(60, 12);
    assert!(screen.contains("│▶ # A page   │") && screen.contains("│    with a   │"));
    // A short list still shows the open page, and starts at a whole name.
    h.key(KeyCode::Enter);
    h.type_text("[[Zz]]");
    h.follow();
    // On so few rows a message covers the list until it goes.
    while h.editor().alert.is_some() {
        h.send(Event::Tick);
    }
    let screen = h.screen_at(60, 5);
    assert!(screen.contains("│▶ # Zz       │"), "{screen}");
    assert!(!screen.contains("fit"), "{screen}");
}

#[test]
fn options_change_settings_and_keep_your_file() {
    let mut h = Harness::in_editor();
    let mine = "# my settings\n[theme]\naccent = \"red\" # loud\n";
    std::fs::write(h.config_file(), mine).unwrap();
    h.app.config = Config::parse(mine).unwrap();
    let file = |h: &Harness| std::fs::read_to_string(h.config_file()).unwrap();

    // In EDIT, o is a letter. In NAV it opens the options.
    h.type_text("o");
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('o'));
    let screen = h.screen();
    for expected in ["Options", "Wrap titles", "Accent colour", "red", "Ctrl-Z"] {
        assert!(
            screen.contains(expected),
            "missing {expected:?} in:\n{screen}"
        );
    }

    // A change is applied and written at once; the rest of the file stays.
    h.key(KeyCode::Down);
    h.key(KeyCode::Down);
    h.key(KeyCode::Right);
    assert!(h.editor().wrap.titles);
    assert_eq!(file(&h), format!("{mine}\n[wrap]\ntitles = true\n"));
    h.find("config.toml updated");
    for _ in 0..3 {
        h.key(KeyCode::Down);
    }
    h.key(KeyCode::Right);
    assert!(file(&h).contains("accent = \"green\" # loud\n"));

    // A key: Enter, then the key. One that is taken is refused.
    for _ in 0..5 {
        h.key(KeyCode::Down);
    }
    h.key(KeyCode::Enter);
    h.ctrl('t');
    assert!(h.screen().contains("Ctrl-T is already used"));
    h.key(KeyCode::Enter);
    h.ctrl('r');
    assert!(h.screen().contains("Ctrl-R is already used"));
    // Cmd keys can be set too, with Shift if wanted.
    h.key(KeyCode::Enter);
    h.with(
        KeyModifiers::SUPER | KeyModifiers::SHIFT,
        KeyCode::Char('y'),
    );
    assert!(file(&h).ends_with("undo = \"cmd-shift-y\"\n"));
    assert!(h.screen().contains("Cmd-Shift-Y"));
    h.key(KeyCode::Enter);
    h.with(KeyModifiers::ALT, KeyCode::Char('u'));
    assert!(file(&h).ends_with("\n[keys]\nundo = \"alt-u\"\n"));
    assert_eq!(Config::parse(&file(&h)).unwrap(), h.app.config);

    // The new key works right away.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Enter);
    h.type_text("ops");
    h.with(KeyModifiers::ALT, KeyCode::Char('u'));
    assert_eq!(own(&h), "- o");

    // A file with a mistake is not written over: the change still applies here.
    std::fs::write(h.config_file(), "[theme\n").unwrap();
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('o'));
    h.key(KeyCode::Right);
    h.key(KeyCode::Esc);
    assert!(!h.editor().wrap.blocks);
    assert_eq!(file(&h), "[theme\n");
    let alert = h.editor().alert.clone().unwrap_or_default();
    assert!(alert.contains("config.toml has a mistake"), "{alert}");
}

#[test]
fn the_editing_keys_can_be_changed() {
    let mut h = Harness::in_editor();
    h.type_text("ab");
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('o'));
    let select = |h: &mut Harness, name: &str| {
        while !h.screen_at(80, 12).contains(&format!("▸ {name}")) {
            let before = h.screen_at(80, 12);
            h.key(KeyCode::Down);
            // On a short screen too, the selected row is on it.
            assert_ne!(h.screen_at(80, 12), before);
        }
    };
    select(&mut h, "Copy key");
    h.key(KeyCode::Enter);
    h.ctrl('y');
    assert!(h.screen().contains("Ctrl-Y is already used"));
    h.key(KeyCode::Enter);
    h.with(KeyModifiers::ALT, KeyCode::Char('c'));
    // Ctrl-C is free now.
    select(&mut h, "Cut key");
    h.key(KeyCode::Enter);
    h.ctrl('c');
    // A key that is set comes before the built-in Cmd+Z.
    select(&mut h, "Paste key");
    h.key(KeyCode::Enter);
    h.with(KeyModifiers::SUPER, KeyCode::Char('z'));
    let file = std::fs::read_to_string(h.config_file()).unwrap();
    for line in ["copy = \"alt-c\"", "cut = \"ctrl-c\"", "paste = \"cmd-z\""] {
        assert!(file.contains(line), "{file}");
    }
    assert_eq!(Config::parse(&file).unwrap(), h.app.config);

    // The keys that open things too, `]` included.
    select(&mut h, "Open link key");
    h.key(KeyCode::Enter);
    h.with(KeyModifiers::ALT, KeyCode::Char(']'));
    select(&mut h, "Back key");
    h.key(KeyCode::Enter);
    h.ctrl('5');
    assert!(h.screen().contains("Ctrl-]"));
    let file = std::fs::read_to_string(h.config_file()).unwrap();
    assert!(file.contains("open_link = \"alt-]\"") && file.contains("back = \"ctrl-]\""));
    assert_eq!(Config::parse(&file).unwrap(), h.app.config);

    // They work at once, and the old keys do nothing.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Enter);
    h.with(KeyModifiers::SHIFT, KeyCode::Left);
    h.with(KeyModifiers::ALT, KeyCode::Char('c'));
    h.key(KeyCode::End);
    h.with(KeyModifiers::SUPER, KeyCode::Char('z'));
    assert_eq!(own(&h), "- abb");
    h.ctrl('y');
    h.with(KeyModifiers::SHIFT, KeyCode::Home);
    h.ctrl('x');
    assert_eq!(own(&h), "- abb");
    h.ctrl('c');
    assert_eq!(own(&h), "");
    h.with(KeyModifiers::SUPER, KeyCode::Char('z'));
    assert_eq!(own(&h), "- abb");
    h.type_text(" [[Alice]]");
    h.with(KeyModifiers::ALT, KeyCode::Char(']'));
    h.key(KeyCode::Enter);
    assert_eq!(h.editor().page, "Alice");
    h.ctrl(']');
    assert_eq!(h.editor().page, TODAY);
}

/// Whether a block view is open, and the text in the first box.
fn opened(h: &Harness) -> (bool, String) {
    (h.editor().block_view, own(h))
}

/// Whether the character at this place of the screen is underlined.
fn underlined(h: &Harness, at: (u16, u16)) -> bool {
    has_style(h, at, ratatui::style::Modifier::UNDERLINED)
}

fn has_style(h: &Harness, (x, y): (u16, u16), style: ratatui::style::Modifier) -> bool {
    let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
    terminal.draw(|frame| ui::render(&h.app, frame)).unwrap();
    let cell = &terminal.backend().buffer()[(x, y)];
    cell.modifier.contains(style)
}

#[test]
fn a_block_reference_shows_its_target_and_opens_it() {
    // A graph exported by Logseq. The 25th has a reference to a block of the 6th.
    const REF: &str = "((6b15846e-7042-4fae-a3b3-ab01d6725f89))";
    let mut h = Harness::importing(Harness::new_path(), Some(export("inter-block-links.edn")));
    h.type_text(&format!("{PASSWORD}\t{PASSWORD}\t\n"));
    h.type_text("[[2026-12-25");
    h.key(KeyCode::Esc);
    h.type_text("]]");
    h.follow();
    assert_eq!(h.editor().page, "2026-12-25");

    // Shown and underlined while the cursor is elsewhere; as written with it.
    h.key(KeyCode::Up);
    assert!(h.screen().contains("((6b15846e"));
    h.key(KeyCode::Down);
    let (x, y, _) = h.find("reference here - ");
    assert!(!underlined(&h, (x, y)));
    let (x, y, _) = h.find("[[p2]] page 2");
    assert!(underlined(&h, (x, y)) && underlined(&h, (x + 12, y)));

    // All 40 columns are one link, the page link in it too, and the space
    // around the text. Ctrl-O goes back.
    assert!(underlined(&h, (x - 1, y)) && !underlined(&h, (x - 14, y)));
    h.right_click_on("[[p2]] page 2", 3);
    h.key(KeyCode::Esc);
    h.right_click_on(" [[p2]] page 2", 0);
    h.key(KeyCode::Enter);
    assert_eq!(opened(&h), (true, "- [[p2]] page 2".into()));
    assert_eq!(h.editor().page, TODAY);
    // An edited target shows its new text.
    h.key(KeyCode::End);
    h.type_text("!");
    h.ctrl('o');
    assert_eq!(h.editor().page, "2026-12-25");
    h.key(KeyCode::Down);
    assert!(h.screen().contains("[[p2]] page 2!"));
    // Text beside it still takes the cursor.
    h.click_on("will link", 0);
    assert_eq!(h.editor().cursor.at, 2);
    // With the key, from anywhere in the block.
    h.follow();
    assert_eq!(opened(&h), (true, "- [[p2]] page 2!".into()));

    // Deleted: dim, as written. It can't be opened, and you stay.
    h.key(KeyCode::End);
    h.with(KeyModifiers::SHIFT, KeyCode::Home);
    h.key(KeyCode::Backspace);
    h.ctrl('o');
    h.key(KeyCode::PageDown);
    let (x, y, color) = h.find("((6b15846e");
    assert_eq!(color, h.app.config.border);
    assert!(!underlined(&h, (x, y)));
    h.mouse(MouseEventKind::Down(MouseButton::Right), x + 3, y);
    h.key(KeyCode::Enter);
    assert_eq!(h.editor().page, "2026-12-25");
    assert!(h.screen().contains("That no longer exists"));
    assert!(own(&h).contains(REF));
}

#[test]
fn only_the_block_being_edited_is_drawn_for_writing() {
    // A reference is written in today's journal, with the cursor after it.
    let mut h = Harness::in_editor();
    h.type_text("milk\nx [[Alice]] ");
    h.key(KeyCode::PageUp);
    h.ctrl('c');
    h.key(KeyCode::Down);
    h.key(KeyCode::PageDown);
    h.key(KeyCode::End);
    h.ctrl('y');
    h.wait_for_save();
    let written = |h: &Harness| h.screen().contains("((");
    let cursor = h.editor().cursor;
    assert!(written(&h));

    // Moving around, it is text: here, and after another journal and back.
    h.key(KeyCode::Esc);
    assert!(!written(&h) && h.screen().contains(" milk "));
    h.key(KeyCode::Left);
    h.key(KeyCode::Down);
    assert_ne!(h.editor().page, TODAY);
    h.key(KeyCode::Up);
    assert_eq!(h.editor().page, TODAY);
    assert!(!written(&h));
    // A click beside it finds the right character, and starts writing.
    h.click_on("x [[", 0);
    assert_eq!((h.editor().cursor.at, written(&h)), (0, true));
    h.key(KeyCode::PageDown);
    h.key(KeyCode::End);
    assert_eq!(h.editor().cursor, cursor);
    h.key(KeyCode::Esc);
    h.right_click_on("   milk ", 4);
    h.key(KeyCode::Enter);
    assert!(h.editor().block_view);
    h.key(KeyCode::Enter);
    h.ctrl('o');
    // Back in EDIT, the cursor is really there.
    assert_eq!((h.editor().cursor, written(&h)), (cursor, true));
    h.key(KeyCode::Esc);
    h.key(KeyCode::Enter);
    assert_eq!((h.editor().cursor, written(&h)), (cursor, true));

    // A finished block is dim as soon as you stop writing in it.
    h.type_text("\nDONE call");
    let dim = h.app.config.border;
    assert_ne!(h.find("DONE call").2, dim);
    h.key(KeyCode::Esc);
    assert_eq!(h.find("DONE call").2, dim);
    h.key(KeyCode::Enter);
    assert_ne!(h.find("DONE call").2, dim);

    // Selected text is marked only while writing. The selection stays.
    let marked = |h: &Harness| {
        let (x, y, _) = h.find("call");
        has_style(h, (x, y), ratatui::style::Modifier::REVERSED)
    };
    for _ in 0..4 {
        h.with(KeyModifiers::SHIFT, KeyCode::Left);
    }
    assert!(marked(&h));
    h.key(KeyCode::Esc);
    assert!(!marked(&h));
    h.key(KeyCode::Enter);
    assert!(marked(&h));
}

#[test]
fn a_block_drawn_for_reading_keeps_its_place_on_screen() {
    // Not wrapped, a long block follows the cursor sideways only in EDIT.
    let mut h = Harness::in_editor();
    let mut config = h.app.config.clone();
    config.wrap.focused_block = false;
    config.wrap.blocks = false;
    if let Screen::Editor(editor) = &mut h.app.screen {
        editor.apply(&config);
    }
    h.type_text(&format!("start {}end", "word ".repeat(20)));
    assert!(h.screen().contains("end") && !h.screen().contains("start"));
    h.key(KeyCode::Esc);
    assert!(h.screen().contains("- start word") && h.screen().contains('…'));

    // The rows below a reference don't move when it is drawn as text.
    let mut h = Harness::in_editor();
    h.type_text("milk\n");
    h.key(KeyCode::Up);
    h.ctrl('c');
    h.key(KeyCode::Down);
    h.type_text("buy ");
    h.ctrl('y');
    h.type_text(" and more words after it\nbelow");
    h.wait_for_save();
    let below = h.find("below");
    assert!(h.screen().contains(" milk ") && !h.screen().contains("(("));
    h.key(KeyCode::Up);
    assert!(h.screen().contains("(("));
    assert_eq!(h.find("below"), below);
    h.key(KeyCode::Esc);
    assert!(!h.screen().contains("(("));
    assert_eq!(h.find("below"), below);

    // The cursor is on the last row of a block that takes one row when it is
    // not edited: the page stays where it is, and doesn't go to its top.
    let mut h = Harness::in_editor();
    h.send(Event::Resize(80, 20));
    config.wrap.focused_block = true;
    if let Screen::Editor(editor) = &mut h.app.screen {
        editor.apply(&config);
    }
    h.type_text(&"filler\n".repeat(30));
    h.type_text(&format!("last {}", "word ".repeat(30)));
    h.key(KeyCode::Esc);
    let screen = h.screen();
    assert!(screen.contains("- last word"), "{screen}");
}

#[test]
fn an_undone_delete_fills_the_reference_in_again() {
    let mut h = Harness::in_editor();
    h.type_text("milk\n");
    h.key(KeyCode::Up);
    h.ctrl('c');
    h.key(KeyCode::Down);
    h.type_text("see ");
    h.ctrl('y');
    h.type_text("\n");
    h.wait_for_save();
    assert!(h.screen().contains(" milk "));
    h.key(KeyCode::PageUp);
    h.key(KeyCode::End);
    h.type_text("\x08\x08\x08\x08");
    h.wait_for_save();
    assert!(h.screen().contains("((") && !h.screen().contains("milk"));
    h.ctrl('z');
    h.wait_for_save();
    assert!(h.screen().contains(" milk "));
}

/// The box of links: how many there are, and which is chosen.
fn link_box(h: &Harness) -> Option<(usize, usize)> {
    match &h.editor().popup {
        Some(Popup::Links { links, selected }) => Some((links.len(), *selected)),
        _ => None,
    }
}

#[test]
fn every_link_of_a_block_is_offered_in_one_box() {
    let mut h = Harness::in_editor();
    h.send(Event::Resize(80, 20));
    h.type_text("milk is long enough to need more than three rows of the box, ");
    h.type_text("which has room for forty-eight columns, so that the rest of it ");
    h.type_text("is cut off with three dots at the end of the third row THE END\n");
    h.ctrl(']');
    assert!(h.screen().contains("No link in this block"));
    h.key(KeyCode::PageUp);
    h.ctrl('c');
    h.key(KeyCode::PageDown);
    h.type_text("TODO [[Alice]] https://x.org/a#b, [[alice]] ");
    h.ctrl('y');
    h.wait_for_save();

    // The key, with the cursor right after the reference. Every link is in
    // it once, and the linked block shows three rows.
    h.ctrl('5');
    assert_eq!(link_box(&h), Some((4, 3)));
    let screen = h.screen();
    for row in [
        "  TODO ",
        "  Alice ",
        "  https://x.org/a#b ",
        "▸ milk is long",
        "web │",
    ] {
        assert!(screen.contains(row), "missing {row:?} in:\n{screen}");
    }
    assert!(screen.contains("is cut off with… "), "{screen}");
    // Esc closes it, and nothing has changed.
    let before = own(&h);
    h.key(KeyCode::Esc);
    assert_eq!((link_box(&h), own(&h)), (None, before));
    assert!(matches!(h.editor().mode, Mode::Edit));

    // On a short screen it scrolls: the chosen one is always there, whole.
    h.send(Event::Resize(80, 6));
    h.ctrl(']');
    let screen = h.screen_at(80, 6);
    assert!(
        screen.contains("▸ milk") && screen.contains('…'),
        "{screen}"
    );
    for expected in ["▸ https", "▸ Alice", "▸ TODO", "▸ TODO"] {
        h.key(KeyCode::Up);
        let screen = h.screen_at(80, 6);
        assert!(screen.contains(expected), "{screen}");
    }
    h.key(KeyCode::Enter);
    assert_eq!(h.editor().page, "TODO");

    // On the task's own page it says that it is open. The rest still opens.
    h.send(Event::Resize(80, 20));
    h.key(KeyCode::Down);
    assert_eq!(
        h.editor().cursor,
        Place {
            section: 1,
            row: 0,
            at: 0
        }
    );
    h.ctrl(']');
    assert_eq!(link_box(&h), Some((4, 0)));
    h.key(KeyCode::Enter);
    assert_eq!((link_box(&h), h.editor().page.as_str()), (None, "TODO"));
    assert!(h.screen().contains("This page is already open"));
    h.ctrl(']');
    for _ in 0..9 {
        h.key(KeyCode::Down);
    }
    h.key(KeyCode::Enter);
    assert!(h.editor().block_view);
}

#[test]
fn links_are_opened_with_the_mouse() {
    let mut h = Harness::in_editor();
    h.send(Event::Resize(80, 20));
    h.type_text("a [[Bob]] https://x.org b");
    // Beside a link the right button does nothing.
    for (text, into) in [
        ("a [[Bob", 0),
        ("[[Bob]] ", 7),
        ("x.org b", 9),
        ("Tasks", 0),
    ] {
        h.right_click_on(text, into);
        assert_eq!(link_box(&h), None, "{text}");
    }
    // A web address goes to the browser only after the answer.
    h.right_click_on("https", 0);
    assert_eq!((link_box(&h), h.web.len()), (Some((2, 1)), 0));
    h.key(KeyCode::Enter);
    assert_eq!(
        (link_box(&h), &h.web[..]),
        (None, &["https://x.org".to_string()][..])
    );

    // The wheel moves the choice. A click outside closes the box, a click on
    // its hint does nothing, a click on a row opens it.
    h.right_click_on("https", 0);
    h.mouse(MouseEventKind::ScrollUp, 1, 1);
    assert_eq!(link_box(&h), Some((2, 0)));
    h.click_on("Enter open", 0);
    assert_eq!(link_box(&h), Some((2, 0)));
    h.click(1, 1);
    assert_eq!((link_box(&h), h.editor().page.as_str()), (None, TODAY));
    h.right_click_on("https", 0);
    h.click_on("▸ https", 5);
    assert_eq!(h.web.len(), 2);

    // The left button only places the cursor, until the setting is on.
    h.click_on("[[Bob]]", 3);
    assert_eq!((link_box(&h), h.editor().cursor.at), (None, 5));
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('o'));
    while !h.screen().contains("▸ Left click asks to open") {
        h.key(KeyCode::Down);
    }
    h.key(KeyCode::Right);
    h.key(KeyCode::Esc);
    let file = std::fs::read_to_string(h.config_file()).unwrap();
    assert_eq!(file, "[mouse]\nleft_click_asks = true\n");
    assert_eq!(Config::parse(&file).unwrap(), h.app.config);
    h.click_on("a [[Bob", 0);
    assert_eq!((link_box(&h), h.editor().cursor.at), (None, 0));
    h.click_on("[[Bob]]", 3);
    assert_eq!(link_box(&h), Some((2, 0)));
    h.key(KeyCode::Enter);
    assert_eq!(h.editor().page, "Bob");
}

#[test]
fn a_reference_above_a_linked_block_is_filled_in() {
    let mut h = Harness::in_editor();
    h.type_text("milk\n");
    h.key(KeyCode::Up);
    h.ctrl('c');
    h.key(KeyCode::Down);
    h.type_text("list: ");
    h.ctrl('y');
    h.type_text("\n\tfor [[Alice]]");
    h.open("Alice");
    let (x, y, color) = h.find("list: ");
    assert_eq!(color, h.app.config.border);
    assert!(!underlined(&h, (x, y)) && underlined(&h, (x + 6, y)));
    h.right_click_on("milk", 1);
    h.key(KeyCode::Enter);
    assert_eq!(opened(&h), (true, "- milk".into()));
}

/// `[text]((…))`: only the text is drawn, and it opens a page or a block.
#[test]
fn a_link_can_have_its_own_text() {
    let mut h = Harness::in_editor();
    h.type_text("[[Tree pose]]\nkeep the tree foot off the knee\n");
    h.wait_for_save();
    let foot = h.editor().sections[0].rows[1].id;

    // Pages first, then blocks. With nothing typed, the hottest blocks.
    h.type_text("my [balance]((");
    assert!(h.screen().contains("▶ keep the tree"), "{}", h.screen());
    h.type_text("tree");
    let screen = h.screen();
    assert!(screen.contains("▶ Tree pose"), "{screen}");
    assert!(screen.contains("  keep the tree foot"), "{screen}");
    h.key(KeyCode::Enter);
    h.type_text(" and [the foot]((tree foot");
    h.key(KeyCode::Enter);
    let written = format!("my [balance]((Tree pose)) and [the foot](({foot}))");
    assert_eq!(h.editor().sections[0].rows[2].text, written);

    // Moving around, only the texts are there, underlined.
    h.key(KeyCode::Esc);
    let (x, y, _) = h.find("my balance and the foot");
    let lines: Vec<bool> = [0, 3, 9, 10, 15]
        .map(|at| underlined(&h, (x + at, y)))
        .into();
    assert_eq!(lines, [false, true, true, false, true]);

    // A click puts the cursor at the same letter of what is stored.
    h.click_on("the foot", 4);
    assert_eq!(h.editor().cursor.at, written.find("foot]").unwrap());
    h.key(KeyCode::Esc);
    h.right_click_on("the foot", 7);
    h.key(KeyCode::Enter);
    assert_eq!(
        opened(&h),
        (true, "- keep the tree foot off the knee".into())
    );
    h.key(KeyCode::Char('u'));
    h.right_click_on("balance", 0);
    h.key(KeyCode::Enter);
    assert_eq!(h.editor().page, "Tree pose");
    // It is a linked reference there, and is drawn the same.
    h.find("my balance and the foot");

    // Search shows the text too, and finds it by the name of the page.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('f'));
    h.type_text("my tree pose");
    h.find("my balance and the foot");
}

/// Files are added in the Mac app. Here their names are shown.
#[test]
fn a_file_is_shown_by_its_name() {
    let mut h = Harness::in_editor();
    h.type_text("first");
    h.wait_for_save();
    let from = h.path.with_extension("dropped");
    std::fs::write(&from, "plan").unwrap();
    let db = std::sync::Mutex::new(Db::open(&h.path, PASSWORD).unwrap());
    let graph = db.lock().unwrap().last_graph().unwrap().id;
    let file = lv_store::add_file(&db, graph, "Yoga plan.pdf", &from).unwrap();
    std::fs::remove_file(&from).unwrap();
    drop(db);
    let written = lv_core::file_ref_text(file);
    h.type_text(&format!("\nsee {written}\nlast"));

    // By name while the cursor is elsewhere, as written with it.
    h.wait_for_save();
    let (x, y, _) = h.find("Yoga plan.pdf");
    assert!(underlined(&h, (x, y)), "{}", h.screen());
    h.key(KeyCode::Up);
    // In this narrow window it takes two rows.
    let start = &written[..20];
    assert!(h.screen().contains(start), "{}", h.screen());
    h.key(KeyCode::Down);

    // `((file:` offers files, each with its day. Enter writes the reference.
    h.type_text(" ((file:");
    let day = log_vault::suggest::day_added(
        &Db::open(&h.path, PASSWORD).unwrap().files(graph).unwrap()[0],
    );
    assert!(h.screen().contains("▶ Yoga plan.pdf"), "{}", h.screen());
    let (_, _, color) = h.find(&day);
    assert_eq!(color, h.app.config.border);
    h.type_text("x");
    assert!(!h.screen().contains(&day), "{}", h.screen());
    h.type_text("\x08pl");
    h.key(KeyCode::Enter);
    let rows = &h.editor().sections[0].rows;
    assert!(rows.last().unwrap().text.ends_with(&format!(" {written}")));
    h.ctrl('z');
    for _ in 0.." ((file:pl".len() {
        h.key(KeyCode::Backspace);
    }

    // Search finds the block by it.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('f'));
    h.type_text("yoga plan");
    assert!(h.screen().contains("see Yoga plan.pdf"), "{}", h.screen());
    h.key(KeyCode::Esc);

    // Deleted, it is shown as written, dim.
    let mut db = Db::open(&h.path, PASSWORD).unwrap();
    db.delete_file(graph, file).unwrap();
    drop(db);
    let h = h.restarted();
    let (_, _, color) = h.find(start);
    assert_eq!(color, h.app.config.border);
}

/// A small Logseq graph: `practice.edn`, and `assets` with an image, a PDF
/// and a table.
const GRAPH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../lv-import/tests/graph");

/// That graph, imported into a new database.
fn practice() -> Harness {
    let file = format!("{GRAPH}/practice.edn");
    let mut h = Harness::importing(Harness::new_path(), Some(file));
    h.type_text(&format!("{PASSWORD}\t{PASSWORD}\t\n"));
    h
}

/// The stored files of the open graph, by name.
fn stored_files(h: &Harness) -> Vec<lv_store::FileInfo> {
    let db = Db::open(&h.path, PASSWORD).unwrap();
    let mut files = db.files(h.editor().graph.id).unwrap();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files
}

/// The reference to the stored file called `name`.
fn file_link(h: &Harness, name: &str) -> String {
    let files = stored_files(h);
    let file = files.iter().find(|file| file.name == name).unwrap();
    lv_core::file_ref_text(file.id)
}

/// Links to files in `assets` come in as references, and the files with them.
#[test]
fn an_import_stores_the_files_it_links_to() {
    let mut h = practice();
    assert_eq!(
        h.editor().alert.as_deref(),
        Some("Imported 2 pages, 5 blocks, 3 files into \"practice\", 1 file not found")
    );
    // Under the names they had. The picture, linked twice, is one file.
    let sizes = |name: &str| std::fs::metadata(format!("{GRAPH}/assets/{name}")).unwrap();
    let size = |name: &str| i64::try_from(sizes(name).len()).unwrap();
    let files = stored_files(&h);
    let files: Vec<_> = files.iter().map(|f| (&*f.name, f.size, f.blocks)).collect();
    assert_eq!(
        files,
        [
            ("breath.csv", size("breath_1796515200002_0.csv"), 1),
            ("tree-pose.png", size("tree-pose_1796515200000_0.png"), 2),
            ("week_plan.pdf", size("week_plan_1796515200001_0.pdf"), 1),
        ]
    );
    let [breath, tree, plan] =
        ["breath.csv", "tree-pose.png", "week_plan.pdf"].map(|name| file_link(&h, name));
    // What is not there, and what is in code, stays as it was written.
    let journal = format!(
        "- Tree pose today [tree-pose.png]{tree} calm\n\
         - the plan: [week plan]{plan} and {breath}\n\
         - lost ![old.jpg](../assets/old_1796515200003_0.jpg)\n\
         - written like `![a](../assets/tree-pose_1796515200000_0.png)`"
    );
    assert_eq!(h.sections()[0], journal);

    // On screen: the text of a link, or the name of the file.
    h.key(KeyCode::Esc);
    h.find("Tree pose today tree-pose.png calm");
    for text in ["tree-pose.png calm", "week plan and", "breath.csv"] {
        let (x, y, _) = h.find(text);
        assert!(underlined(&h, (x, y)), "{text}");
    }

    // They are found by name, also through the text of a link.
    h.key(KeyCode::Char('f'));
    h.type_text("week_plan");
    h.find("the plan: week plan and breath.csv");
    h.key(KeyCode::Esc);
    h.open("Tree pose");
    assert_eq!(
        h.sections()[0],
        format!("- same picture again [slow breath]{tree}")
    );
    h.key(KeyCode::Esc);
    h.find("same picture again slow breath");

    // Opening, changing and saving a page keeps the links whole.
    h.key(KeyCode::Enter);
    h.key(KeyCode::End);
    h.type_text(", and once more");
    h.wait_for_save();
    let h = h.restarted();
    assert_eq!(stored_files(&h)[1].blocks, 2);
}

/// Without the folder `assets` beside it, an export still comes in.
#[test]
fn an_import_without_its_files_keeps_the_links_as_written() {
    let folder = Harness::new_path().with_extension("graph");
    std::fs::create_dir(&folder).unwrap();
    let file = folder.join("practice.edn");
    std::fs::copy(format!("{GRAPH}/practice.edn"), &file).unwrap();
    // A folder is not a file.
    std::fs::create_dir_all(folder.join("assets/breath_1796515200002_0.csv")).unwrap();
    // Into a database that exists.
    let mut made = Harness::in_editor();
    made.ctrl('q');
    let file = file.to_string_lossy().into_owned();
    let mut h = Harness::importing(made.quit(), Some(file));
    h.type_text(&format!("{PASSWORD}\n"));
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(
        h.editor().alert.as_deref(),
        Some("Imported 2 pages, 5 blocks into \"practice\", 4 files not found")
    );
    assert_eq!(stored_files(&h), []);
    let first = "- Tree pose today \
        ![tree-pose.png](../assets/tree-pose_1796515200000_0.png){:height 120, :width 160} calm\n";
    assert!(h.sections()[0].starts_with(first), "{}", h.sections()[0]);
}

/// `[text]((file:id))`: written with the list of files, drawn as the text.
#[test]
fn a_link_to_a_file_can_have_its_own_text() {
    let mut h = practice();
    let plan = file_link(&h, "week_plan.pdf");
    h.type_text("\nbefore class: [my plan]((file:");
    // Every file is offered, each with its day. The most linked comes first.
    let Some(Offers::Files(files)) = h.editor().suggest.as_ref().map(|s| &s.offers) else {
        panic!("no files offered:\n{}", h.screen())
    };
    assert_eq!(files.len(), 3);
    assert_eq!(files[0].name, "tree-pose.png");
    h.type_text("plan");
    h.find("▶ week_plan.pdf");
    h.key(KeyCode::Enter);
    h.type_text(", then rest");
    let written = format!("before class: [my plan]{plan}, then rest");
    let last = |h: &Harness| h.editor().sections[0].rows.last().unwrap().text.clone();
    assert_eq!(last(&h), written);

    // The block being written in shows it whole. Elsewhere, only the text.
    assert!(!h.screen().contains("my plan, then"), "{}", h.screen());
    h.key(KeyCode::Esc);
    let (x, y, _) = h.find("my plan, then rest");
    assert!(underlined(&h, (x, y)) && !underlined(&h, (x + 7, y)));
    // A click after it lands after the whole link.
    h.click_on("my plan, then rest", 9);
    assert_eq!(h.editor().cursor.at, written.find("then").unwrap());

    // Cut in the middle, and undone, it is that link again.
    h.ctrl('a');
    h.ctrl('k');
    assert_ne!(last(&h), written);
    h.ctrl('z');
    assert_eq!(last(&h), written);
    h.wait_for_save();
    assert_eq!(stored_files(&h)[2].blocks, 2);

    // A link to a file is not one the box can open.
    h.ctrl(']');
    assert!(h.editor().popup.is_none());

    // Deleted, the text stays, dim. The file stays gone after a restart.
    let id = lv_core::file_refs(&plan)[0].id;
    let mut db = Db::open(&h.path, PASSWORD).unwrap();
    db.delete_file(h.editor().graph.id, id).unwrap();
    drop(db);
    let mut h = h.restarted();
    h.key(KeyCode::Esc);
    let (_, _, color) = h.find("my plan, then rest");
    assert_eq!(color, h.app.config.border);
    assert!(h.sections()[0].ends_with(&written));
}

/// `l` lists every file, and is the place to delete one.
#[test]
fn every_file_is_listed_and_can_be_deleted() {
    let mut h = practice();
    let names = |h: &Harness| -> Vec<String> {
        let list = h.editor().files.as_ref().expect("the list is open");
        list.files.iter().map(|file| file.name.clone()).collect()
    };
    // While you write, `l` is a letter.
    h.type_text("l");
    assert!(h.editor().files.is_none());
    h.key(KeyCode::Backspace);
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('l'));
    let all = names(&h);
    assert_eq!(all.len(), 3);
    let row = |h: &Harness, name: &str| {
        let screen = h.screen();
        let row = screen.lines().find(|row| row.contains(name)).unwrap();
        row.to_string()
    };
    assert!(row(&h, "tree-pose.png").contains("130 bytes · "));
    assert!(row(&h, "tree-pose.png").contains(" · in 2 blocks"));
    assert!(row(&h, "breath.csv").contains("31 bytes · "));
    assert!(row(&h, "week_plan.pdf").contains(" · in 1 block "));

    // The arrows stop at both ends, and don't move the page under it.
    let page = h.editor().page.clone();
    let selected = |h: &Harness| h.editor().files.as_ref().unwrap().selected;
    for (key, at) in [
        (KeyCode::Up, 0),
        (KeyCode::Down, 1),
        (KeyCode::PageDown, 2),
        (KeyCode::Down, 2),
        (KeyCode::PageUp, 0),
    ] {
        h.key(key);
        assert_eq!(selected(&h), at, "{key:?}");
    }
    // Keys and clicks of the page do nothing here.
    for key in ['o', 'g', 'h', 'r', 'x', 'y'] {
        h.key(KeyCode::Char(key));
    }
    h.click(1, 5);
    h.send(Event::Paste("text".into()));
    assert!(h.app.options.is_none() && h.editor().popup.is_none());
    assert_eq!((names(&h), &h.editor().page), (all.clone(), &page));

    // Enter finds the blocks that hold it.
    let at = all.iter().position(|name| name == "breath.csv").unwrap();
    for _ in 0..at {
        h.key(KeyCode::Down);
    }
    h.key(KeyCode::Enter);
    assert!(h.editor().files.is_none());
    h.find("the plan: week plan and breath.csv");
    h.key(KeyCode::Esc);

    // d asks first. n and Esc keep the file, and other keys wait.
    h.key(KeyCode::Char('l'));
    for _ in 0..at {
        h.key(KeyCode::Down);
    }
    for no in [KeyCode::Char('n'), KeyCode::Esc] {
        h.key(KeyCode::Char('d'));
        h.find("Delete \"breath.csv\"?");
        h.find("1 block points at it. This can't be undone.");
        h.key(KeyCode::Enter);
        h.key(KeyCode::Down);
        assert_eq!(selected(&h), at);
        h.key(no);
        assert!(!h.screen().contains("Delete \""), "{}", h.screen());
        assert_eq!(names(&h), all);
    }
    let breath = file_link(&h, "breath.csv");
    h.key(KeyCode::Char('d'));
    h.key(KeyCode::Char('y'));
    assert_eq!(h.editor().alert.as_deref(), Some("Deleted \"breath.csv\""));
    assert_eq!(names(&h).len(), 2);
    assert_eq!(stored_files(&h).len(), 2);
    // Its block is not changed: the reference shows as it is written, dim.
    h.key(KeyCode::Esc);
    assert!(h.editor().files.is_none());
    let (_, _, color) = h.find(&breath[..12]);
    assert_eq!(color, h.app.config.border);
    assert!(h.sections()[0].contains(&breath));

    // The last one can go too, and the empty list closes.
    h.key(KeyCode::Char('l'));
    h.key(KeyCode::Down);
    for left in [1, 0] {
        h.key(KeyCode::Char('d'));
        h.key(KeyCode::Char('y'));
        assert_eq!((names(&h).len(), selected(&h)), (left, 0));
    }
    h.find("No files yet.");
    for key in [KeyCode::Down, KeyCode::Enter, KeyCode::Char('d')] {
        h.key(key);
    }
    assert!(h.editor().files.as_ref().is_some_and(|list| !list.asking));
    h.key(KeyCode::Esc);
    assert!(h.editor().files.is_none());
}

/// Keys pressed before the list is there are for the list. A file deleted by
/// another program meanwhile is said, and nothing else happens.
#[test]
fn the_files_list_waits_and_says_what_went_wrong() {
    let mut h = practice();
    h.key(KeyCode::Esc);
    let page = h.editor().page.clone();
    let mut later = Vec::new();
    for key in [KeyCode::Char('l'), KeyCode::Down, KeyCode::Char('d')] {
        later.extend(h.app.update(Event::Key(plain(key))));
    }
    work(&mut h, later);
    let list = h.editor().files.as_ref().unwrap();
    assert_eq!((list.selected, list.asking), (1, true));
    assert_eq!(h.editor().page, page);

    let id = list.files[1].id;
    let graph = h.editor().graph.id;
    let mut db = Db::open(&h.path, PASSWORD).unwrap();
    db.delete_file(graph, id).unwrap();
    drop(db);
    h.key(KeyCode::Char('y'));
    let alert = h.editor().alert.as_deref();
    assert_eq!(alert, Some("That no longer exists"));
    // It still takes keys.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('l'));
    assert_eq!(h.editor().files.as_ref().unwrap().files.len(), 2);
}

/// Files stay in their graph, and are named wherever a block is shown.
#[test]
fn a_file_is_named_in_every_place_that_shows_a_block() {
    let mut h = practice();
    let tree = file_link(&h, "tree-pose.png");
    // In a linked reference, and in the block above one.
    h.type_text(&format!("\npicture {tree}\n\t[[Mountain pose]] next"));
    h.wait_for_save();
    let picture = {
        let rows = &h.editor().sections[0].rows;
        rows[rows.len() - 2].id
    };
    h.open("Mountain pose");
    h.find("tree-pose.png");
    h.find("[[Mountain pose]] next");
    // In a block reference to that block, which has less room.
    h.type_text("((picture");
    h.find("▶ picture tree-pose.png");
    h.key(KeyCode::Enter);
    assert_eq!(h.sections()[0], format!("- (({picture}))"));
    h.key(KeyCode::Esc);
    h.find("picture tree-pose.png");

    // Another graph has none of them, and the id shows as written there.
    h.key(KeyCode::Char('g'));
    h.key(KeyCode::Down);
    h.key(KeyCode::Enter);
    h.type_text("Evenings\n");
    assert_eq!(h.editor().graph.name, "Evenings");
    assert_eq!(stored_files(&h), []);
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('l'));
    h.find("No files yet.");
    h.key(KeyCode::Esc);
    h.key(KeyCode::Enter);
    h.type_text(&tree);
    h.type_text(" ((file:");
    assert!(!h.screen().contains("tree-pose"), "{}", h.screen());
    h.type_text("\nend");
    h.wait_for_save();
    let (_, _, color) = h.find(&tree[..20]);
    assert_eq!(color, h.app.config.border);
}

/// A window of any size draws the names of files, however they are cut.
#[test]
fn names_of_files_fit_any_window() {
    let mut h = practice();
    h.key(KeyCode::Esc);
    for width in 1..120 {
        for height in [1, 5, 20] {
            h.screen_at(width, height);
        }
    }
    // The list of files too, with the question.
    h.key(KeyCode::Char('l'));
    for asking in [false, true] {
        for width in 1..120 {
            for height in 1..20 {
                h.screen_at(width, height);
            }
        }
        assert_eq!(h.editor().files.as_ref().unwrap().asking, asking);
        h.key(KeyCode::Char('d'));
    }
    h.key(KeyCode::Esc);
    h.key(KeyCode::Esc);
    h.type_text("i\n((file:");
    for width in 1..120 {
        for height in [1, 5, 9, 20] {
            h.screen_at(width, height);
        }
    }
}

#[test]
fn search_finds_pages_and_text() {
    let mut h = Harness::in_editor();
    h.type_text("- morning coffee [[Coffee]] [[Coffee beans]] [[Coffee cup]] [[Coffee shop]]");
    // In EDIT, f is a letter. In NAV it opens search.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('f'));
    assert!(h.screen().contains("Type to search"), "{}", h.screen());
    let pages = |h: &Harness| -> Vec<String> {
        let found = &h.editor().search.as_ref().unwrap().found;
        found.pages.iter().map(|page| page.name.clone()).collect()
    };

    // Two letters: page names only, best first, three at a time.
    h.type_text("CO");
    assert_eq!(pages(&h), ["Coffee", "Coffee cup", "Coffee shop"]);
    let screen = h.screen();
    assert!(screen.contains("↓ more pages"), "{screen}");
    assert!(
        screen.contains("Type 3 or more letters to search text"),
        "{screen}"
    );

    // More letters: the text too. The chosen result has the box in the gutter.
    h.type_text("FFEE");
    for _ in 0..3 {
        h.key(KeyCode::Down);
    }
    h.key(KeyCode::Enter); // on "↓ more pages"
    assert_eq!(pages(&h).len(), 4);
    assert_eq!(h.editor().search.as_ref().unwrap().selected, 3);
    h.key(KeyCode::Down);
    let screen = h.screen_at(120, 24);
    assert!(screen.contains("┌ ▶ ┐ 2026-12-06"), "{screen}");
    assert!(
        screen.contains("└───┘ morning coffee [[Coffee]]"),
        "{screen}"
    );

    // Enter on a text result: its page, in EDIT, with the cursor at the match.
    h.key(KeyCode::Enter);
    let editor = h.editor();
    assert!(editor.search.is_none() && matches!(editor.mode, Mode::Edit));
    assert_eq!((editor.cursor.row, editor.cursor.at), (0, 8));

    // Nothing found is said. A journal is found by its date in words.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('f'));
    h.type_text("zzzz");
    let screen = h.screen();
    assert!(screen.contains("No pages found") && screen.contains("No text found"));
    h.type_text("\x08\x08\x08\x08dec 6");
    assert_eq!(pages(&h), ["2026-12-06"]);
    assert!(h.screen().contains("2026-12-06  Sunday, Dec 6th"));
    h.key(KeyCode::Esc);
    assert!(h.editor().search.is_none());
}

#[test]
fn links_are_suggested_while_typing() {
    let mut h = Harness::in_editor();
    h.type_text("- [[Alice]] [[Alicia Keys]]");
    h.wait_for_save();
    h.type_text("\nsee [[Ali");
    let names = names_offered;
    assert_eq!(names(&h), Some(vec!["Alice".into(), "Alicia Keys".into()]));
    assert!(h.screen().contains("+ New page"), "{}", h.screen());

    // Enter writes the chosen name, in the form that was being typed.
    h.key(KeyCode::Down);
    h.key(KeyCode::Enter);
    h.type_text(" #ali\t");
    // "+ New page" on a tag leaves it as typed, and Enter did not open a block.
    h.type_text(" #al");
    h.key(KeyCode::Down);
    h.key(KeyCode::Down);
    h.key(KeyCode::Enter);
    // Esc closes the list, not EDIT mode.
    h.type_text(" [[x");
    h.key(KeyCode::Esc);
    assert!(names(&h).is_none() && matches!(h.editor().mode, Mode::Edit));
    assert_eq!(
        h.sections()[0],
        "- [[Alice]] [[Alicia Keys]]\n- see [[Alicia Keys]] #Alice #al [[x"
    );

    // A screen too low for the whole list, below the cursor or above it:
    // the list is still drawn, with the chosen name in it.
    h.type_text(" [[Ali");
    for rows in [7, 6, 5] {
        let screen = h.screen_at(80, rows);
        assert!(screen.contains("▶ Alice"), "{rows} rows:\n{screen}");
    }
    assert!(!h.screen_at(80, 6).contains("+ New page"));
}

/// The page names in the list of suggestions, if it is open.
fn names_offered(h: &Harness) -> Option<Vec<String>> {
    match &h.editor().suggest.as_ref()?.offers {
        Offers::Pages(names) => Some(names.clone()),
        _ => None,
    }
}

/// The blocks in the list of suggestions.
fn blocks_offered(h: &Harness) -> Vec<String> {
    match h.editor().suggest.as_ref().map(|s| &s.offers) {
        Some(Offers::Blocks(found)) => found.blocks.iter().map(|b| b.content.clone()).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn blocks_are_suggested_while_typing_a_reference() {
    const SHOP: &str = "bread and milk from the shop, before it closes";
    const HINT: &str = "Type 3 letters to search all blocks";
    let mut h = Harness::in_editor();
    h.type_text("[[Food]]");
    h.wait_for_save();
    h.open("Food");
    h.type_text(&format!("{SHOP}\nmilk tea\n"));
    h.wait_for_save();
    let ids: Vec<Uuid> = h.editor().sections[0].rows.iter().map(|r| r.id).collect();
    h.ctrl('o');
    h.key(KeyCode::End);
    let marks = |h: &Harness| h.screen().matches('▶').count();
    let without_box = marks(&h);
    h.type_text("\nbuy ((");
    // Nothing typed yet: the hottest blocks. All were edited just now, so
    // the one made last comes first.
    assert_eq!(blocks_offered(&h), ["milk tea", SHOP, "[[Food]]"]);
    h.find(HINT);
    // One or two letters choose among them.
    h.type_text("mi");
    assert_eq!(blocks_offered(&h).len(), 2);
    assert_eq!(marks(&h), without_box + 1);
    // None fits: only the hint. Enter makes a block, as always.
    h.type_text(" q");
    assert_eq!((blocks_offered(&h).len(), marks(&h)), (0, without_box));
    h.find(HINT);
    h.key(KeyCode::Enter);
    assert_eq!(own(&h), "- [[Food]]\n- buy ((mi q");
    assert_eq!(h.editor().sections[0].rows.len(), 3);
    h.type_text("\x08\x08\x08");

    // The block being typed in holds the word too, and is not offered.
    h.type_text("lk");
    assert!(!h.screen().contains(HINT));
    h.wait_for_save();
    h.type_text(" ");
    let mut found = blocks_offered(&h);
    found.sort();
    assert_eq!(found, [SHOP, "milk tea"]);
    // Every word must be in it, in any order. Its page is beside it, dim.
    h.type_text("bre");
    assert_eq!(blocks_offered(&h), [SHOP]);
    h.find("▶ bread and");
    let (_, _, color) = h.find("Food││");
    assert_eq!(color, h.app.config.border);

    // Enter writes the reference and makes no block. It is one undo step.
    h.key(KeyCode::Enter);
    let written = format!("- [[Food]]\n- buy (({}))", ids[0]);
    assert_eq!(own(&h), written);
    h.ctrl('z');
    assert_eq!(own(&h), "- [[Food]]\n- buy ((milk bre");
    h.ctrl('r');
    // It shows its target at once, also before the save.
    h.type_text("\n");
    assert!(h.screen().contains("bread and milk"), "{}", h.screen());

    // With no match there is no box: Enter makes a block.
    h.type_text("((milk zzz\n");
    assert_eq!(own(&h), format!("{written}\n- ((milk zzz"));
    // Esc closes the box, not EDIT mode. What was typed stays.
    h.type_text("((milk");
    assert!(blocks_offered(&h).contains(&"milk tea".to_string()));
    h.key(KeyCode::Esc);
    assert!(blocks_offered(&h).is_empty() && matches!(h.editor().mode, Mode::Edit));
    // Before a `))` that is there already, that is replaced too.
    h.type_text("))");
    h.key(KeyCode::Left);
    h.key(KeyCode::Left);
    h.type_text(" tea\t");
    assert_eq!(
        own(&h),
        format!("{written}\n- ((milk zzz\n- (({}))", ids[1])
    );
    // Now two blocks have a link, so they are the hottest.
    h.wait_for_save();
    h.type_text(" ((");
    let mut hottest = blocks_offered(&h);
    hottest.truncate(2);
    hottest.sort();
    assert_eq!(hottest, [SHOP, "milk tea"]);
}

/// In a graph that was just imported nothing is hot: the box only says how
/// to search.
#[test]
fn an_imported_graph_has_no_hot_blocks() {
    let mut h = Harness::importing(Harness::new_path(), Some(export("sample.edn")));
    h.type_text(&format!("{PASSWORD}\t{PASSWORD}\t\n"));
    let before = own(&h);
    h.type_text("((");
    assert_eq!(blocks_offered(&h), [""; 0]);
    h.find("Type 3 letters to search all blocks");
    // Esc closes the box, not EDIT mode.
    h.key(KeyCode::Esc);
    assert!(h.editor().suggest.is_none() && matches!(h.editor().mode, Mode::Edit));
    assert_ne!(own(&h), before);
}

/// Two blocks with the same text are still two blocks: the cursor lands in
/// the one that was opened.
#[test]
fn the_cursor_lands_in_the_block_that_was_opened() {
    let mut h = Harness::in_editor();
    h.type_text("same words\nother\nsame words\nlast");
    h.wait_for_save();
    // From a block view to its whole page.
    h.key(KeyCode::Up);
    h.ctrl('b');
    assert!(h.editor().block_view);
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('u'));
    assert_eq!((h.editor().block_view, h.editor().cursor.row), (false, 2));
    // From the search: the second of two equal results.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('f'));
    h.type_text("same");
    let hits = h.editor().search.as_ref().unwrap().found.text.clone();
    assert_eq!(hits.len(), 2);
    h.key(KeyCode::Down);
    h.key(KeyCode::Enter);
    let Place { row, .. } = h.editor().cursor;
    assert_eq!(h.editor().sections[0].rows[row].id, hits[1].block);
}

/// One thing a person can do to the open page without leaving it.
#[derive(Debug, Clone)]
enum Step {
    Key(KeyCode),
    /// A key with Alt: a line break in the block.
    LineBreak,
    Ctrl(char),
    Type(&'static str),
    Paste(&'static str),
    /// Pause until everything is saved.
    Pause,
}

fn step() -> impl Strategy<Value = Step> {
    let key = prop::sample::select(vec![
        KeyCode::Enter,
        KeyCode::Tab,
        KeyCode::BackTab,
        KeyCode::Backspace,
        KeyCode::Delete,
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::Home,
        KeyCode::End,
    ]);
    let text = prop::sample::select(vec![
        "a",
        "- ",
        "-",
        " ",
        "[[Oak]] ",
        "#B ",
        "((ind",
        "((6b15846e-7042-4fae-a3b3-ab01d6725f89))",
        "`",
    ]);
    let paste = prop::sample::select(vec![
        "x",
        "- x\n  - y\nz",
        "one\n- two",
        "-",
        "- ((6b15846e-7042-4fae-a3b3-ab01d6725f89))",
    ]);
    prop_oneof![
        8 => key.prop_map(Step::Key),
        5 => text.prop_map(Step::Type),
        1 => Just(Step::LineBreak),
        1 => paste.prop_map(Step::Paste),
        3 => prop::sample::select(vec!['z', 'z', 'r', 'k']).prop_map(Step::Ctrl),
        3 => Just(Step::Pause),
    ]
}

/// What the page area shows, as the blocks to store, with their ids.
fn shown(h: &Harness) -> Vec<Vec<Block>> {
    let sections = h.editor().sections.iter();
    sections.map(log_vault::editor::Section::blocks).collect()
}

/// Every box on screen is in the database: the same blocks, in the same
/// order, with the same ids.
fn assert_saved(h: &Harness, db: &Db) -> Result<(), TestCaseError> {
    let graph = h.editor().graph.id;
    for (index, blocks) in shown(h).iter().enumerate() {
        // An emptied linked reference is deleted only when the page is left.
        if index > 0 && blocks.is_empty() {
            continue;
        }
        let page = db
            .load_page(graph, h.editor().section_title(index))
            .unwrap();
        let stored = page.blocks.iter().map(|b| Block {
            id: Some(b.uuid),
            depth: b.depth,
            content: b.content.clone(),
        });
        let mut stored: Vec<Block> = stored.collect();
        if index > 0 {
            let start = stored.iter().position(|b| b.id == blocks[0].id);
            prop_assert!(start.is_some(), "the linked block is gone");
            stored.drain(..start.unwrap_or(0));
            stored.truncate(blocks.len());
            let base = stored[0].depth;
            for block in &mut stored {
                block.depth -= base;
            }
        }
        prop_assert!(
            log_vault::outline::same_blocks(blocks, &stored),
            "on screen {blocks:?}\nstored {stored:?}"
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]

    /// Whatever is typed, joined, pasted and undone, in the page and in its
    /// linked references: after each save the database holds the blocks on
    /// screen, each under its own id. Undoing everything gives back every
    /// block with the id it had, and redoing gives back the rest.
    /// Debug builds also check every integrity rule after each write.
    #[test]
    fn ids_survive_any_editing(steps in prop::collection::vec(step(), 1..60)) {
        let mut h = Harness::in_editor();
        h.type_text("india\n\tmp\n\tsee [[Oak]]\nmore\nlast");
        h.open("Oak");
        h.type_text("first\nsecond\n\tthird");
        h.wait_for_save();
        // Started again, so there is nothing to undo yet.
        let mut h = h.restarted();
        h.open("Oak");
        let db = Db::open(&h.path, PASSWORD).unwrap();
        assert_saved(&h, &db)?;
        let start = shown(&h);

        for step in &steps {
            match step {
                Step::Key(code) => h.key(*code),
                Step::LineBreak => h.with(KeyModifiers::ALT, KeyCode::Enter),
                Step::Ctrl(c) => h.ctrl(*c),
                Step::Type(text) => h.type_text(text),
                Step::Paste(text) => h.send(Event::Paste((*text).to_string())),
                Step::Pause => {
                    h.wait_for_save();
                    assert_saved(&h, &db)?;
                }
            }
        }
        h.wait_for_save();
        assert_saved(&h, &db)?;
        let end = shown(&h);

        // More steps than there can be: typing a text may take several.
        let most = steps.len() * 40;
        for _ in 0..most {
            h.ctrl('z');
        }
        prop_assert_eq!(shown(&h), start);
        h.wait_for_save();
        assert_saved(&h, &db)?;
        for _ in 0..most {
            h.ctrl('r');
        }
        h.wait_for_save();
        assert_saved(&h, &db)?;
        if !steps.iter().any(|s| matches!(s, Step::Ctrl('z' | 'r'))) {
            prop_assert_eq!(shown(&h), end);
        }
    }
}

/// Runs the effects as the worker would, and gives the answers to the app.
fn work(h: &mut Harness, effects: Vec<Work>) {
    for effect in effects {
        let done = h.run(effect);
        let more = h.app.update(done);
        work(h, more);
    }
}

/// Keys pressed before the worker has answered, one after the other.
fn press(h: &mut Harness, keys: &[KeyEvent]) -> Vec<Work> {
    let press = |key: &KeyEvent| h.app.update(Event::Key(*key));
    keys.iter().flat_map(press).collect()
}

fn plain(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn letters(text: &str) -> Vec<KeyEvent> {
    text.chars().map(|c| plain(KeyCode::Char(c))).collect()
}

fn control(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
}

/// Keys pressed while a page loads are used on that page. If it doesn't
/// open, they are dropped: they were meant for it.
#[test]
fn keys_wait_for_the_page() {
    // The way back, then text, then Ctrl-Q: all of it is used, and saved.
    let mut h = Harness::in_editor();
    h.type_text("calm [[Alice]]");
    h.follow();
    assert_eq!(h.editor().page, "Alice");
    let keys = [vec![control('o')], letters(" rest"), vec![control('q')]].concat();
    let effects = press(&mut h, &keys);
    assert!(!h.app.quit && h.editor().page == "Alice");
    work(&mut h, effects);
    assert!(h.app.quit);
    let h = h.restarted();
    assert_eq!(h.sections()[0], "- calm [[Alice]] rest");

    // The pages list ends here: nothing to open, and the keys are used.
    let mut h = h;
    h.open("Alice");
    h.key(KeyCode::Esc);
    h.key(KeyCode::Right);
    assert_eq!(h.editor().column(), Some(Column::Pages));
    let keys = [
        vec![plain(KeyCode::Down), plain(KeyCode::Enter)],
        letters("note"),
    ]
    .concat();
    let effects = press(&mut h, &keys);
    work(&mut h, effects);
    assert_eq!(h.editor().page, "Alice");
    assert!(h.sections().concat().contains("- note"), "{}", h.screen());

    // A rename that asks first: `y` was typed before the question was there.
    h.type_text(" [[Bob]]");
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('r'));
    h.type_text(&"\x08".repeat("Alice".len()));
    h.type_text("Bob");
    let effects = press(&mut h, &[plain(KeyCode::Enter), plain(KeyCode::Char('y'))]);
    work(&mut h, effects);
    let asked = matches!(h.editor().popup, Some(Popup::Merge { .. }));
    assert!(asked, "{}", h.screen());
    assert!(!h.editor().loading);
    h.key(KeyCode::Esc);
    assert_eq!(h.editor().page, "Alice");
}

/// The bottom bar opens with `h` where you don't type, and never shows more
/// than it has room for. The page keeps the row with the cursor in view.
#[test]
fn the_bar_opens_and_closes() {
    let mut h = Harness::in_editor();
    let rows = |h: &Harness| h.editor().regions((80, 20)).status.height;
    h.send(Event::Resize(80, 20));
    let blocks: Vec<String> = (1..=30).map(|n| format!("hush {n:02}")).collect();
    // In EDIT mode `h` is a letter.
    h.type_text(&blocks.join("\n"));
    assert!(own(&h).ends_with("hush 30"));
    assert_eq!(rows(&h), 1);
    let bar = "EDIT │ Personal │ Enter new block · Esc move around";
    assert!(h.screen().contains(bar), "{}", h.screen());
    assert!(h.screen().contains("│ Esc then f search"));

    h.key(KeyCode::Esc);
    assert!(h.screen().contains("h shortcuts"));
    assert!(!h.screen().contains("r rename"));
    // The next step, wherever you are, and always the search.
    let steps = [
        (
            KeyCode::Left,
            "NAV │ Personal │ ↑↓ choose a day · Enter edit",
        ),
        (KeyCode::Right, "NAV │ Personal │ Enter edit · ←→ lists"),
        (
            KeyCode::Right,
            "NAV │ Personal │ ↑↓ choose a page · Enter edit",
        ),
        (KeyCode::Left, "NAV │ Personal │ Enter edit · ←→ lists"),
    ];
    for (key, step) in steps {
        h.key(key);
        let screen = h.screen();
        assert!(screen.contains(step), "missing {step:?} in:\n{screen}");
        assert!(screen.contains("│ f search │ h shortcuts"), "{screen}");
    }
    h.key(KeyCode::Char('h'));
    let screen = h.screen();
    for shown in ["h hide", "r rename", "g graphs", "^Q quit", "hush 30"] {
        assert!(screen.contains(shown), "missing {shown:?} in:\n{screen}");
    }
    assert!((2..=3).contains(&rows(&h)), "{screen}");
    // It stays open in EDIT mode, with that mode's keys.
    h.key(KeyCode::Enter);
    let screen = h.screen();
    for shown in ["Shift-Enter new line", "^Z undo", "hush 30"] {
        assert!(screen.contains(shown), "missing {shown:?} in:\n{screen}");
    }
    // And in the graphs list, and in another graph.
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('g'));
    assert!(h.screen().contains("Esc back"), "{}", h.screen());
    h.key(KeyCode::Down);
    h.key(KeyCode::Enter);
    h.type_text("No.2\n");
    assert_eq!(h.editor().graph.name, "No.2");
    assert!(rows(&h) > 1);
    h.key(KeyCode::Esc);
    h.key(KeyCode::Char('h'));
    assert_eq!(rows(&h), 1);

    // On a short screen it takes one row, on any screen three at most.
    h.key(KeyCode::Char('h'));
    for (size, most) in [((80, 4), 1), ((40, 8), 2), ((20, 40), 3), ((3, 2), 1)] {
        let bar = h.editor().bar(size);
        assert!(bar.more.len() < most, "{size:?}: {:?}", bar.more);
        // The mode and the graph are cut by the screen, all else has room.
        for row in bar.more.iter().chain((size.0 > 9).then_some(&bar.first)) {
            let columns = log_vault::outline::width(row);
            assert!(columns <= usize::from(size.0), "{size:?}: {row:?}");
        }
    }
}

/// A message is in a box above the bar, on three rows at most. It is never
/// on the row you type in, and a click on it goes nowhere.
#[test]
fn a_message_is_shown_above_the_bar() {
    let mut h = Harness::in_editor();
    let size = (80, 20);
    h.send(Event::Resize(80, 20));
    assert!(notice(&h.app, size).is_none());
    h.type_text("one");
    h.ctrl('c');
    let shown = notice(&h.app, size).unwrap();
    assert_eq!(shown.frame.bottom(), 19);
    assert_eq!(shown.frame.right(), 80);
    assert!(h.screen().contains("Copied a reference to this block"));

    // A click on the box does not open the page that is under it.
    let (page, cursor) = (h.editor().page.clone(), h.editor().cursor);
    h.click(shown.frame.x + 2, shown.frame.y + 1);
    assert_eq!((&h.editor().page, h.editor().cursor), (&page, cursor));

    // The cursor on the last rows of the screen: the box is at the top.
    h.type_text(&"\nnext".repeat(30));
    h.ctrl('c');
    let shown = notice(&h.app, size).unwrap();
    assert_eq!(shown.frame.y, 0);

    // A long message: three rows, and `…`.
    if let Screen::Editor(editor) = &mut h.app.screen {
        editor.set_alert("a long message about a file ".repeat(20));
    }
    let shown = notice(&h.app, size).unwrap();
    assert_eq!(shown.rows.len(), 3);
    assert!(shown.rows[2].0.ends_with('…'), "{:?}", shown.rows);
}

/// `c` in the box of links copies a web address, and nothing else.
#[test]
fn only_a_web_address_can_be_copied_out() {
    let mut h = Harness::in_editor();
    h.type_text("[[Alice]] https://example.org/tree ");
    h.ctrl(']');
    assert!(!h.screen().contains("c copy"), "{}", h.screen());
    h.key(KeyCode::Char('c'));
    assert!(matches!(h.editor().popup, Some(Popup::Links { .. })));
    assert_eq!(h.copied, [""; 0]);
    h.key(KeyCode::Down);
    let hint = "Enter open in browser · c copy · Esc close";
    assert!(h.screen().contains(hint), "{}", h.screen());
    h.key(KeyCode::Char('c'));
    assert!(h.editor().popup.is_none());
    assert_eq!(h.copied, ["https://example.org/tree"]);
    assert_eq!(h.web, [""; 0]);
}
