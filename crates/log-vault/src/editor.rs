//! The editor screen's state: the two lists, page area, modes, popups.

use std::collections::HashSet;

use chrono::{Days, NaiveDate};
use lv_core::{is_journal_name, is_valid_name, ref_spans};
use lv_store::GraphInfo;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use tui_textarea::{CursorMove, TextArea};
use unicode_width::UnicodeWidthChar;

use crate::backend::{Effect, Lists, PageData, Reply, Session, View};
use crate::input::LineInput;

/// Ticks (100 ms each) without typing before an automatic save.
pub const SAVE_AFTER_TICKS: usize = 8;
/// Ticks an alert stays in the status bar.
const ALERT_TICKS: usize = 60;
/// Columns the text sits inside its section's box: the border and a space.
pub const TEXT_INDENT: u16 = 2;
/// The narrowest a side list gets, when the terminal has room: a date plus its marker.
const MIN_LIST_WIDTH: u16 = 14;
const WHEEL_LINES: usize = 3;

/// The three columns of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    /// Left: journals, one row per day.
    Journals,
    /// Middle: the open page.
    Editor,
    /// Right: all other pages.
    Pages,
}

pub enum Mode {
    Edit,
    /// Arrow keys move around the screen. One column has the focus.
    Nav(Column),
    /// The left panel lists graphs. `input` is the "+ New graph" name field.
    Graphs {
        selected: usize,
        input: Option<LineInput>,
        error: Option<String>,
    },
}

pub enum Popup {
    Rename {
        input: LineInput,
        error: Option<String>,
    },
    Merge {
        old: String,
        new: String,
    },
}

pub enum SectionKind {
    /// The page's own blocks.
    Own,
    /// A linked reference: a block on page `source`, edited in place.
    Linked { key: u64, source: String },
}

/// One editable part of the page area.
pub struct Section {
    pub kind: SectionKind,
    pub text: TextArea<'static>,
    pub dirty: bool,
}

impl Section {
    fn new(kind: SectionKind, text: &str) -> Self {
        let mut area = TextArea::new(text.split('\n').map(String::from).collect());
        area.set_tab_length(2);
        Self {
            kind,
            text: area,
            dirty: false,
        }
    }

    #[must_use]
    pub fn content(&self) -> String {
        self.text.lines().join("\n")
    }

    fn is_blank(&self) -> bool {
        self.text.lines().iter().all(|line| line.trim().is_empty())
    }
}

/// One row of the page area, which scrolls as a single document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocLine {
    Text {
        section: usize,
        row: usize,
    },
    /// The top and bottom border of a section's box.
    Top(usize),
    Bottom(usize),
    /// The "Linked references" title.
    Title,
    /// "(none)".
    Empty,
}

/// Where things are on screen. Shared by drawing and mouse handling.
#[derive(Debug, Clone, Copy)]
pub struct Regions {
    pub journals_frame: Rect,
    pub pages_frame: Rect,
    /// Inside the frames' borders.
    pub journals: Rect,
    pub pages: Rect,
    /// The page area. It has no frame: every section draws its own box.
    pub page: Rect,
    pub status: Rect,
}

pub struct Editor {
    pub graph: GraphInfo,
    pub graphs: Vec<GraphInfo>,
    /// The rows of the two lists that are in view. Never the whole graph.
    pub lists: Lists,
    pub today: String,
    /// Name of the open page.
    pub page: String,
    /// `sections[0]` is the page's own blocks; the rest are linked references.
    pub sections: Vec<Section>,
    pub focus: usize,
    pub mode: Mode,
    pub popup: Option<Popup>,
    pub fullscreen: bool,
    /// First visible row of the page document, and columns scrolled sideways.
    pub top: usize,
    pub hscroll: usize,
    /// First visible row of the journals list (or of the graphs shown there).
    /// Row 0 is the newest day.
    pub journals_top: usize,
    pub alert: Option<String>,
    /// A page or graph is being opened: input waits for it.
    pub loading: bool,
    alert_ticks: usize,
    idle_ticks: usize,
    history: Vec<String>,
    /// Pages created by references typed during this visit (data rule 2).
    created: HashSet<String>,
    page_percent: u16,
    /// The view the backend was last told about.
    view: View,
}

impl Editor {
    #[must_use]
    pub fn new(session: Session, today: String, page_percent: u16) -> Self {
        let mut editor = Self {
            graph: session.graph,
            graphs: session.graphs,
            lists: session.lists,
            today,
            page: String::new(),
            sections: Vec::new(),
            focus: 0,
            mode: Mode::Edit,
            popup: None,
            fullscreen: false,
            top: 0,
            hscroll: 0,
            journals_top: 0,
            alert: None,
            loading: false,
            alert_ticks: 0,
            idle_ticks: 0,
            history: Vec::new(),
            created: HashSet::new(),
            page_percent,
            view: View::default(),
        };
        editor.set_page(session.page);
        editor
    }

    fn set_page(&mut self, page: PageData) {
        self.page = page.name;
        self.sections = vec![Section::new(SectionKind::Own, &page.own)];
        self.sections.extend(page.linked.into_iter().map(|l| {
            Section::new(
                SectionKind::Linked {
                    key: l.key,
                    source: l.source,
                },
                &l.text,
            )
        }));
        self.sections[0].text.move_cursor(CursorMove::Bottom);
        self.sections[0].text.move_cursor(CursorMove::End);
        (self.focus, self.top, self.hscroll) = (0, 0, 0);
        self.created.clear();
        self.loading = false;
    }

    pub fn set_alert(&mut self, text: String) {
        self.alert = Some(text);
        self.alert_ticks = ALERT_TICKS;
    }

    // ---- Derived views -------------------------------------------------

    /// The newest day of the journals list: today, or a later stored journal.
    fn first_day(&self) -> NaiveDate {
        let latest = self.lists.latest_journal.as_deref();
        let newest = latest.map_or(self.today.as_str(), |day| day.max(&self.today));
        newest.parse().unwrap_or_default()
    }

    /// The day on row `index` of the journals list. It has a row for every
    /// day, written or not, so nothing has to be loaded to build it.
    #[must_use]
    pub fn day_at(&self, index: usize) -> Option<String> {
        let day = self.first_day().checked_sub_days(Days::new(index as u64))?;
        Some(day.to_string())
    }

    /// The row of the journals list a day is on.
    fn day_index(&self, name: &str) -> Option<usize> {
        let day = name.parse::<NaiveDate>().ok()?;
        usize::try_from((self.first_day() - day).num_days()).ok()
    }

    /// The column that has the focus, when moving around.
    #[must_use]
    pub fn column(&self) -> Option<Column> {
        match self.mode {
            Mode::Edit => None,
            Mode::Nav(column) => Some(column),
            Mode::Graphs { .. } => Some(Column::Journals),
        }
    }

    /// Rows of each list on a screen of this size.
    fn list_rows(&self, size: (u16, u16)) -> usize {
        usize::from(self.regions(size).journals_frame.height.saturating_sub(2))
    }

    /// Tells the backend which rows of the lists are in view, if that changed.
    fn sync_view(&mut self, size: (u16, u16), fx: &mut Vec<Effect>) {
        let rows = self.list_rows(size);
        let day = |row: usize| self.day_at(self.journals_top + row).unwrap_or_default();
        let view = View {
            from: day(rows.saturating_sub(1)),
            to: day(0),
            rows,
        };
        if view != self.view {
            self.view.clone_from(&view);
            fx.push(Effect::View {
                view,
                pages_top: None,
            });
        }
    }

    /// Text above a section's box: the page it is stored in.
    #[must_use]
    pub fn section_title(&self, section: usize) -> &str {
        match &self.sections[section].kind {
            SectionKind::Own => &self.page,
            SectionKind::Linked { source, .. } => source,
        }
    }

    /// The page area, row by row: one box per section.
    #[must_use]
    pub fn doc(&self) -> Vec<DocLine> {
        let mut doc = Vec::new();
        for (section, s) in self.sections.iter().enumerate() {
            if section == 1 {
                doc.push(DocLine::Title);
            }
            doc.push(DocLine::Top(section));
            doc.extend((0..s.text.lines().len()).map(|row| DocLine::Text { section, row }));
            doc.push(DocLine::Bottom(section));
        }
        if self.sections.len() == 1 {
            doc.extend([DocLine::Title, DocLine::Empty]);
        }
        doc
    }

    #[must_use]
    pub fn regions(&self, (width, height): (u16, u16)) -> Regions {
        let body = height.saturating_sub(1);
        // What the page area leaves is split between the two lists.
        let share = u32::from(width) * u32::from(100 - self.page_percent) / 200;
        let list = u16::try_from(share)
            .unwrap_or(0)
            .max(MIN_LIST_WIDTH.min(width / 4));
        let (left, right) = match (&self.mode, self.fullscreen) {
            (Mode::Edit | Mode::Nav(Column::Editor), true) => (0, 0),
            (Mode::Nav(Column::Pages), true) => (0, width),
            (_, true) => (width, 0),
            // The graphs list takes the room of both lists.
            (Mode::Graphs { .. }, false) => (list * 2, 0),
            (_, false) => (list, list),
        };
        let journals_frame = Rect::new(0, 0, left, body);
        let pages_frame = Rect::new(width - right, 0, right, body);
        let inner = |r: Rect| {
            Rect::new(
                r.x + 1,
                r.y + 1,
                r.width.saturating_sub(2),
                r.height.saturating_sub(2),
            )
        };
        Regions {
            journals_frame,
            pages_frame,
            journals: inner(journals_frame),
            pages: inner(pages_frame),
            page: Rect::new(left, 0, width - left - right, body),
            status: Rect::new(0, body, width, height - body),
        }
    }

    // ---- Saving --------------------------------------------------------

    fn save_section(&mut self, index: usize, fx: &mut Vec<Effect>) {
        let section = &mut self.sections[index];
        section.dirty = false;
        let text = section.content();
        fx.push(match &section.kind {
            SectionKind::Own => Effect::SavePage {
                page: self.page.clone(),
                text,
            },
            SectionKind::Linked { key, .. } => Effect::SaveLinked { key: *key, text },
        });
    }

    /// Saves everything unsaved. Used before leaving the page or quitting.
    pub fn flush(&mut self, fx: &mut Vec<Effect>) {
        for index in 0..self.sections.len() {
            if self.sections[index].dirty {
                self.save_section(index, fx);
            }
        }
    }

    /// Saves a section when focus moves away. A linked reference that was
    /// emptied is deleted from its source and dropped from the view.
    /// Returns `true` if the section was dropped.
    fn leave_section(&mut self, index: usize, fx: &mut Vec<Effect>) -> bool {
        if self.sections[index].dirty {
            self.save_section(index, fx);
        }
        let drop = index > 0 && self.sections[index].is_blank();
        if drop {
            self.sections.remove(index);
        }
        drop
    }

    fn focus_section(&mut self, to: usize, fx: &mut Vec<Effect>) {
        if to != self.focus {
            let dropped = self.leave_section(self.focus, fx);
            self.focus = if dropped && self.focus < to {
                to - 1
            } else {
                to
            };
        }
    }

    pub fn tick(&mut self, size: (u16, u16), fx: &mut Vec<Effect>) {
        self.sync_view(size, fx);
        if self.alert.is_some() {
            self.alert_ticks = self.alert_ticks.saturating_sub(1);
            if self.alert_ticks == 0 {
                self.alert = None;
            }
        }
        self.idle_ticks = self.idle_ticks.saturating_add(1);
        if self.idle_ticks == SAVE_AFTER_TICKS {
            for index in 0..self.sections.len() {
                // An emptied linked reference waits until focus leaves it, so
                // clearing a block to retype it doesn't delete it mid-edit.
                let waits = index > 0 && self.sections[index].is_blank();
                if self.sections[index].dirty && !waits {
                    self.save_section(index, fx);
                }
            }
        }
    }

    // ---- Navigation ----------------------------------------------------

    /// Opens another page: saves, then asks the backend. Input waits for the reply.
    fn go(&mut self, name: String, remember: bool, fx: &mut Vec<Effect>) {
        if name == self.page {
            return;
        }
        self.flush(fx);
        if remember {
            self.history.push(self.page.clone());
        }
        fx.push(Effect::OpenPage {
            name,
            leave: self.page.clone(),
        });
        self.loading = true;
    }

    fn follow_reference(&mut self, fx: &mut Vec<Effect>) {
        let section = &self.sections[self.focus];
        let (row, column) = section.text.cursor();
        match reference_at(&section.text.lines()[row], column) {
            Some(name) => self.go(name, true, fx),
            None => self.set_alert("No reference under the cursor".into()),
        }
    }

    /// Moves `steps` rows up or down in the column that has the focus.
    fn step(&mut self, column: Column, down: bool, steps: usize, fx: &mut Vec<Effect>) {
        match column {
            // From box to box.
            Column::Editor => {
                let to = if down {
                    self.focus + 1
                } else {
                    self.focus.wrapping_sub(1)
                };
                if to < self.sections.len() {
                    self.focus_section(to, fx);
                }
            }
            // From day to day, written or not: this is also how a journal is
            // started on a past date.
            Column::Journals => {
                let row = match self.day_index(&self.page) {
                    Some(row) if down => row + steps,
                    Some(row) => row.saturating_sub(steps),
                    None => self.journals_top,
                };
                if let Some(day) = self.day_at(row) {
                    self.go(day, true, fx);
                }
            }
            // Only the rows in view are loaded, so the backend finds the page.
            Column::Pages => {
                self.flush(fx);
                self.history.push(self.page.clone());
                let by = isize::try_from(steps).unwrap_or(1);
                fx.push(Effect::StepPage {
                    by: if down { by } else { -by },
                    leave: self.page.clone(),
                });
                self.loading = true;
            }
        }
    }

    // ---- Keys ----------------------------------------------------------

    pub fn key(&mut self, key: KeyEvent, size: (u16, u16), fx: &mut Vec<Effect>) {
        if self.loading {
            return;
        }
        if self.popup.is_some() {
            self.popup_key(key, fx);
        } else if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('f') {
            self.fullscreen = !self.fullscreen;
        } else {
            match self.mode {
                Mode::Edit => self.edit_key(key, size, fx),
                Mode::Nav(column) => self.nav_key(column, key, size, fx),
                Mode::Graphs { .. } => self.graphs_key(key, fx),
            }
        }
        self.keep_cursor_visible(size);
        self.sync_view(size, fx);
    }

    fn edit_key(&mut self, key: KeyEvent, size: (u16, u16), fx: &mut Vec<Effect>) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let plain = key.modifiers.is_empty();
        let (row, _) = self.sections[self.focus].text.cursor();
        let last_row = self.sections[self.focus].text.lines().len() - 1;
        let page_rows = usize::from(self.regions(size).page.height.max(1));
        match key.code {
            KeyCode::Esc => {
                // Save first, so the lists are up to date before you move in them.
                self.flush(fx);
                self.mode = Mode::Nav(Column::Editor);
            }
            // Terminals send Ctrl-] as Ctrl-5.
            KeyCode::Char(']' | '5') if ctrl => self.follow_reference(fx),
            KeyCode::Char('o') if ctrl => {
                if let Some(previous) = self.history.pop() {
                    self.go(previous, false, fx);
                }
            }
            // Arrows cross section borders, so the page reads as one document.
            KeyCode::Up if plain && row == 0 && self.focus > 0 => {
                self.focus_section(self.focus - 1, fx);
                self.sections[self.focus]
                    .text
                    .move_cursor(CursorMove::Bottom);
            }
            KeyCode::Down if plain && row == last_row && self.focus + 1 < self.sections.len() => {
                self.focus_section(self.focus + 1, fx);
                self.sections[self.focus].text.move_cursor(CursorMove::Top);
            }
            KeyCode::PageUp | KeyCode::PageDown => {
                let target = if key.code == KeyCode::PageUp {
                    row.saturating_sub(page_rows)
                } else {
                    (row + page_rows).min(last_row)
                };
                let jump = CursorMove::Jump(u16::try_from(target).unwrap_or(u16::MAX), 0);
                self.sections[self.focus].text.move_cursor(jump);
            }
            _ => {
                let section = &mut self.sections[self.focus];
                if section.text.input(key) {
                    section.dirty = true;
                    self.idle_ticks = 0;
                }
            }
        }
    }

    fn nav_key(&mut self, column: Column, key: KeyEvent, size: (u16, u16), fx: &mut Vec<Effect>) {
        let down = matches!(key.code, KeyCode::Down | KeyCode::PageDown);
        match key.code {
            KeyCode::Left => {
                self.mode = Mode::Nav(match column {
                    Column::Pages => Column::Editor,
                    _ => Column::Journals,
                });
            }
            KeyCode::Right => {
                self.mode = Mode::Nav(match column {
                    Column::Journals => Column::Editor,
                    _ => Column::Pages,
                });
            }
            KeyCode::Up | KeyCode::Down => self.step(column, down, 1, fx),
            KeyCode::PageUp | KeyCode::PageDown => {
                let rows = self.list_rows(size).max(1);
                self.step(column, down, rows, fx);
            }
            KeyCode::Esc | KeyCode::Enter => self.mode = Mode::Edit,
            KeyCode::Char('g') => {
                let selected = self
                    .graphs
                    .iter()
                    .position(|g| g.id == self.graph.id)
                    .unwrap_or(0);
                self.mode = Mode::Graphs {
                    selected,
                    input: None,
                    error: None,
                };
                self.journals_top = 0;
            }
            KeyCode::Char('r') if is_journal_name(&self.page) => {
                self.set_alert("Journals can't be renamed".into());
            }
            KeyCode::Char('r') => {
                self.popup = Some(Popup::Rename {
                    input: LineInput::new(&self.page),
                    error: None,
                });
            }
            _ => {}
        }
    }

    fn graphs_key(&mut self, key: KeyEvent, fx: &mut Vec<Effect>) {
        let count = self.graphs.len();
        let Mode::Graphs {
            selected,
            input,
            error,
        } = &mut self.mode
        else {
            return;
        };
        if let Some(field) = input {
            match key.code {
                KeyCode::Esc => (*input, *error) = (None, None),
                KeyCode::Enter => {
                    let name = field.text().trim().to_string();
                    if name.is_empty() {
                        *error = Some("Enter a name".into());
                    } else if self.graphs.iter().any(|g| g.name == name) {
                        *error = Some("That name is already used".into());
                    } else {
                        self.flush(fx);
                        fx.push(Effect::CreateGraph {
                            name,
                            leave: self.page.clone(),
                        });
                        self.loading = true;
                    }
                }
                _ => {
                    field.key(key);
                }
            }
            return;
        }
        match key.code {
            KeyCode::Up => *selected = selected.saturating_sub(1),
            KeyCode::Down => *selected = (*selected + 1).min(count),
            KeyCode::Esc => self.mode = Mode::Nav(Column::Journals),
            KeyCode::Enter => self.activate_graph(fx),
            _ => {}
        }
    }

    /// Opens the selected graph, or starts the "+ New graph" field.
    fn activate_graph(&mut self, fx: &mut Vec<Effect>) {
        let Mode::Graphs {
            selected, input, ..
        } = &mut self.mode
        else {
            return;
        };
        match self.graphs.get(*selected) {
            None => *input = Some(LineInput::new("")),
            Some(graph) if graph.id == self.graph.id => self.mode = Mode::Nav(Column::Journals),
            Some(graph) => {
                let id = graph.id;
                self.flush(fx);
                fx.push(Effect::OpenGraph {
                    id,
                    leave: self.page.clone(),
                });
                self.loading = true;
            }
        }
    }

    fn popup_key(&mut self, key: KeyEvent, fx: &mut Vec<Effect>) {
        match (&mut self.popup, key.code) {
            (_, KeyCode::Esc) | (Some(Popup::Merge { .. }), KeyCode::Char('n')) => {
                self.popup = None;
            }
            (Some(Popup::Rename { input, error }), KeyCode::Enter) => {
                let new = input.text().trim().to_string();
                let problem = if !is_valid_name(&new) {
                    Some("Names can't be empty or contain [ or ]")
                } else if is_journal_name(&new) {
                    Some("A page can't be renamed to a date")
                } else if new == self.page {
                    Some("That is the current name")
                } else {
                    None
                };
                if let Some(problem) = problem {
                    *error = Some(problem.into());
                } else {
                    self.flush(fx);
                    fx.push(Effect::Rename {
                        old: self.page.clone(),
                        new,
                        merge: false,
                    });
                    self.loading = true;
                }
            }
            (Some(Popup::Rename { input, error }), _) => {
                *error = None;
                input.key(key);
            }
            (Some(Popup::Merge { old, new }), KeyCode::Char('y')) => {
                fx.push(Effect::Rename {
                    old: old.clone(),
                    new: new.clone(),
                    merge: true,
                });
                self.popup = None;
                self.loading = true;
            }
            _ => {}
        }
    }

    // ---- Mouse ---------------------------------------------------------

    pub fn mouse(&mut self, mouse: MouseEvent, size: (u16, u16), fx: &mut Vec<Effect>) {
        if self.loading || self.popup.is_some() {
            return;
        }
        let regions = self.regions(size);
        let at = ratatui::layout::Position::new(mouse.column, mouse.row);
        let (in_journals, in_pages, in_page) = (
            regions.journals.contains(at),
            regions.pages.contains(at),
            regions.page.contains(at),
        );
        let scroll = |value: &mut usize, down: bool, len: usize| {
            *value = if down {
                (*value + WHEEL_LINES).min(len.saturating_sub(1))
            } else {
                value.saturating_sub(WHEEL_LINES)
            };
        };
        match mouse.kind {
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                let down = mouse.kind == MouseEventKind::ScrollDown;
                if in_journals {
                    // The days go back without end; the graphs don't.
                    let len = match &self.mode {
                        Mode::Graphs { .. } => self.graphs.len() + 1,
                        _ => usize::MAX,
                    };
                    scroll(&mut self.journals_top, down, len);
                } else if in_pages {
                    let mut top = self.lists.pages_top;
                    scroll(&mut top, down, self.lists.pages_total);
                    fx.push(Effect::View {
                        view: self.view.clone(),
                        pages_top: Some(top),
                    });
                } else if in_page {
                    let len = self.doc().len();
                    scroll(&mut self.top, down, len);
                }
            }
            MouseEventKind::Down(MouseButton::Left) if in_pages => {
                let row = usize::from(mouse.row - regions.pages.y);
                if let Some(name) = self.lists.pages.get(row).cloned() {
                    self.go(name, true, fx);
                }
            }
            MouseEventKind::Down(MouseButton::Left) if in_journals => {
                let row = self.journals_top + usize::from(mouse.row - regions.journals.y);
                if let Mode::Graphs {
                    selected,
                    input: None,
                    ..
                } = &mut self.mode
                {
                    if row <= self.graphs.len() {
                        *selected = row;
                        self.activate_graph(fx);
                    }
                } else if let Some(name) = self.day_at(row) {
                    self.go(name, true, fx);
                }
            }
            MouseEventKind::Down(MouseButton::Left) if in_page => {
                let row = self.top + usize::from(mouse.row - regions.page.y);
                let Some(DocLine::Text { section, row }) = self.doc().into_iter().nth(row) else {
                    return;
                };
                let x = usize::from(mouse.column - regions.page.x)
                    .saturating_sub(usize::from(TEXT_INDENT));
                let column = column_at(&self.sections[section].text.lines()[row], self.hscroll + x);
                if let Some(name) = reference_at(&self.sections[section].text.lines()[row], column)
                {
                    self.go(name, true, fx);
                    return;
                }
                // Focusing may drop an emptied section before this one.
                let before = self.sections.len();
                self.focus_section(section, fx);
                let jump = CursorMove::Jump(
                    u16::try_from(row).unwrap_or(u16::MAX),
                    u16::try_from(column).unwrap_or(u16::MAX),
                );
                self.sections[self.focus].text.move_cursor(jump);
                debug_assert!(self.sections.len() == before || self.focus == section - 1);
                self.mode = Mode::Edit;
                self.keep_cursor_visible(size);
            }
            _ => {}
        }
    }

    // ---- Scrolling -----------------------------------------------------

    /// Scrolls the page area and the lists so the cursor and the selection are in view.
    fn keep_cursor_visible(&mut self, size: (u16, u16)) {
        let regions = self.regions(size);
        let (row, column) = self.sections[self.focus].text.cursor();
        let line = self
            .doc()
            .iter()
            .position(|l| {
                *l == DocLine::Text {
                    section: self.focus,
                    row,
                }
            })
            .unwrap_or(0);
        fit(&mut self.top, line, usize::from(regions.page.height));

        let x = display_width(&self.sections[self.focus].text.lines()[row], column);
        let width = regions.page.width.saturating_sub(2 * TEXT_INDENT);
        fit(&mut self.hscroll, x, usize::from(width));

        // The pages list is scrolled by the backend, which knows where the page is in it.
        let selected = match &self.mode {
            Mode::Graphs { selected, .. } => Some(*selected),
            _ => self.day_index(&self.page),
        };
        if let Some(selected) = selected {
            let rows = usize::from(regions.journals.height);
            fit(&mut self.journals_top, selected, rows);
        }
    }

    // ---- Replies -------------------------------------------------------

    pub fn reply(&mut self, reply: Reply, size: (u16, u16)) {
        match reply {
            Reply::Lists(lists) => self.lists = lists,
            Reply::Stay => self.loading = false,
            Reply::Page {
                page,
                lists,
                removed,
            } => {
                self.lists = lists;
                self.set_page(page);
                self.popup = None;
                if let Some(page) = removed.filter(|p| !p.is_journal) {
                    self.set_alert(removed_alert(&page.name));
                }
            }
            Reply::Saved {
                created,
                removed,
                lists,
            } => {
                self.lists = lists;
                self.created.extend(created);
                for page in removed {
                    // Data rule 2: pages that only existed during this visit vanish silently.
                    if !self.created.remove(&page.name) && !page.is_journal {
                        self.set_alert(removed_alert(&page.name));
                    }
                }
            }
            Reply::NeedsMerge { old, new } => {
                self.loading = false;
                self.popup = Some(Popup::Merge { old, new });
            }
            Reply::Session(Err(message)) | Reply::Error(message) => {
                self.loading = false;
                match (&mut self.popup, &mut self.mode) {
                    (Some(Popup::Rename { error, .. }), _)
                    | (
                        None,
                        Mode::Graphs {
                            input: Some(_),
                            error,
                            ..
                        },
                    ) => {
                        *error = Some(message);
                    }
                    _ => self.set_alert(message),
                }
            }
            Reply::Session(Ok(_)) | Reply::Bye => {} // handled by `App`
        }
        self.keep_cursor_visible(size);
    }
}

fn removed_alert(name: &str) -> String {
    format!("Removed page \"{name}\": no content, no references")
}

/// Adjusts `start` so that `target` is inside a window of `len`.
fn fit(start: &mut usize, target: usize, len: usize) {
    if target < *start {
        *start = target;
    } else if len > 0 && target >= *start + len {
        *start = target + 1 - len;
    }
}

/// A tab is drawn as one space.
#[must_use]
pub fn char_width(c: char) -> usize {
    if c == '\t' { 1 } else { c.width().unwrap_or(0) }
}

/// Screen columns taken by the first `chars` characters of `line`.
#[must_use]
pub fn display_width(line: &str, chars: usize) -> usize {
    line.chars().take(chars).map(char_width).sum()
}

/// The character index at screen column `x` of `line` (clamped to its end).
fn column_at(line: &str, x: usize) -> usize {
    let mut width = 0;
    for (index, c) in line.chars().enumerate() {
        width += char_width(c);
        if width > x {
            return index;
        }
    }
    line.chars().count()
}

/// The page referenced at character `column` of `line`, if any.
fn reference_at(line: &str, column: usize) -> Option<String> {
    let byte = line
        .char_indices()
        .nth(column)
        .map_or(line.len(), |(i, _)| i);
    // Inclusive end: the cursor right after `]]` still counts.
    ref_spans(line)
        .into_iter()
        .find(|span| span.range.start <= byte && byte <= span.range.end)
        .map(|span| span.name)
}
