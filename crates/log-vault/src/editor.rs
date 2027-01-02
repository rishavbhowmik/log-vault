//! The editor screen's state: the two lists, page area, modes, popups.

use std::collections::{HashMap, HashSet};
use std::mem::discriminant;
use std::ops::Range;

use chrono::{Days, NaiveDate};
use lv_core::{
    Block, LinkForm, STATES, Uuid, block_ref_text, is_journal_name, is_valid_name, journal_date,
    moved, name_key, parent, state_index, state_of, tree, typed_link,
};
use lv_store::{BlockOffers, Error, FileInfo, GraphInfo, Id, PageInfo};
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Margin, Position, Rect};

use crate::backend::{Effect, LinkedData, Lists, PageData, Reply, Session, View};
use crate::config::{Config, KeyBind, KeySet, Wrap};
use crate::desktop::Work;
use crate::files::{self, FileList};
use crate::history::{History, Kind, Place};
use crate::input::LineInput;
use crate::links::{
    Drawn, Link, LinkRow, Shown, Targets, link_at, link_near, link_rows, offered, rows_in_view,
};
use crate::outline::{self, Row, line_of, position_at, screen_lines, text_line, width};
use crate::search::{Action, Search, find_all};
use crate::suggest::{MAX_OFFERS, Offers, Suggest};

/// Said for the task key while task tracking is off.
pub const TASKS_OFF: &str = "Task tracking is off";

/// Said when a page is renamed to the name it has.
pub const CURRENT_NAME: &str = "That is the current name";

/// Ticks (100 ms each) without typing before an automatic save.
pub const SAVE_AFTER_TICKS: usize = 8;
/// Ticks a message stays on screen.
const ALERT_TICKS: usize = 60;
/// Columns the text sits inside its section's box: the border and a space.
pub const TEXT_INDENT: u16 = 2;
/// Columns of the `- ` drawn before a block.
pub const MARKER: usize = 2;
/// Columns of the `# ` drawn before a name in the pages list.
pub const NAME_MARK: usize = 2;
/// Columns always left for a block's text, however deep it is.
const MIN_TEXT: usize = 10;
/// The width of the journals column, and the narrowest the pages list gets
/// when the terminal has room: a date, its marker, and the borders.
const LIST_WIDTH: u16 = 14;
/// The rows of the tasks box with its borders, and the fewest rows of names
/// the pages list keeps under it. With less room the box is not shown.
const TASKS_HEIGHT: u16 = 6;
const MIN_PAGES_ROWS: u16 = 5;
const WHEEL_LINES: usize = 3;
/// The width of the box of links where there is room, and the columns beside
/// the text in it: the borders, the marker, the kind of link and the gaps.
const LINK_BOX_WIDTH: u16 = 60;
const LINK_BOX_SIDES: usize = 12;
/// What the first undo with nothing to undo says on such a page.
pub const STALE: &str = "Nothing to undo: this page was changed from another page";

/// The three columns of the screen. The right one holds two boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    /// Left: journals, one row per day.
    Journals,
    /// Middle: the open page.
    Editor,
    /// Right, above the pages: the task states.
    Tasks,
    /// Right: all other pages.
    Pages,
}

pub enum Mode {
    Edit,
    /// Arrow keys move around the screen. One column has the focus.
    Nav(Column),
    /// The left panel lists graphs. `input` is the name field of the selected
    /// row: a new name for that graph, or the name of a new graph on "+ New graph".
    Graphs {
        selected: usize,
        input: Option<LineInput>,
        error: Option<String>,
    },
}

pub enum Popup {
    /// The links of a block, to open one.
    Links { links: Vec<Link>, selected: usize },
    Rename {
        input: LineInput,
        error: Option<String>,
    },
    Merge {
        old: String,
        new: String,
        /// Which pages already exist, in the store's words.
        question: String,
        /// The only page that exists is the one the rename lands on.
        alone: bool,
    },
}

pub enum SectionKind {
    /// The page's own blocks.
    Own,
    /// A linked reference: a block on page `source`, edited in place.
    Linked { key: u64, source: String },
}

/// One editable part of the page area: a box of blocks.
pub struct Section {
    pub kind: SectionKind,
    /// The blocks above a linked reference on its page, outermost first.
    /// Shown dim over its rows; never edited here.
    pub above: Vec<(Uuid, String)>,
    /// Its blocks. Never empty: an empty section has one empty block.
    pub rows: Vec<Row>,
    pub dirty: bool,
}

impl Section {
    fn new(kind: SectionKind, above: Vec<(Uuid, String)>, blocks: Vec<Block>) -> Self {
        Self {
            kind,
            above,
            rows: outline::rows_from_blocks(blocks),
            dirty: false,
        }
    }

    fn linked(linked: LinkedData) -> Self {
        let LinkedData {
            key,
            source,
            above,
            blocks,
        } = linked;
        Self::new(SectionKind::Linked { key, source }, above, blocks)
    }

    /// The blocks that are stored for this section.
    #[must_use]
    pub fn blocks(&self) -> Vec<Block> {
        outline::blocks_from_rows(&self.rows)
    }

    /// The handle of a linked reference. `None` for the page's own blocks.
    fn key(&self) -> Option<u64> {
        match self.kind {
            SectionKind::Own => None,
            SectionKind::Linked { key, .. } => Some(key),
        }
    }

    fn is_blank(&self) -> bool {
        self.rows.iter().all(|row| row.text.trim().is_empty())
    }

    /// A linked reference emptied of all text. It is deleted from its source
    /// page, but only when you leave this page: until then you may be
    /// retyping it, or undo the emptying.
    fn waits(&self) -> bool {
        matches!(self.kind, SectionKind::Linked { .. }) && self.is_blank()
    }
}

/// One row of the page area, which scrolls as a single document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocLine {
    /// Screen line `line` of a block: the bytes `range` of its text.
    Text {
        section: usize,
        row: usize,
        line: usize,
        range: Range<usize>,
    },
    /// The top border of a section's box, with this part of its title.
    Top(usize, Range<usize>),
    /// More of a long title, when titles wrap.
    TitleRest(usize, Range<usize>),
    /// Block number `level` of the blocks above a linked reference.
    Above {
        section: usize,
        level: usize,
    },
    Bottom(usize),
    /// The "Hierarchy" title.
    Hierarchy,
    /// Row number this of the hierarchy list: a page under the open one.
    Child(usize),
    /// The "Linked references" title.
    Title,
    /// "(none)".
    Empty,
}

/// What is remembered about a page after leaving it, until the app quits.
struct Remembered {
    /// The page as it should come back from the database. If it comes back
    /// different, it was changed from elsewhere and the rest is dropped.
    expect: Vec<(String, Vec<Block>)>,
    rows: Vec<Vec<Row>>,
    cursor: Place,
    top: usize,
    history: History,
}

/// What is remembered until the app quits: the cursor and undo history of
/// each page, and whether the bottom bar is open. In memory only, so deleted text held for undo is gone when the app quits.
#[derive(Default)]
pub struct Memory {
    pages: HashMap<(Id, String), Remembered>,
    /// The bottom bar shows the shortcuts.
    pub bar_open: bool,
}

/// Where things are on screen. Shared by drawing and mouse handling.
#[derive(Debug, Clone, Copy)]
pub struct Regions {
    pub journals_frame: Rect,
    pub pages_frame: Rect,
    /// The box with the task states. No rows when it is not shown.
    pub tasks_frame: Rect,
    /// Inside the frames' borders.
    pub journals: Rect,
    pub pages: Rect,
    pub tasks: Rect,
    /// The page area. It has no frame: every section draws its own box.
    pub page: Rect,
    pub status: Rect,
}

/// Where the box of links is on screen. Shared by drawing and the mouse.
#[derive(Debug, Clone)]
pub struct LinkBox {
    pub frame: Rect,
    /// The rows of links. The hint is on the row under it.
    pub inside: Rect,
    pub rows: Vec<LinkRow>,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts about the screen, not one state"
)]
pub struct Editor {
    pub graph: GraphInfo,
    pub graphs: Vec<GraphInfo>,
    /// The rows of the two lists that are in view. Never the whole graph.
    pub lists: Lists,
    pub today: String,
    /// Name of the open page.
    pub page: String,
    /// The open page's name as its box shows it: `a / b / c` in a hierarchy.
    title: String,
    /// The hierarchy list: the pages under the open one, each with how deep
    /// it is and its full name. Read-only.
    pub children: Vec<(usize, String)>,
    /// The row of the hierarchy list that is selected, when moving around.
    pub child: Option<usize>,
    /// `sections[0]` is the page's own blocks; the rest are linked references.
    /// In a block view there is one section only: the block, as a linked
    /// reference of the page it is on.
    pub sections: Vec<Section>,
    /// What the block references on screen show.
    pub targets: Targets,
    /// The page area shows one block of the page `page` alone.
    pub block_view: bool,
    /// The block of the block view was deleted: the whole page opens instead.
    gone: bool,
    /// The block being edited and the position in its text.
    pub cursor: Place,
    /// Where the selection started, in the cursor's block.
    anchor: Option<usize>,
    /// The screen column Up and Down try to stay in.
    goal: Option<usize>,
    pub mode: Mode,
    pub popup: Option<Popup>,
    /// The search screen, when it is open.
    pub search: Option<Search>,
    /// The files list, when it is open.
    pub files: Option<FileList>,
    /// Page names offered for the link being typed.
    pub suggest: Option<Suggest>,
    /// Counts the questions sent for search and suggestions, to tell their answers apart.
    asked: u64,
    /// The block to put the cursor in once its page is open, and the words to
    /// put it at: a text result of the search.
    jump: Option<(Uuid, String)>,
    /// Pages opened before this one, newest first. Offered for a link with no name yet.
    recent: Vec<String>,
    pub fullscreen: bool,
    /// First visible row of the page document, and columns scrolled sideways.
    pub top: usize,
    pub hscroll: usize,
    /// First visible row of the journals list (or of the graphs shown there).
    /// Row 0 is the newest day.
    pub journals_top: usize,
    pub alert: Option<String>,
    /// The top row the pages list was last scrolled to, until the backend
    /// has loaded it. The next step of the wheel counts from here.
    pages_top: Option<usize>,
    /// A page or graph is being opened: input waits for it.
    pub loading: bool,
    alert_ticks: usize,
    idle_ticks: usize,
    /// Pages to go back to with Ctrl-O.
    back: Vec<String>,
    /// Pages created by references typed during this visit. Their removal
    /// is not announced (docs/concepts.md, "When a page exists").
    created: HashSet<String>,
    page_percent: u16,
    pub wrap: Wrap,
    pub(crate) keys: KeySet,
    /// Task tracking is on.
    pub(crate) tasks: bool,
    pub(crate) search_key: char,
    left_click_asks: bool,
    /// Undo steps of the open page.
    history: History,
    /// The open page's undo steps were dropped: it changed while you were away.
    stale: bool,
    /// Text last copied or cut here.
    clipboard: String,
    pub memory: Memory,
    /// The view the backend was last told about.
    view: View,
}

impl Editor {
    #[must_use]
    pub fn new(session: Session, today: String, config: &Config, memory: Memory) -> Self {
        let mut editor = Self {
            graph: session.graph,
            graphs: session.graphs,
            lists: session.lists,
            today,
            page: String::new(),
            title: String::new(),
            children: Vec::new(),
            child: None,
            sections: Vec::new(),
            targets: Targets::new(),
            block_view: false,
            gone: false,
            cursor: Place::default(),
            anchor: None,
            goal: None,
            mode: Mode::Edit,
            popup: None,
            search: None,
            files: None,
            suggest: None,
            asked: 0,
            jump: None,
            recent: Vec::new(),
            fullscreen: false,
            top: 0,
            hscroll: 0,
            journals_top: 0,
            alert: None,
            pages_top: None,
            loading: false,
            alert_ticks: 0,
            idle_ticks: 0,
            back: Vec::new(),
            created: HashSet::new(),
            page_percent: config.editor_width_percent,
            wrap: config.wrap,
            keys: config.keys,
            tasks: config.tasks,
            search_key: config.search,
            left_click_asks: config.left_click_asks,
            history: History::default(),
            stale: false,
            clipboard: String::new(),
            memory,
            view: View::default(),
        };
        editor.set_page(session.page);
        editor
    }

    /// Takes over settings changed on the options screen.
    pub fn apply(&mut self, config: &Config) {
        self.page_percent = config.editor_width_percent;
        self.wrap = config.wrap;
        (self.keys, self.tasks) = (config.keys, config.tasks);
        self.search_key = config.search;
        self.left_click_asks = config.left_click_asks;
    }

    /// What the database should give back for the page as it is now.
    fn expected(&self) -> Vec<(String, Vec<Block>)> {
        let sections = self.sections.iter().enumerate();
        sections
            .map(|(index, section)| {
                // A line that is only `-` comes back as an empty block. At
                // the end of a box that is only a place to type.
                let mut stored = section.blocks();
                let used = stored.iter().rposition(|b| !b.content.is_empty());
                stored.truncate(used.map_or(0, |last| last + 1));
                (self.section_title(index).to_string(), stored)
            })
            .collect()
    }

    /// Keeps the cursor and the undo steps of the open page for when you
    /// come back to it. Call after its last save.
    pub fn remember(&mut self) {
        self.settle();
        // A block view is not a place to come back to: its block may move.
        if self.sections.is_empty() || self.block_view {
            return;
        }
        let key = (self.graph.id, self.page.clone());
        // A deleted linked reference won't come back: nothing to return to.
        if self.sections.iter().any(Section::waits) {
            self.memory.pages.remove(&key);
            return;
        }
        let remembered = Remembered {
            expect: self.expected(),
            rows: self.sections.iter().map(|s| s.rows.clone()).collect(),
            cursor: self.cursor,
            top: self.top,
            history: std::mem::take(&mut self.history),
        };
        self.memory.pages.insert(key, remembered);
    }

    fn set_page(&mut self, page: PageData) {
        self.remember();
        self.suggest = None;
        // The page being left is the most recent one; the open page is not offered.
        let left = std::mem::replace(&mut self.page, page.name);
        self.recent
            .retain(|name| *name != left && *name != self.page);
        if !left.is_empty() && left != self.page {
            self.recent.insert(0, left);
            self.recent.truncate(MAX_OFFERS);
        }
        self.title = if parent(&self.page).is_some() {
            crumbs(&self.page)
        } else {
            self.page.clone()
        };
        self.children = tree(&self.page, &page.children);
        self.child = None;
        (self.block_view, self.gone) = (page.block, false);
        self.targets = page.targets;
        self.sections = if page.block {
            Vec::new()
        } else {
            vec![Section::new(SectionKind::Own, Vec::new(), page.own)]
        };
        self.sections
            .extend(page.linked.into_iter().map(Section::linked));
        (self.hscroll, self.anchor, self.goal) = (0, None, None);
        self.created.clear();
        self.loading = false;
        if self.block_view {
            self.history = History::default();
            (self.stale, self.top, self.cursor) = (false, 0, Place::default());
            return;
        }

        let before = self
            .memory
            .pages
            .remove(&(self.graph.id, self.page.clone()));
        self.stale = before.is_some();
        let expected = self.expected();
        let unchanged = |before: &Remembered| {
            before.expect.len() == expected.len()
                && before
                    .expect
                    .iter()
                    .zip(&expected)
                    .all(|(a, b)| a.0 == b.0 && outline::same_blocks(&a.1, &b.1))
        };
        match before {
            // Unchanged since you left: as you left it, to the letter.
            Some(before) if unchanged(&before) => {
                for (section, rows) in self.sections.iter_mut().zip(before.rows) {
                    section.rows = rows;
                }
                (self.cursor, self.top) = (before.cursor, before.top);
                self.history = before.history;
                self.stale = false;
            }
            _ => {
                self.history = History::default();
                self.top = 0;
                let own = &mut self.sections[0].rows;
                // A journal opens ready to write: in a new block at its end.
                if is_journal_name(&self.page) && own.last().is_some_and(|r| !r.text.is_empty()) {
                    own.push(Row::new(0, String::new()));
                }
                let row = if is_journal_name(&self.page) {
                    own.len() - 1
                } else {
                    0
                };
                self.cursor = Place {
                    section: 0,
                    row,
                    at: 0,
                };
            }
        }
    }

    /// The page was not left after all. Linked references that were emptied
    /// were already deleted by the save before leaving: their boxes go, so
    /// nothing can be typed into a block that no longer exists.
    fn stayed(&mut self) {
        self.loading = false;
        let gone = |s: &Section| s.waits() && !s.dirty;
        if !self.sections.iter().any(gone) {
            return;
        }
        self.settle();
        if self.block_view {
            // Nothing is left to show: the whole page opens at the next chance.
            self.gone = true;
            self.history = History::default();
            return;
        }
        self.sections.retain(|s| !gone(s));
        // The undo steps name boxes by their number, which has changed.
        self.history = History::default();
        self.cursor = Place::default();
        (self.anchor, self.goal) = (None, None);
    }

    /// The box of the linked reference `key`, or of the page's own text,
    /// could not be saved: it is unsaved again, so the next save tries again.
    pub fn not_saved(&mut self, key: Option<u64>) {
        let failed = self.sections.iter_mut().find(|s| s.key() == key);
        if let Some(section) = failed {
            section.dirty = true;
        }
    }

    /// The pages to go back to and the recent pages follow a rename.
    fn follow_rename(&mut self, old: &str, new: &str) {
        for name in self.back.iter_mut().chain(&mut self.recent) {
            if let Some(to) = moved(name, old, new) {
                *name = to;
            }
        }
        // Two of them may have become one page, or the open one.
        let mut seen = HashSet::from([self.page.clone()]);
        self.recent.retain(|name| seen.insert(name.clone()));
    }

    pub fn set_alert(&mut self, text: String) {
        self.alert = Some(text);
        self.alert_ticks = ALERT_TICKS;
    }

    // ---- Derived views -------------------------------------------------

    /// The newest day of the journals list: today. Days after it are not
    /// listed, written or not; they are reached by links and search.
    fn first_day(&self) -> NaiveDate {
        self.today.parse().unwrap_or_default()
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
        let day = journal_date(name)?;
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

    /// Rows of the journals list and of the pages list on a screen of this
    /// size, also when a list is hidden.
    fn list_rows(&self, size: (u16, u16)) -> (usize, usize) {
        let regions = self.regions(size);
        let rows = |frame: Rect| usize::from(frame.height.saturating_sub(2));
        (rows(regions.journals_frame), rows(regions.pages_frame))
    }

    /// Whether the box with the task states has room on a screen of this size.
    fn shows_tasks(&self, size: (u16, u16)) -> bool {
        self.regions(size).tasks_frame.height > 0
    }

    /// Whether a block is drawn as finished: it is DONE, and not the block
    /// with the cursor.
    #[must_use]
    pub fn is_finished(&self, section: usize, row: usize) -> bool {
        self.tasks
            && !self.is_editing(section, row)
            && state_of(&self.block(section, row).text) == Some("DONE")
    }

    /// Tells the backend which rows of the lists are in view, if that changed.
    fn sync_view(&mut self, size: (u16, u16), fx: &mut Vec<Work>) {
        let (days, rows) = self.list_rows(size);
        let day = |row: usize| self.day_at(self.journals_top + row).unwrap_or_default();
        let view = View {
            from: day(days.saturating_sub(1)),
            to: day(0),
            rows,
        };
        if view != self.view {
            self.view.clone_from(&view);
            fx.push(Work::App(Effect::View {
                view,
                pages_top: None,
            }));
        }
    }

    /// Text above a section's box: the page it is stored in.
    #[must_use]
    pub fn section_title(&self, section: usize) -> &str {
        match &self.sections[section].kind {
            SectionKind::Own => &self.title,
            SectionKind::Linked { source, .. } => source,
        }
    }

    /// The block with the cursor.
    fn row(&self) -> &Row {
        self.block(self.cursor.section, self.cursor.row)
    }

    /// A block by its place on the page. A place that doesn't exist is a bug.
    /// It stops the app here, so that no change reaches the wrong block.
    pub(crate) fn block(&self, section: usize, row: usize) -> &Row {
        &self.sections[section].rows[row]
    }

    /// The selected part of the cursor's block, if any.
    #[must_use]
    pub fn selection(&self) -> Option<Range<usize>> {
        let anchor = self.anchor.filter(|anchor| *anchor != self.cursor.at)?;
        Some(anchor.min(self.cursor.at)..anchor.max(self.cursor.at))
    }

    /// Where a block's text sits in a page area `page_width` wide: the
    /// columns it is indented by (before its `- `), and the columns it has.
    #[must_use]
    pub fn text_room(page_width: u16, depth: usize) -> (usize, usize) {
        let inner = usize::from(page_width.saturating_sub(2 * TEXT_INDENT));
        let indent = (depth * 2).min(inner.saturating_sub(MARKER + MIN_TEXT));
        (indent, inner.saturating_sub(indent + MARKER).max(1))
    }

    /// How deep a block is drawn: its depth, under the blocks above its box.
    #[must_use]
    pub fn drawn_depth(&self, section: usize, row: usize) -> usize {
        self.sections[section].above.len() + self.block(section, row).depth
    }

    /// Whether a block is being edited: EDIT mode, with the cursor in it.
    /// Only that block is drawn for writing. The cursor's place alone is not
    /// enough: a page keeps it while you move around in NAV mode.
    #[must_use]
    pub fn is_editing(&self, section: usize, row: usize) -> bool {
        matches!(self.mode, Mode::Edit) && (section, row) == (self.cursor.section, self.cursor.row)
    }

    /// The part `line` of a block's text as it is drawn: of its stored text
    /// while it is edited, else of [`Drawn`].
    #[must_use]
    pub fn shown(&self, section: usize, row: usize, line: Range<usize>) -> Shown {
        let text = &self.block(section, row).text;
        if self.is_editing(section, row) {
            Shown::as_stored(&text[line])
        } else {
            Drawn::new(text).row(line, &self.targets)
        }
    }

    /// The first line of a block above a linked reference, and whether the
    /// block has more lines.
    #[must_use]
    pub fn above_line(&self, section: usize, level: usize) -> (&str, bool) {
        let (_, text) = &self.sections[section].above[level];
        let first = text.split('\n').next().unwrap_or_default();
        (first, first.len() < text.len())
    }

    /// Whether a block's long lines continue on the next row.
    #[must_use]
    pub fn wraps(&self, section: usize, row: usize) -> bool {
        if self.is_editing(section, row) {
            self.wrap.focused_block
        } else {
            self.wrap.blocks
        }
    }

    /// The screen lines of the block with the cursor, or of the block the
    /// cursor is about to enter.
    fn cursor_lines(&self, section: usize, row: usize, page_width: u16) -> Vec<Range<usize>> {
        let text = &self.block(section, row).text;
        let (_, room) = Self::text_room(page_width, self.drawn_depth(section, row));
        screen_lines(text, room, self.wrap.focused_block)
    }

    /// The page area, row by row: one box per section.
    #[must_use]
    pub fn doc(&self, page_width: u16) -> Vec<DocLine> {
        let title_room = usize::from(page_width.saturating_sub(4));
        let mut doc = Vec::new();
        for (section, s) in self.sections.iter().enumerate() {
            if section == 1 && !self.block_view {
                doc.push(DocLine::Title);
            }
            let title = screen_lines(self.section_title(section), title_room, self.wrap.titles);
            let mut title = title.into_iter();
            doc.push(DocLine::Top(section, title.next().unwrap_or(0..0)));
            doc.extend(title.map(|part| DocLine::TitleRest(section, part)));
            doc.extend((0..s.above.len()).map(|level| DocLine::Above { section, level }));
            for (row, block) in s.rows.iter().enumerate() {
                let (_, room) = Self::text_room(page_width, self.drawn_depth(section, row));
                let wraps = self.wraps(section, row);
                let lines = if self.is_editing(section, row) {
                    screen_lines(&block.text, room, wraps)
                } else {
                    screen_lines(&Drawn::new(&block.text).text, room, wraps)
                };
                doc.extend(
                    lines
                        .into_iter()
                        .enumerate()
                        .map(|(line, range)| DocLine::Text {
                            section,
                            row,
                            line,
                            range,
                        }),
                );
            }
            doc.push(DocLine::Bottom(section));
            if section == 0 && !self.children.is_empty() {
                doc.push(DocLine::Hierarchy);
                doc.extend((0..self.children.len()).map(DocLine::Child));
            }
        }
        if self.sections.len() == 1 && !self.block_view {
            doc.extend([DocLine::Title, DocLine::Empty]);
        }
        doc
    }

    /// The rows of the pages list, top to bottom: the index of a name in
    /// `lists.pages`, and the part of it on that row. A wrapped name takes
    /// several rows, so fewer names fit than were loaded: the list then
    /// starts late enough to show the open page whole.
    #[must_use]
    pub fn pages_rows(&self, area: Rect) -> Vec<(usize, Range<usize>)> {
        let room = usize::from(area.width).saturating_sub(MARKER + NAME_MARK);
        let mut rows: Vec<(usize, Range<usize>)> = Vec::new();
        for (index, name) in self.lists.pages.iter().enumerate() {
            let parts = screen_lines(name, room, self.wrap.pages_list);
            rows.extend(parts.into_iter().map(|part| (index, part)));
        }
        let height = usize::from(area.height);
        let open = self.lists.pages.iter().position(|name| *name == self.page);
        let end = open
            .and_then(|open| rows.iter().rposition(|(i, _)| *i == open))
            .map_or(0, |last| last + 1);
        let mut first = end.saturating_sub(height);
        // Don't start halfway through a name, unless it is the open page.
        while rows
            .get(first)
            .is_some_and(|(i, part)| part.start > 0 && Some(*i) != open)
        {
            first += 1;
        }
        rows.into_iter().skip(first).take(height).collect()
    }

    #[must_use]
    pub fn regions(&self, (width, height): (u16, u16)) -> Regions {
        let bar = u16::try_from(1 + self.bar((width, height)).more.len()).unwrap_or(1);
        let body = height.saturating_sub(bar);
        // The journals column is as wide as a date. What it leaves is shared
        // between the page and the pages list, by the page width setting.
        let narrow = LIST_WIDTH.min(width / 4);
        let share = |of: u16| {
            let share = u32::from(of) * u32::from(100 - self.page_percent) / 100;
            u16::try_from(share).unwrap_or(0).max(narrow)
        };
        let (left, right) = match (&self.mode, self.fullscreen) {
            (Mode::Edit | Mode::Nav(Column::Editor), true) => (0, 0),
            (Mode::Nav(Column::Pages | Column::Tasks), true) => (0, width),
            (_, true) => (width, 0),
            // Graph names are not dates: the graphs list takes the room of both lists.
            (Mode::Graphs { .. }, false) => (share(width), 0),
            (_, false) => (narrow, share(width - narrow)),
        };
        let journals_frame = Rect::new(0, 0, left, body);
        let room = body >= TASKS_HEIGHT + MIN_PAGES_ROWS + 2;
        let above = if self.tasks && room { TASKS_HEIGHT } else { 0 };
        let tasks_frame = Rect::new(width - right, 0, right, above);
        let pages_frame = Rect::new(width - right, above, right, body - above);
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
            tasks_frame,
            journals: inner(journals_frame),
            pages: inner(pages_frame),
            tasks: inner(tasks_frame),
            page: Rect::new(left, 0, width - left - right, body),
            status: Rect::new(0, body, width, height - body),
        }
    }

    // ---- Saving --------------------------------------------------------

    fn save_section(&mut self, index: usize, fx: &mut Vec<Work>) {
        let section = &mut self.sections[index];
        section.dirty = false;
        let blocks = section.blocks();
        fx.push(Work::App(match &section.kind {
            SectionKind::Own => Effect::SavePage {
                page: self.page.clone(),
                blocks,
            },
            SectionKind::Linked { key, .. } => Effect::SaveLinked { key: *key, blocks },
        }));
    }

    /// Saves what is unsaved. `leaving` the page also deletes the linked
    /// references that were emptied.
    fn save(&mut self, leaving: bool, fx: &mut Vec<Work>) {
        self.settle();
        for index in 0..self.sections.len() {
            let section = &self.sections[index];
            if section.dirty && (leaving || !section.waits()) {
                self.save_section(index, fx);
            }
        }
    }

    /// Saves everything unsaved. Used before leaving the page or quitting.
    pub fn flush(&mut self, fx: &mut Vec<Work>) {
        self.save(true, fx);
    }

    /// Moves the cursor to another section, saving the one it leaves.
    fn focus_section(&mut self, to: usize, fx: &mut Vec<Work>) {
        if to != self.cursor.section {
            self.save(false, fx);
            self.cursor = Place {
                section: to,
                row: 0,
                at: 0,
            };
            (self.anchor, self.goal) = (None, None);
        }
    }

    pub fn tick(&mut self, size: (u16, u16), fx: &mut Vec<Work>) {
        if self.leave_deleted_block(fx) {
            return;
        }
        self.leave_hidden_tasks(size);
        self.sync_view(size, fx);
        if self.alert.is_some() {
            self.alert_ticks = self.alert_ticks.saturating_sub(1);
            if self.alert_ticks == 0 {
                self.alert = None;
            }
        }
        self.idle_ticks = self.idle_ticks.saturating_add(1);
        if self.idle_ticks == SAVE_AFTER_TICKS {
            // A pause also ends the run of typing that one undo takes back.
            self.save(false, fx);
        }
    }

    // ---- Navigation ----------------------------------------------------

    /// Opens another page: saves, then asks the backend. Input waits for the reply.
    fn go(&mut self, name: String, remember: bool, fx: &mut Vec<Work>) {
        if self.shows(&name) {
            return;
        }
        self.flush(fx);
        if remember {
            self.back.push(self.page.clone());
        }
        fx.push(Work::App(Effect::OpenPage {
            name,
            leave: self.page.clone(),
        }));
        self.loading = true;
    }

    /// Asks which link of a block to open, with one of them chosen already.
    /// Every way of opening a link goes through here, and `open_link` runs
    /// only after the answer.
    fn ask_link(&mut self, text: &str, chosen: Option<&Link>) {
        let links = offered(text);
        if links.is_empty() {
            self.set_alert("No link in this block".into());
            return;
        }
        let chosen = links.iter().position(|l| chosen.is_some_and(|c| c.same(l)));
        self.popup = Some(Popup::Links {
            links,
            selected: chosen.unwrap_or(0),
        });
    }

    /// Opens a link of the box, and closes the box.
    fn open_link(&mut self, chosen: usize, fx: &mut Vec<Work>) {
        let Some(Popup::Links { mut links, .. }) = self.popup.take() else {
            return;
        };
        match links.swap_remove(chosen) {
            Link::Page(name) if self.shows(&name) => {
                self.set_alert("This page is already open".into());
            }
            Link::Page(name) => self.go(name, true, fx),
            Link::Block(id) => self.open_block(id, fx),
            Link::Web(address) => fx.push(Work::OpenWeb { address }),
        }
    }

    /// The box of links on screen: its frame, the room inside for the rows,
    /// and the rows that are in view.
    #[must_use]
    pub fn link_box(&self, size: (u16, u16)) -> Option<LinkBox> {
        let Some(Popup::Links { links, selected }) = &self.popup else {
            return None;
        };
        let width = LINK_BOX_WIDTH.min(size.0);
        let room = usize::from(width).saturating_sub(LINK_BOX_SIDES);
        let mut rows = link_rows(links, &self.targets, room.max(1));
        // The rows, the hint under them, and the borders.
        let height = u16::try_from(rows.len()).unwrap_or(u16::MAX);
        let height = height.saturating_add(3).min(size.1);
        let frame = Rect::new((size.0 - width) / 2, (size.1 - height) / 2, width, height);
        let inside = Rect {
            height: height.saturating_sub(3),
            ..frame.inner(Margin::new(1, 1))
        };
        let view = rows_in_view(&rows, *selected, usize::from(inside.height));
        rows.truncate(view.end);
        rows.drain(..view.start);
        Some(LinkBox {
            frame,
            inside,
            rows,
        })
    }

    /// Puts the selection on the app's clipboard, and deletes it if `cut`.
    /// With nothing selected, copying takes a reference to the block.
    fn copy(&mut self, cut: bool) {
        if let Some(selected) = self.selection() {
            self.clipboard = self.row().text[selected].to_string();
            if cut {
                self.delete_selection();
            }
        } else if !cut {
            self.copy_reference();
        }
    }

    /// Puts a reference to the block with the cursor on the app's clipboard.
    fn copy_reference(&mut self) {
        let row = self.row();
        // An empty block may not be stored, so nothing can point at it.
        if row.text.trim().is_empty() {
            self.set_alert("An empty block can't be referred to".into());
            return;
        }
        self.clipboard = block_ref_text(row.id);
        self.set_alert("Copied a reference to this block".into());
    }

    /// Whether the page area shows the whole page `name`. A block view of
    /// one of its blocks does not.
    fn shows(&self, name: &str) -> bool {
        !self.block_view && name_key(name) == name_key(&self.page)
    }

    /// Opens a block view. Input waits for the reply.
    fn open_block(&mut self, block: Uuid, fx: &mut Vec<Work>) {
        // The block of a block view is open already.
        if self.block_view && self.block(0, 0).id == block {
            self.set_alert("This block is already open".into());
            return;
        }
        self.flush(fx);
        // From one block view to the next, back still leads out of them.
        if !self.block_view {
            self.back.push(self.page.clone());
        }
        fx.push(Work::App(Effect::OpenBlock {
            block,
            leave: self.page.clone(),
        }));
        self.loading = true;
    }

    /// Opens the block view of a block on screen.
    fn open_row(&mut self, section: usize, row: usize, fx: &mut Vec<Work>) {
        let block = self.block(section, row);
        if block.text.trim().is_empty() {
            self.set_alert("An empty block can't be opened".into());
            return;
        }
        self.open_block(block.id, fx);
    }

    /// Opens the whole page a linked reference is on, with the cursor in
    /// its block.
    fn open_source(&mut self, section: usize, remember: bool, fx: &mut Vec<Work>) {
        let SectionKind::Linked { source, .. } = &self.sections[section].kind else {
            return;
        };
        let source = source.clone();
        self.jump = Some((self.block(section, 0).id, String::new()));
        self.go(source, remember, fx);
    }

    /// One level out of a block view: the parent's block view, or the
    /// whole page from the top block.
    fn zoom_out(&mut self, fx: &mut Vec<Work>) {
        match self.sections[0].above.last() {
            Some((parent, _)) => self.open_block(*parent, fx),
            None => self.open_source(0, false, fx),
        }
    }

    /// The block of a block view may have been deleted while the view
    /// stayed (see `stayed`): the whole page opens then. `true` if it did.
    fn leave_deleted_block(&mut self, fx: &mut Vec<Work>) -> bool {
        if !std::mem::take(&mut self.gone) {
            return false;
        }
        let page = self.page.clone();
        self.go(page, false, fx);
        true
    }

    /// The box with the task states may go away while it has the focus: the
    /// pages list gets it then.
    fn leave_hidden_tasks(&mut self, size: (u16, u16)) {
        if matches!(self.mode, Mode::Nav(Column::Tasks)) && !self.shows_tasks(size) {
            self.mode = Mode::Nav(Column::Pages);
        }
    }

    /// Whether nothing is above the open page in the pages list.
    fn at_first_page(&self) -> bool {
        let lists = &self.lists;
        let first = lists.pages_top == 0 && lists.pages.first() == Some(&self.page);
        first || lists.pages_total == 0
    }

    /// Moves `steps` rows up or down in the column that has the focus.
    fn step(
        &mut self,
        column: Column,
        down: bool,
        steps: usize,
        size: (u16, u16),
        fx: &mut Vec<Work>,
    ) {
        match column {
            // From state to state; below the last one is the pages list.
            Column::Tasks => {
                let last = STATES.len() - 1;
                let to = match state_index(&self.page) {
                    Some(row) if down => row + steps,
                    Some(row) => row.saturating_sub(steps),
                    None if down => 0,
                    None => last,
                };
                if to <= last {
                    self.go(STATES[to].to_string(), true, fx);
                } else {
                    self.mode = Mode::Nav(Column::Pages);
                    self.step_page(-isize::MAX, fx);
                }
            }
            Column::Pages if !down && self.shows_tasks(size) && self.at_first_page() => {
                self.mode = Mode::Nav(Column::Tasks);
                self.go(STATES[STATES.len() - 1].to_string(), true, fx);
            }
            // From box to box. The hierarchy list is between the page's own
            // box and the linked references, and is walked row by row.
            Column::Editor => {
                let last = self.children.len().checked_sub(1);
                match (self.child, self.cursor.section, down) {
                    (Some(row), _, true) if Some(row) < last => self.child = Some(row + 1),
                    (Some(row), _, false) if row > 0 => self.child = Some(row - 1),
                    (Some(_), _, false) => self.child = None,
                    (None, 0, true) if last.is_some() => self.child = Some(0),
                    (None, 1, false) if last.is_some() => {
                        self.focus_section(0, fx);
                        self.child = last;
                    }
                    (_, section, true) if section + 1 < self.sections.len() => {
                        self.child = None;
                        self.focus_section(section + 1, fx);
                    }
                    (None, section, false) if section > 0 => self.focus_section(section - 1, fx),
                    _ => {}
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
                let by = isize::try_from(steps).unwrap_or(1);
                self.step_page(if down { by } else { -by }, fx);
            }
        }
    }

    fn step_page(&mut self, by: isize, fx: &mut Vec<Work>) {
        self.flush(fx);
        self.back.push(self.page.clone());
        fx.push(Work::App(Effect::StepPage {
            by,
            leave: self.page.clone(),
        }));
        self.loading = true;
    }

    // ---- Keys ----------------------------------------------------------

    pub fn key(&mut self, key: KeyEvent, size: (u16, u16), fx: &mut Vec<Work>) {
        if self.loading || self.leave_deleted_block(fx) {
            return;
        }
        self.leave_hidden_tasks(size);
        if self.popup.is_some() {
            self.popup_key(key, fx);
        } else if let Some(search) = &mut self.search {
            let action = search.key(key);
            self.searched(action, fx);
        } else if let Some(files) = &mut self.files {
            let action = files.key(key);
            self.listed(action, fx);
        } else if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('f') {
            self.fullscreen = !self.fullscreen;
        } else if key.code == KeyCode::Char('h') && key.modifiers.is_empty() && self.takes_h() {
            self.memory.bar_open = !self.memory.bar_open;
        } else {
            match self.mode {
                Mode::Edit => self.edit_key(key, size, fx),
                Mode::Nav(column) => self.nav_key(column, key, size, fx),
                Mode::Graphs { .. } => self.graphs_key(key, fx),
            }
        }
        // The hierarchy list has a selected row only while moving around in the page.
        if !matches!(self.mode, Mode::Nav(Column::Editor)) {
            self.child = None;
        }
        self.keep_cursor_visible(size);
        self.sync_view(size, fx);
    }

    /// A key in EDIT mode. While suggestions are open, the arrows, Enter,
    /// Tab and Esc are theirs; typing goes on and the list follows.
    fn edit_key(&mut self, key: KeyEvent, size: (u16, u16), fx: &mut Vec<Work>) {
        let cmd_enter = key.code == KeyCode::Enter && key.modifiers == KeyModifiers::SUPER;
        if cmd_enter || self.keys.task.matches(key) {
            self.suggest = None;
            self.next_task_state();
            return;
        }
        if let Some(suggest) = self.suggest.as_mut().filter(|s| s.is_shown()) {
            let choose = suggest.rows() > 0;
            match key.code {
                KeyCode::Up | KeyCode::Down if choose => suggest.step(key.code == KeyCode::Down),
                KeyCode::Enter | KeyCode::Tab if choose => self.accept_suggestion(),
                KeyCode::Esc => self.suggest = None,
                _ => return self.write_key(key, size, fx),
            }
            return;
        }
        self.write_key(key, size, fx);
    }

    /// A key in EDIT mode that is not for the suggestions: it changes the
    /// text or moves the cursor, and the suggestions follow.
    fn write_key(&mut self, key: KeyEvent, size: (u16, u16), fx: &mut Vec<Work>) {
        self.text_key(key, size, fx);
        let plain = !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER);
        let typing = match key.code {
            KeyCode::Char(_) => plain,
            KeyCode::Backspace | KeyCode::Delete => true,
            _ => false,
        };
        if typing && matches!(self.mode, Mode::Edit) {
            self.suggest_for_cursor(fx);
        } else {
            self.suggest = None;
        }
    }

    /// The task key: moves the block with the cursor to its next state. The
    /// cursor stays on its character.
    fn next_task_state(&mut self) {
        if !self.tasks {
            self.set_alert(TASKS_OFF.into());
            return;
        }
        self.edit_text(Kind::Structure, |text, at| {
            *at = outline::next_task(text, *at);
        });
    }

    /// Opens, updates or closes the suggestions for the link at the cursor.
    fn suggest_for_cursor(&mut self, fx: &mut Vec<Work>) {
        let Some(typed) = typed_link(&self.row().text, self.cursor.at) else {
            self.suggest = None;
            return;
        };
        let query = typed.name.trim().to_string();
        self.asked += 1;
        let form = typed.form;
        // No page name typed yet: the pages opened last. Else the old rows
        // stay until the answer comes, so the list doesn't flicker.
        let ask = form.close() == "))" || !query.is_empty();
        let offers = match self.suggest.take() {
            _ if !ask => Offers::Pages(self.recent.clone()),
            Some(old) if discriminant(&old.offers) == discriminant(&Offers::none(form)) => {
                old.offers
            }
            _ => Offers::none(form),
        };
        self.suggest = Some(Suggest {
            typed,
            offers,
            selected: 0,
            waiting: self.asked,
        });
        if ask {
            let id = self.asked;
            let inside = self.row().id;
            fx.push(Work::App(match form {
                LinkForm::Block => Effect::SuggestBlocks { id, query, inside },
                LinkForm::File => Effect::SuggestFiles { id, query },
                LinkForm::Labelled => Effect::SuggestTargets {
                    id,
                    query,
                    inside,
                    recent: self.recent.clone(),
                },
                _ => Effect::Suggest { id, query },
            }));
        }
    }

    /// Writes the chosen suggestion over what was typed of the link.
    fn accept_suggestion(&mut self) {
        let Some(suggest) = self.suggest.take() else {
            return;
        };
        let Some(link) = suggest.link() else {
            return;
        };
        let (text, at, start) = (&self.row().text, self.cursor.at, suggest.typed.start);
        if start > at || !text.is_char_boundary(start) {
            return;
        }
        // Inside a link that was already closed: its end is replaced too.
        let close = suggest.typed.form.close();
        let closed = text[at..].starts_with(close);
        let end = if closed { at + close.len() } else { at };
        self.edit_text(Kind::Structure, |text, at| {
            text.replace_range(start..end, &link);
            *at = start + link.len();
        });
        // Its text is known, so it needn't wait for the next save to show.
        match suggest.offers {
            Offers::Pages(_) => {}
            Offers::Blocks(found) => self.now_shown(found, suggest.selected),
            Offers::Targets(names, found) => {
                if let Some(block) = suggest.selected.checked_sub(names.len()) {
                    self.now_shown(found, block);
                }
            }
            Offers::Files(mut files) => {
                let file = files.swap_remove(suggest.selected);
                self.targets.insert(file.id, file.name);
            }
        }
    }

    /// The block that was chosen shows its text in the reference at once.
    fn now_shown(&mut self, mut found: BlockOffers, chosen: usize) {
        let hit = found.blocks.swap_remove(chosen);
        self.targets.insert(hit.block, hit.content);
    }

    // ---- Search --------------------------------------------------------

    /// Does what a key on the search screen asked for.
    /// Whether the search screen or the files list is over the page.
    pub(crate) fn is_covered(&self) -> bool {
        self.search.is_some() || self.files.is_some()
    }

    /// Does what a key in the files list asked for.
    fn listed(&mut self, action: files::Action, fx: &mut Vec<Work>) {
        match action {
            files::Action::Nothing => {}
            files::Action::Close => self.files = None,
            files::Action::Find(name) => {
                self.files = None;
                let action = self.search.insert(Search::default()).paste(&name);
                self.searched(action, fx);
            }
            files::Action::Delete(id) => {
                fx.push(Work::App(Effect::DeleteFile { id }));
                self.loading = true;
            }
        }
    }

    /// The files that are there now. References to a deleted one are drawn as
    /// they are written from here on.
    fn set_files(&mut self, files: Vec<FileInfo>, deleted: Option<Uuid>) {
        self.loading = false;
        let Some(list) = &mut self.files else {
            self.files = Some(FileList::new(files));
            return;
        };
        let gone = list.files.iter().find(|file| Some(file.id) == deleted);
        let alert = gone.map(|file| format!("Deleted \"{}\"", file.name));
        list.receive(files);
        if let Some(id) = deleted {
            self.targets.remove(&id);
        }
        if let Some(alert) = alert {
            self.set_alert(alert);
        }
    }

    fn searched(&mut self, action: Action, fx: &mut Vec<Work>) {
        match action {
            Action::Nothing => {}
            Action::Close => self.search = None,
            Action::Ask => {
                self.asked += 1;
                if let Some(search) = &mut self.search {
                    search.waiting = self.asked;
                    fx.push(Work::App(Effect::Search {
                        id: self.asked,
                        query: search.query().to_string(),
                        pages: search.pages,
                        text: search.text,
                    }));
                }
            }
            Action::Open(name) => {
                self.search = None;
                self.go(name, true, fx);
            }
            Action::Jump { page, block } => {
                let query = self.search.take().map(|s| s.query().to_string());
                self.jump = Some((block, query.unwrap_or_default()));
                if self.shows(&page) {
                    self.land();
                } else {
                    self.go(page, true, fx);
                }
            }
        }
    }

    /// Puts the cursor at the search result that was opened, ready to edit.
    fn land(&mut self) {
        let Some((block, query)) = self.jump.take() else {
            return;
        };
        if self.block_view {
            return;
        }
        self.settle();
        let rows = &self.sections[0].rows;
        let Some((row, found)) = rows.iter().enumerate().find(|(_, r)| r.id == block) else {
            return;
        };
        let words: Vec<&str> = query.split_whitespace().collect();
        let at = find_all(&found.text, &words).first().map_or(0, |m| m.start);
        self.cursor = Place {
            section: 0,
            row,
            at,
        };
        (self.anchor, self.goal) = (None, None);
        self.mode = Mode::Edit;
    }

    /// The keys that can be changed, and the built-in Cmd+Z and Cmd+Shift+Z
    /// after them. `false` if `key` is none of them.
    fn set_key(&mut self, key: KeyEvent, fx: &mut Vec<Work>) -> bool {
        let keys = self.keys;
        if keys.cut.matches(key) {
            self.copy(true);
        } else if keys.copy.matches(key) {
            self.copy(false);
        } else if keys.paste.matches(key) {
            self.insert(&self.clipboard.clone());
        } else if keys.open_link.matches(key) {
            let (text, at) = (self.row().text.clone(), self.cursor.at);
            self.ask_link(&text, link_near(&text, at).as_ref());
        } else if keys.open_block.matches(key) {
            let Place { section, row, .. } = self.cursor;
            self.open_row(section, row, fx);
        } else if keys.back.matches(key) {
            // `go` stays when that page is the open one: on to the next.
            while !self.loading
                && let Some(previous) = self.back.pop()
            {
                self.go(previous, false, fx);
            }
        } else if keys.undo.matches(key) {
            self.undo(false);
        } else if keys.redo.matches(key) {
            self.undo(true);
        } else if KeyBind::CMD_UNDO.matches(key) {
            self.undo(false);
        } else if KeyBind::CMD_REDO.matches(key) {
            self.undo(true);
        } else {
            return false;
        }
        true
    }

    fn text_key(&mut self, key: KeyEvent, size: (u16, u16), fx: &mut Vec<Work>) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let cmd = key.modifiers.contains(KeyModifiers::SUPER);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let page_width = self.regions(size).page.width;
        let page_rows = usize::from(self.regions(size).page.height.max(1));
        if self.set_key(key, fx) {
            return;
        }
        match key.code {
            KeyCode::Esc => {
                // Save first, so the lists are up to date before you move in them.
                self.save(false, fx);
                self.mode = Mode::Nav(Column::Editor);
            }
            KeyCode::Char('k') if ctrl => {
                // To the end of the line; at the end, the line break itself.
                let (text, at) = (&self.row().text, self.cursor.at);
                let end = text_line(text, at).end;
                let to = if end == at {
                    outline::after(text, at)
                } else {
                    end
                };
                self.delete(at..to);
            }
            // A new line inside the block. Not every terminal can tell
            // Shift+Enter from Enter, so Alt+Enter and Ctrl-J do the same.
            KeyCode::Enter if shift || alt => self.insert("\n"),
            KeyCode::Char('j') if ctrl => self.insert("\n"),
            KeyCode::Enter => {
                self.delete_selection();
                self.edit(Kind::Structure, |rows, cursor| {
                    (cursor.row, cursor.at) = outline::enter(rows, cursor.row, cursor.at);
                });
            }
            // Only when the block can move: nothing changed is nothing to save.
            KeyCode::Tab | KeyCode::BackTab => {
                let Place { section, row, .. } = self.cursor;
                let mut rows = self.sections[section].rows.clone();
                let moved = if key.code == KeyCode::Tab {
                    outline::indent(&mut rows, row)
                } else {
                    outline::outdent(&mut rows, row)
                };
                if moved {
                    self.edit(Kind::Structure, |old, _| *old = rows);
                }
            }
            KeyCode::Backspace | KeyCode::Delete => self.delete_key(key.code == KeyCode::Delete),
            KeyCode::Left
            | KeyCode::Right
            | KeyCode::Up
            | KeyCode::Down
            | KeyCode::Home
            | KeyCode::End => self.move_cursor(key.code, shift, page_width, fx),
            KeyCode::Char('a') if ctrl => self.move_cursor(KeyCode::Home, false, page_width, fx),
            KeyCode::Char('e') if ctrl => self.move_cursor(KeyCode::End, false, page_width, fx),
            KeyCode::PageUp | KeyCode::PageDown => {
                let step = if key.code == KeyCode::PageUp {
                    KeyCode::Up
                } else {
                    KeyCode::Down
                };
                for _ in 0..page_rows {
                    self.move_cursor(step, false, page_width, fx);
                }
            }
            KeyCode::Char(c) if !ctrl && !alt && !cmd => self.type_char(c),
            _ => {}
        }
    }

    // ---- Editing -------------------------------------------------------

    /// Ends the run of edits that one undo takes back.
    fn settle(&mut self) {
        if let Some(section) = self.history.open_section() {
            self.history
                .commit(&self.sections[section].rows, self.cursor);
        }
    }

    /// Changes the cursor's section, as one undo step or part of a run.
    fn edit(&mut self, kind: Kind, change: impl FnOnce(&mut Vec<Row>, &mut Place)) {
        let section = self.cursor.section;
        if !self.history.continues(kind, section) {
            self.settle();
            self.history
                .begin(kind, self.cursor, &self.sections[section].rows);
        }
        change(&mut self.sections[section].rows, &mut self.cursor);
        self.sections[section].dirty = true;
        (self.idle_ticks, self.anchor, self.goal) = (0, None, None);
        if kind == Kind::Structure {
            self.settle();
        }
    }

    /// Changes only the text of the cursor's block, and the cursor's place in it.
    fn edit_text(&mut self, kind: Kind, change: impl FnOnce(&mut String, &mut usize)) {
        self.edit(kind, |rows, cursor| {
            change(&mut rows[cursor.row].text, &mut cursor.at);
        });
    }

    fn delete(&mut self, range: Range<usize>) {
        if !range.is_empty() {
            self.edit_text(Kind::Deleting, |text, at| {
                text.replace_range(range.clone(), "");
                *at = range.start;
            });
        }
    }

    fn delete_selection(&mut self) -> bool {
        let selected = self.selection();
        self.anchor = None;
        selected.map(|range| self.delete(range)).is_some()
    }

    fn type_char(&mut self, c: char) {
        self.delete_selection();
        let (text, at) = (&self.row().text, self.cursor.at);
        let line = text_line(text, at).start;
        // `- ` at the start of a line means "a new block", as in the stored text.
        if c == ' ' && text[line..at].trim_start() == "-" {
            self.edit(Kind::Structure, |rows, cursor| {
                (cursor.row, cursor.at) = outline::marker(rows, cursor.row, cursor.at);
            });
        } else {
            self.edit_text(Kind::Typing, |text, at| {
                text.insert(*at, c);
                *at += c.len_utf8();
            });
        }
    }

    /// Puts text at the cursor, as when pasting. Lines stay in the block;
    /// lines starting with `- ` become blocks.
    fn insert(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.delete_selection();
        self.edit(Kind::Structure, |rows, cursor| {
            (cursor.row, cursor.at) = outline::paste(rows, cursor.row, cursor.at, text);
        });
    }

    /// Text pasted into the terminal: into the name field that is open, or
    /// into the block being edited. Moving around, a paste does nothing.
    pub fn paste(&mut self, text: &str, size: (u16, u16), fx: &mut Vec<Work>) {
        if self.loading || self.leave_deleted_block(fx) {
            return;
        }
        self.suggest = None;
        if let Some(search) = self.search.as_mut().filter(|_| self.popup.is_none()) {
            let action = search.paste(text);
            self.searched(action, fx);
            return;
        }
        let field = match (&mut self.popup, &mut self.mode) {
            (Some(Popup::Rename { input, .. }), _) => Some(input),
            (Some(Popup::Merge { .. } | Popup::Links { .. }), _) => return,
            (None, Mode::Graphs { input, .. }) => input.as_mut(),
            _ => None,
        };
        if let Some(field) = field {
            field.paste(text);
        } else if matches!(self.mode, Mode::Edit) {
            self.insert(text);
            self.keep_cursor_visible(size);
        }
    }

    /// Backspace, or Delete with `forward`.
    fn delete_key(&mut self, forward: bool) {
        if self.delete_selection() {
            return;
        }
        let (text, at, row) = (&self.row().text, self.cursor.at, self.cursor.row);
        let rows = self.sections[self.cursor.section].rows.len();
        if forward && at < text.len() {
            self.delete(at..outline::after(text, at));
        } else if !forward && at > 0 {
            self.delete(outline::before(text, at)..at);
        } else if forward && row + 1 < rows {
            // At the end of a block: the block below joins it.
            self.edit(Kind::Structure, |rows, cursor| {
                outline::join_up(rows, cursor.row + 1);
            });
        } else if !forward && row > 0 {
            self.edit(Kind::Structure, |rows, cursor| {
                if let Some(meet) = outline::join_up(rows, cursor.row) {
                    (cursor.row, cursor.at) = (cursor.row - 1, meet);
                }
            });
        }
    }

    fn undo(&mut self, redo: bool) {
        self.settle();
        let rows = self
            .history
            .next_section(redo)
            .and_then(|section| self.sections.get_mut(section));
        let stepped = match rows {
            Some(section) => {
                section.dirty = true;
                self.history.step(redo, &mut section.rows)
            }
            None if !redo && std::mem::take(&mut self.stale) => Err(()),
            None => Ok(None),
        };
        match stepped {
            Ok(Some(place)) => {
                self.cursor = place;
                (self.idle_ticks, self.anchor, self.goal) = (0, None, None);
            }
            Ok(None) => {}
            Err(()) => self.set_alert(STALE.into()),
        }
    }

    // ---- Moving the cursor ---------------------------------------------

    /// Moves the cursor one step. With `select`, it extends the selection
    /// and stays inside the block.
    fn move_cursor(&mut self, to: KeyCode, select: bool, page_width: u16, fx: &mut Vec<Work>) {
        self.settle();
        self.anchor = match (select, self.anchor) {
            (true, None) => Some(self.cursor.at),
            (true, anchor) => anchor,
            (false, _) => None,
        };
        let Place { section, row, at } = self.cursor;
        // Not `block()`: that borrows all of `self`, and the cursor changes here.
        let text = &self.sections[section].rows[row].text;
        let lines = self.cursor_lines(section, row, page_width);
        let line = line_of(&lines, at);
        if !matches!(to, KeyCode::Up | KeyCode::Down) {
            self.goal = None;
        }
        match to {
            KeyCode::Left if at > 0 => self.cursor.at = outline::before(text, at),
            KeyCode::Right if at < text.len() => self.cursor.at = outline::after(text, at),
            KeyCode::Home => self.cursor.at = lines[line].start,
            KeyCode::End => self.cursor.at = position_at(text, &lines, line, usize::MAX),
            KeyCode::Up | KeyCode::Down => {
                let down = to == KeyCode::Down;
                let x = *self
                    .goal
                    .get_or_insert_with(|| width(&text[lines[line].start..at]));
                if down && line + 1 < lines.len() {
                    self.cursor.at = position_at(text, &lines, line + 1, x);
                } else if !down && line > 0 {
                    self.cursor.at = position_at(text, &lines, line - 1, x);
                } else if select {
                    self.cursor.at = if down { text.len() } else { 0 };
                } else if self.other_block(down, fx) {
                    // The same column, on the nearest line of that block.
                    let Place { section, row, .. } = self.cursor;
                    let text = &self.block(section, row).text;
                    let lines = self.cursor_lines(section, row, page_width);
                    let line = if down { 0 } else { lines.len() - 1 };
                    self.cursor.at = position_at(text, &lines, line, x);
                    self.goal = Some(x);
                }
            }
            // Left and Right at the ends of a block go on to its neighbour.
            KeyCode::Left | KeyCode::Right if !select => {
                let down = to == KeyCode::Right;
                if self.other_block(down, fx) && !down {
                    self.cursor.at = self.row().text.len();
                }
            }
            _ => {}
        }
    }

    /// Moves to the start of the block above or below, crossing from one
    /// section to the next so the page reads as one document. `false` at
    /// the ends of the page.
    fn other_block(&mut self, down: bool, fx: &mut Vec<Work>) -> bool {
        let Place { section, row, .. } = self.cursor;
        if down && row + 1 < self.sections[section].rows.len() {
            self.cursor.row += 1;
        } else if !down && row > 0 {
            self.cursor.row -= 1;
        } else if down && section + 1 < self.sections.len() {
            self.focus_section(section + 1, fx);
        } else if !down && section > 0 {
            self.focus_section(section - 1, fx);
            self.cursor.row = self.sections[section - 1].rows.len() - 1;
        } else {
            return false;
        }
        self.cursor.at = 0;
        true
    }

    fn nav_key(&mut self, column: Column, key: KeyEvent, size: (u16, u16), fx: &mut Vec<Work>) {
        let down = matches!(key.code, KeyCode::Down | KeyCode::PageDown);
        match key.code {
            KeyCode::Left => {
                self.mode = Mode::Nav(match column {
                    Column::Pages | Column::Tasks => Column::Editor,
                    _ => Column::Journals,
                });
            }
            KeyCode::Right => {
                self.mode = Mode::Nav(match column {
                    Column::Journals => Column::Editor,
                    Column::Tasks => Column::Tasks,
                    _ => Column::Pages,
                });
            }
            KeyCode::Up | KeyCode::Down => self.step(column, down, 1, size, fx),
            KeyCode::PageUp | KeyCode::PageDown => {
                let (days, pages) = self.list_rows(size);
                let rows = if column == Column::Journals {
                    days
                } else {
                    pages
                };
                self.step(column, down, rows.max(1), size, fx);
            }
            KeyCode::Enter if self.child.is_some() => {
                let row = self.child.and_then(|row| self.children.get(row));
                if let Some((_, name)) = row.cloned() {
                    self.go(name, true, fx);
                }
            }
            KeyCode::Esc | KeyCode::Enter => self.mode = Mode::Edit,
            KeyCode::Char('u') if self.block_view => self.zoom_out(fx),
            KeyCode::Char('u') => match parent(&self.page) {
                Some(up) => self.go(up.to_string(), true, fx),
                None => self.set_alert("This page is not under another".into()),
            },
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
            KeyCode::Char('l') => {
                fx.push(Work::App(Effect::Files));
                self.loading = true;
            }
            KeyCode::Char('r') if is_journal_name(&self.page) => {
                self.set_alert(Error::JournalRename.to_string());
            }
            KeyCode::Char('r') => {
                self.popup = Some(Popup::Rename {
                    input: LineInput::new(&self.page),
                    error: None,
                });
            }
            KeyCode::Char(c) if c == self.search_key && key.modifiers.is_empty() => {
                self.search = Some(Search::default());
            }
            _ => {}
        }
    }

    fn graphs_key(&mut self, key: KeyEvent, fx: &mut Vec<Work>) {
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
                    let renamed = self.graphs.get(*selected).map(|g| g.id);
                    let taken = |g: &GraphInfo| g.name == name && Some(g.id) != renamed;
                    if name.is_empty() {
                        *error = Some(Error::EmptyName.to_string());
                    } else if self.graphs.iter().any(taken) {
                        *error = Some(Error::NameTaken.to_string());
                    } else if let Some(id) = renamed {
                        fx.push(Work::App(Effect::RenameGraph { id, name }));
                        self.loading = true;
                    } else {
                        self.flush(fx);
                        fx.push(Work::App(Effect::CreateGraph {
                            name,
                            leave: self.page.clone(),
                        }));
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
            KeyCode::Char('r') => {
                if let Some(graph) = self.graphs.get(*selected) {
                    *input = Some(LineInput::new(&graph.name));
                }
            }
            _ => {}
        }
    }

    /// Opens the selected graph, or starts the "+ New graph" field.
    fn activate_graph(&mut self, fx: &mut Vec<Work>) {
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
                fx.push(Work::App(Effect::OpenGraph {
                    id,
                    leave: self.page.clone(),
                }));
                self.loading = true;
            }
        }
    }

    fn popup_key(&mut self, key: KeyEvent, fx: &mut Vec<Work>) {
        match (&mut self.popup, key.code) {
            (_, KeyCode::Esc) | (Some(Popup::Merge { .. }), KeyCode::Char('n')) => {
                self.popup = None;
            }
            (Some(Popup::Rename { input, error }), KeyCode::Enter) => {
                let new = input.text().trim().to_string();
                let problem = if new.is_empty() {
                    Some(Error::EmptyName.to_string())
                } else if !is_valid_name(&new) {
                    Some(Error::InvalidName.to_string())
                } else if is_journal_name(&new) {
                    Some(Error::DateName.to_string())
                } else if new == self.page {
                    Some(CURRENT_NAME.to_string())
                } else {
                    None
                };
                if let Some(problem) = problem {
                    *error = Some(problem);
                } else {
                    self.flush(fx);
                    fx.push(Work::App(Effect::Rename {
                        old: self.page.clone(),
                        new,
                        merge: false,
                    }));
                    self.loading = true;
                }
            }
            (Some(Popup::Rename { input, error }), _) => {
                *error = None;
                input.key(key);
            }
            (Some(Popup::Merge { old, new, .. }), KeyCode::Char('y')) => {
                fx.push(Work::App(Effect::Rename {
                    old: old.clone(),
                    new: new.clone(),
                    merge: true,
                }));
                self.popup = None;
                self.loading = true;
            }
            (Some(Popup::Links { .. }), KeyCode::Up | KeyCode::Down) => {
                self.choose_link(key.code == KeyCode::Down);
            }
            (Some(Popup::Links { selected, .. }), KeyCode::Enter) => {
                let chosen = *selected;
                self.open_link(chosen, fx);
            }
            // Only a web address: nothing of the journal goes to the
            // system's clipboard.
            (Some(Popup::Links { links, selected }), KeyCode::Char('c'))
                if key.modifiers.is_empty() =>
            {
                if let Link::Web(address) = &links[*selected] {
                    fx.push(Work::CopyWeb {
                        address: address.clone(),
                    });
                    self.popup = None;
                }
            }
            _ => {}
        }
    }

    // ---- Mouse ---------------------------------------------------------

    pub fn mouse(&mut self, mouse: MouseEvent, size: (u16, u16), fx: &mut Vec<Work>) {
        if self.loading || self.is_covered() {
            return;
        }
        if let Some(links) = self.link_box(size) {
            self.link_box_mouse(mouse, &links, fx);
            return;
        }
        if self.popup.is_some() {
            return;
        }
        if self.leave_deleted_block(fx) {
            return;
        }
        if matches!(mouse.kind, MouseEventKind::Down(_)) {
            self.suggest = None;
            // A click leaves the hierarchy list, wherever it lands.
            self.child = None;
        }
        let regions = self.regions(size);
        let at = Position::new(mouse.column, mouse.row);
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
                    let mut top = self.pages_top.unwrap_or(self.lists.pages_top);
                    scroll(&mut top, down, self.lists.pages_total);
                    self.pages_top = Some(top);
                    fx.push(Work::App(Effect::View {
                        view: self.view.clone(),
                        pages_top: Some(top),
                    }));
                } else if in_page {
                    let len = self.doc(regions.page.width).len();
                    scroll(&mut self.top, down, len);
                }
            }
            MouseEventKind::Down(MouseButton::Left) if regions.tasks.contains(at) => {
                let row = usize::from(mouse.row - regions.tasks.y);
                if let Some(state) = STATES.get(row) {
                    self.go((*state).to_string(), true, fx);
                }
            }
            MouseEventKind::Down(MouseButton::Left) if in_pages => {
                let row = usize::from(mouse.row - regions.pages.y);
                let rows = self.pages_rows(regions.pages);
                let index = rows.get(row).map(|(index, _)| *index);
                if let Some(name) = index.and_then(|i| self.lists.pages.get(i)).cloned() {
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
                let link = self.link_under(mouse, regions.page);
                match link.filter(|_| self.left_click_asks) {
                    Some((text, link)) => self.ask_link(&text, Some(&link)),
                    None => self.click_page(mouse, regions.page, size, fx),
                }
            }
            MouseEventKind::Down(MouseButton::Right) if in_page => {
                if let Some((text, link)) = self.link_under(mouse, regions.page) {
                    self.ask_link(&text, Some(&link));
                }
            }
            _ => {}
        }
    }

    /// Moves the choice in the box of links.
    fn choose_link(&mut self, down: bool) {
        if let Some(Popup::Links { links, selected }) = &mut self.popup {
            *selected = if down {
                (*selected + 1).min(links.len() - 1)
            } else {
                selected.saturating_sub(1)
            };
        }
    }

    /// The mouse while the box of links is open: a click on a row opens that
    /// link, a click outside closes the box, and the wheel moves the choice.
    fn link_box_mouse(&mut self, mouse: MouseEvent, links: &LinkBox, fx: &mut Vec<Work>) {
        let at = Position::new(mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::ScrollDown => self.choose_link(true),
            MouseEventKind::ScrollUp => self.choose_link(false),
            MouseEventKind::Down(_) if !links.frame.contains(at) => self.popup = None,
            MouseEventKind::Down(MouseButton::Left) if links.inside.contains(at) => {
                let row = links.rows.get(usize::from(mouse.row - links.inside.y));
                if let Some(link) = row.map(|row| row.link) {
                    self.open_link(link, fx);
                }
            }
            _ => {}
        }
    }

    /// The link under the mouse, and the text of the block it is in. Only
    /// when the pointer is on the link itself, not beside it.
    fn link_under(&self, mouse: MouseEvent, page: Rect) -> Option<(String, Link)> {
        let clicked = self.top + usize::from(mouse.row - page.y);
        let column = usize::from(mouse.column - page.x);
        // The text of the block, what is drawn of it, the part of that on this
        // row, the column where it starts, and how far it is scrolled sideways.
        let (text, drawn, part, start, scrolled) =
            match self.doc(page.width).into_iter().nth(clicked)? {
                DocLine::Text {
                    section,
                    row,
                    range,
                    ..
                } => {
                    let depth = self.drawn_depth(section, row);
                    let start = Self::text_room(page.width, depth).0 + MARKER;
                    let text = &self.block(section, row).text;
                    if self.is_editing(section, row) {
                        (text, None, range, start, self.hscroll)
                    } else {
                        (text, Some(Drawn::new(text)), range, start, 0)
                    }
                }
                DocLine::Above { section, level } => {
                    let (first, _) = self.above_line(section, level);
                    let start = Self::text_room(page.width, level).0;
                    let drawn = Drawn::new(first);
                    let part = 0..drawn.text.len();
                    let text = &self.sections[section].above[level].1;
                    (text, Some(drawn), part, start, 0)
                }
                _ => return None,
            };
        let shown = drawn.as_ref().map_or(text.as_str(), |drawn| &drawn.text);
        let shown = &shown[part.clone()];
        let x = column.checked_sub(usize::from(TEXT_INDENT) + start)? + scrolled;
        if x >= width(shown) {
            return None;
        }
        let at = part.start + byte_at(shown, x);
        let link = link_at(text, drawn.map_or(at, |drawn| drawn.stored(at)))?;
        Some((text.clone(), link))
    }

    /// A left click in the page area. On a row of the hierarchy list, a part
    /// of a title, a row above a linked reference or the `- ` of a block it
    /// opens that page or block. In the text it puts the cursor there.
    fn click_page(&mut self, mouse: MouseEvent, page: Rect, size: (u16, u16), fx: &mut Vec<Work>) {
        let width = page.width;
        let clicked = self.top + usize::from(mouse.row - page.y);
        let column = usize::from(mouse.column - page.x);
        let (section, row, line) = match self.doc(width).into_iter().nth(clicked) {
            Some(DocLine::Text {
                section, row, line, ..
            }) => (section, row, line),
            Some(DocLine::Child(row)) => {
                if let Some((_, name)) = self.children.get(row).cloned() {
                    self.go(name, true, fx);
                }
                return;
            }
            Some(DocLine::Top(section, part) | DocLine::TitleRest(section, part)) => {
                match self.sections[section].kind {
                    // The open page's title: a part of it opens that parent.
                    SectionKind::Own => {
                        let at = byte_at(&self.title[part.clone()], column.saturating_sub(2));
                        if let Some(name) = crumb_at(&self.page, part.start + at) {
                            self.go(name, true, fx);
                        }
                    }
                    // A linked reference's title: the page it is on.
                    SectionKind::Linked { .. } => self.open_source(section, true, fx),
                }
                return;
            }
            Some(DocLine::Above { section, level }) => {
                self.open_block(self.sections[section].above[level].0, fx);
                return;
            }
            _ => return,
        };
        let text = &self.block(section, row).text;
        let (indent, room) = Self::text_room(width, self.drawn_depth(section, row));
        let text_x = usize::from(TEXT_INDENT) + indent + MARKER;
        // The `- ` of a block opens the block alone.
        if line == 0 && (text_x - MARKER..text_x).contains(&column) {
            self.open_row(section, row, fx);
            return;
        }
        let x = column.saturating_sub(text_x);
        let wraps = self.wraps(section, row);
        let at = if self.is_editing(section, row) {
            let lines = screen_lines(text, room, wraps);
            position_at(text, &lines, line, x + self.hscroll)
        } else {
            let drawn = Drawn::new(text);
            let lines = screen_lines(&drawn.text, room, wraps);
            drawn.stored(position_at(&drawn.text, &lines, line, x))
        };
        self.settle();
        self.focus_section(section, fx);
        self.cursor = Place { section, row, at };
        (self.anchor, self.goal) = (None, None);
        self.mode = Mode::Edit;
        self.keep_cursor_visible(size);
    }

    // ---- Scrolling -----------------------------------------------------

    /// The row of the page document the cursor is on, or the selected row of
    /// the hierarchy list.
    fn cursor_line(&self, doc: &[DocLine], page_width: u16) -> usize {
        let Place { section, row, at } = self.cursor;
        let line = line_of(&self.cursor_lines(section, row, page_width), at);
        // In NAV mode the cursor's block may have fewer rows than while it
        // is edited: its last one then stands for the cursor's.
        let shown = doc.iter().rposition(|l| match (l, self.child) {
            (DocLine::Child(row), Some(child)) => *row == child,
            (
                DocLine::Text {
                    section: s,
                    row: r,
                    line: n,
                    ..
                },
                None,
            ) => (*s, *r) == (section, row) && *n <= line,
            _ => false,
        });
        shown.unwrap_or(0)
    }

    /// The screen row that is being typed in, if it is in the page or the
    /// graphs list.
    pub(crate) fn typing_row(&self, size: (u16, u16)) -> Option<u16> {
        if self.popup.is_some() || self.is_covered() {
            return None;
        }
        let regions = self.regions(size);
        let row = match &self.mode {
            Mode::Edit => {
                let doc = self.doc(regions.page.width);
                let line = self.cursor_line(&doc, regions.page.width);
                line.checked_sub(self.top)? + usize::from(regions.page.y)
            }
            Mode::Graphs {
                selected,
                input: Some(_),
                ..
            } => selected.checked_sub(self.journals_top)? + usize::from(regions.journals.y),
            _ => return None,
        };
        u16::try_from(row).ok()
    }

    /// Scrolls the page area and the lists so the cursor and the selection are in view.
    pub fn keep_cursor_visible(&mut self, size: (u16, u16)) {
        let regions = self.regions(size);
        let Place { section, row, at } = self.cursor;
        let lines = self.cursor_lines(section, row, regions.page.width);
        let line = line_of(&lines, at);
        // A hidden page area (full screen on a list) keeps its scroll position.
        if regions.page.width > 0 {
            let doc = self.doc(regions.page.width);
            let shown = self.cursor_line(&doc, regions.page.width);
            let rows = usize::from(regions.page.height);
            // No empty rows below the page while part of it is scrolled away.
            self.top = self.top.min(doc.len().saturating_sub(rows));
            fit(&mut self.top, shown, rows);
        }

        // Only a block that doesn't wrap scrolls sideways.
        let block = self.block(section, row);
        let (_, room) = Self::text_room(regions.page.width, self.drawn_depth(section, row));
        let x = width(&block.text[lines[line].start..at]);
        if self.wrap.focused_block {
            self.hscroll = 0;
        } else {
            fit(&mut self.hscroll, x, room);
        }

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

    /// All graphs, after one of them was renamed.
    fn set_graphs(&mut self, graphs: Vec<GraphInfo>) {
        self.loading = false;
        // The list is A→Z, so the renamed graph may have moved.
        if let Mode::Graphs {
            selected,
            input,
            error,
        } = &mut self.mode
        {
            let id = self.graphs.get(*selected).map(|g| g.id);
            *selected = graphs.iter().position(|g| Some(g.id) == id).unwrap_or(0);
            (*input, *error) = (None, None);
        }
        if let Some(current) = graphs.iter().find(|g| g.id == self.graph.id) {
            self.graph = current.clone();
        }
        self.graphs = graphs;
    }

    /// The answer to a scrolled list.
    fn set_lists(&mut self, lists: Lists) {
        // The list may have become shorter than where the wheel went.
        let last = lists.pages_total.saturating_sub(1);
        if self.pages_top.map(|top| top.min(last)) == Some(lists.pages_top) {
            self.pages_top = None;
        }
        self.lists = lists;
    }

    /// Says which pages a save removed.
    fn announce_removed(&mut self, removed: Vec<PageInfo>) {
        for page in removed {
            // Pages that only existed during this visit vanish silently.
            if !self.created.remove(&page.name) && !page.is_journal {
                self.set_alert(removed_alert(&page.name));
            }
        }
    }

    pub fn reply(&mut self, reply: Reply, size: (u16, u16)) {
        // Only an answer to something you asked for may move the page and the
        // lists. Saving and reading go on in the background.
        let in_background = matches!(
            reply,
            Reply::Lists(_) | Reply::Found { .. } | Reply::Suggested { .. } | Reply::Saved { .. }
        );
        match reply {
            Reply::Lists(lists) => self.set_lists(lists),
            Reply::Graphs(graphs) => self.set_graphs(graphs),
            Reply::Files { files, deleted } => self.set_files(files, deleted),
            Reply::Found { id, found } => {
                if let Some(search) = &mut self.search {
                    search.receive(id, found);
                }
            }
            Reply::Suggested { id, offers } => {
                if let Some(suggest) = self.suggest.as_mut().filter(|s| s.waiting == id) {
                    (suggest.offers, suggest.selected) = (offers, 0);
                }
            }
            Reply::Stay => {
                // Nothing was opened, so there is nothing to go back from.
                self.back.pop();
                self.jump = None;
                self.stayed();
            }
            Reply::Page {
                page,
                lists,
                removed,
                notice,
                renamed,
            } => {
                self.lists = lists;
                self.pages_top = None;
                self.set_page(page);
                if let Some((old, new)) = renamed {
                    self.follow_rename(&old, &new);
                }
                self.popup = None;
                self.land();
                if let Some(page) = removed.filter(|p| !p.is_journal) {
                    self.set_alert(removed_alert(&page.name));
                }
                if let Some(notice) = notice {
                    self.set_alert(notice);
                }
            }
            Reply::Saved {
                created,
                removed,
                lists,
                targets,
            } => {
                self.lists = lists;
                self.targets = targets;
                self.created.extend(created);
                self.announce_removed(removed);
            }
            Reply::NeedsMerge {
                old,
                new,
                question,
                alone,
            } => {
                self.stayed();
                self.popup = Some(Popup::Merge {
                    old,
                    new,
                    question,
                    alone,
                });
            }
            Reply::Session(Err(message)) | Reply::Error(message) => {
                self.jump = None;
                self.stayed();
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
            // Handled by `App`, or nothing to do.
            Reply::Session(Ok(_)) | Reply::NotSaved { .. } | Reply::Bye => {}
        }
        if !in_background {
            self.keep_cursor_visible(size);
        }
    }
}

fn removed_alert(name: &str) -> String {
    format!("Removed page \"{name}\": no content, no references")
}

/// Between the parts of a hierarchy name in a page's title.
const CRUMB: &str = " / ";

/// A hierarchy name as a title shows it: `a / b / c`.
fn crumbs(name: &str) -> String {
    name.replace('/', CRUMB)
}

/// The parent that the part at byte `at` of a title names: `a/b` for a
/// click on `b` in `a / b / c`. `None` on the last part (the page itself),
/// between parts, and for a page that is not in a hierarchy.
fn crumb_at(page: &str, at: usize) -> Option<String> {
    // Each parent is the start of the name. Its own part begins after its parent.
    std::iter::successors(parent(page), |name| parent(name))
        .find(|name| {
            let part = parent(name).map_or(0, |above| above.len() + 1);
            (crumbs(&name[..part]).len()..crumbs(name).len()).contains(&at)
        })
        .map(str::to_string)
}

/// The byte of `text` that is at screen column `column`.
fn byte_at(text: &str, column: usize) -> usize {
    let mut seen = 0;
    for (at, c) in text.char_indices() {
        seen += width(c.encode_utf8(&mut [0; 4]));
        if seen > column {
            return at;
        }
    }
    text.len()
}

/// Adjusts `start` so that `target` is inside a window of `len`.
fn fit(start: &mut usize, target: usize, len: usize) {
    if target < *start {
        *start = target;
    } else if len > 0 && target >= *start + len {
        *start = target + 1 - len;
    }
}
