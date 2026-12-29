//! Drawing. Reads the state, never changes it.

use lv_core::{STATES, state_index};
use ratatui::Frame;
use ratatui::layout::{Margin, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};
use unicode_width::UnicodeWidthStr;

use crate::app::{App, DbForm, FORM_FIRST_ROW, FORM_PATH_ROW, Screen};
use crate::bar::{Kind, busy, notice};
use crate::config::Config;
use crate::editor::{
    Column, DocLine, Editor, LinkBox, MARKER, Mode, NAME_MARK, Popup, TEXT_INDENT,
};
use crate::files::{self, FileList};
use crate::input::LineInput;
use crate::links::{Drawn, Link, Shown, first_line};
use crate::options::{self, Options};
use crate::outline::{char_width, line_of, screen_lines, width};
use crate::search::{GUTTER, RowKind, Search};
use crate::suggest::{Offers, Suggest, day_added};

const LABEL_WIDTH: u16 = 10;
const FORM_LEFT: u16 = 3;

pub fn render(app: &App, frame: &mut Frame) {
    match &app.screen {
        Screen::Database(form) => database(app, form, frame),
        Screen::Editor(editor) => self::editor(app, editor, frame),
    }
}

/// Draws one line of text at a row of `area`, if that row exists.
fn put(frame: &mut Frame, area: Rect, x: u16, y: u16, line: impl Into<Line<'static>>) {
    if y < area.bottom() && x < area.right() {
        frame.render_widget(
            Paragraph::new(line.into()),
            Rect::new(x, y, area.right() - x, 1),
        );
    }
}

/// Draws `[ text ]` and returns where the cursor belongs.
fn field(frame: &mut Frame, area: Rect, x: u16, y: u16, width: u16, input: &LineInput) -> Position {
    let width = usize::from(width);
    let cursor = input.cursor_column();
    // Scroll sideways so the cursor stays inside the field (even a zero-width one).
    let skip = (cursor + 1).saturating_sub(width).min(cursor);
    let shown = clip(&input.display(), skip, width);
    put(frame, area, x, y, format!("[ {shown:<width$} ]"));
    Position::new(x + 2 + u16::try_from(cursor - skip).unwrap_or(0), y)
}

fn database(app: &App, form: &DbForm, frame: &mut Frame) {
    let area = frame.area();
    let theme = &app.config;
    frame.render_widget(
        Block::bordered()
            .title(" log-vault ")
            .border_style(theme.border),
        area,
    );
    let title = if form.create {
        "Create database"
    } else {
        "Open database"
    };
    put(
        frame,
        area,
        FORM_LEFT,
        2,
        Span::styled(title, Style::new().add_modifier(Modifier::BOLD)),
    );

    // Always say which file this is: it is never typed, so this is the only place you see it.
    let path = Line::from(vec![
        Span::styled("Database  ", Style::new().fg(theme.border)),
        Span::raw(home_as_tilde(&form.path)),
    ]);
    put(frame, area, FORM_LEFT, FORM_PATH_ROW, path);
    if form.create {
        let note = "New file. Your password can't be recovered.";
        put(
            frame,
            area,
            FORM_LEFT,
            FORM_PATH_ROW + 1,
            Span::styled(note, Style::new().fg(theme.border)),
        );
    }

    let field_x = FORM_LEFT + LABEL_WIDTH;
    let field_width = area.width.saturating_sub(field_x + 7).min(40);
    let mut cursor = None;
    for (index, (label, input)) in form.fields.iter().enumerate() {
        let y = FORM_FIRST_ROW + u16::try_from(index).unwrap_or(0);
        let style = if index == form.focus {
            Style::new().fg(theme.accent)
        } else {
            Style::new()
        };
        put(frame, area, FORM_LEFT, y, Span::styled(*label, style));
        let at = field(frame, area, field_x, y, field_width, input);
        if index == form.focus {
            cursor = Some(at);
        }
    }

    let below = FORM_FIRST_ROW + u16::try_from(form.fields.len()).unwrap_or(0) + 1;
    if let Some(working) = busy(app) {
        put(
            frame,
            area,
            FORM_LEFT,
            below,
            Span::styled(working, Style::new().fg(theme.accent)),
        );
    } else if let Some(error) = &form.error {
        put(
            frame,
            area,
            FORM_LEFT,
            below,
            Span::styled(format!("✗ {error}"), Style::new().fg(theme.error)),
        );
        frame.set_cursor_position(cursor.unwrap_or_default());
    } else if let Some(cursor) = cursor {
        frame.set_cursor_position(cursor);
    }
    if let Some(warning) = &app.warning {
        put(
            frame,
            area,
            FORM_LEFT,
            below + 1,
            Span::styled(format!("⚠ {warning}"), Style::new().fg(theme.error)),
        );
    }

    if let Some(file) = &form.import {
        let line = import_line(app, file, form.graph().unwrap_or_default());
        put(frame, area, FORM_LEFT, below + 2, line);
    }

    let hints = match (form.create, form.fields.len()) {
        (true, _) => "Enter create · Tab next · ^Q quit",
        (false, 1) => "Enter open · ^Q quit",
        (false, _) => "Enter open · Tab next · ^Q quit",
    };
    put(
        frame,
        area,
        2,
        area.bottom().saturating_sub(2),
        Span::styled(hints, Style::new().fg(theme.border)),
    );
}

fn editor(app: &App, editor: &Editor, frame: &mut Frame) {
    let theme = &app.config;
    let regions = editor.regions((frame.area().width, frame.area().height));
    let column = editor.column();
    let frame_style = |active: bool| if active { theme.accent } else { theme.border };
    let mark = |selected: bool| if selected { "▶ " } else { "  " };
    // A task state is in the pages list too. One pointer shows the open page:
    // in the tasks box while that has the focus, else in the pages list.
    let in_tasks = column == Some(Column::Tasks);
    let mut cursor = None;

    if regions.journals_frame.width > 0 {
        let graphs = matches!(editor.mode, Mode::Graphs { .. });
        let title = if graphs { " Graphs " } else { " Journals " };
        let block = Block::bordered()
            .title(title)
            .border_style(frame_style(column == Some(Column::Journals)));
        frame.render_widget(block, regions.journals_frame);
        if graphs {
            cursor = graphs_list(editor, frame, regions.journals, theme.error);
        } else {
            // One row per day. Days with nothing written are dim.
            let rows = (0..usize::from(regions.journals.height)).map_while(|row| {
                let day = editor.day_at(editor.journals_top + row)?;
                let written = editor.lists.journals.contains(&day);
                let style = if written || day == editor.page {
                    Style::new()
                } else {
                    Style::new().fg(theme.border)
                };
                let text = format!("{}{day}", mark(day == editor.page));
                Some(Span::styled(text, style).into())
            });
            list(frame, regions.journals, rows.collect(), 0);
        }
    }
    if regions.tasks_frame.width > 0 && regions.tasks_frame.height > 0 {
        let block = Block::bordered()
            .title(" Tasks ")
            .border_style(frame_style(in_tasks));
        frame.render_widget(block, regions.tasks_frame);
        let open = state_index(&editor.page);
        let rows = STATES.iter().zip(editor.lists.tasks).enumerate();
        let lines = rows.map(|(row, (state, count))| {
            let name = format!("{}{state} ", mark(in_tasks && open == Some(row)));
            // The count ends at the right edge, with a space before the border.
            let room = usize::from(regions.tasks.width).saturating_sub(width(&name) + 1);
            format!("{name}{count:>room$}").into()
        });
        list(frame, regions.tasks, lines.collect(), 0);
    }
    if regions.pages_frame.width > 0 {
        let block = Block::bordered()
            .title(" Pages ")
            .border_style(frame_style(column == Some(Column::Pages)));
        frame.render_widget(block, regions.pages_frame);
        // Each name starts with `# `. A long name wraps onto more rows, lined
        // up after the `#`, or is cut with `…`.
        let room = usize::from(regions.pages.width).saturating_sub(MARKER + NAME_MARK);
        let rows = editor.pages_rows(regions.pages).into_iter();
        let lines = rows.map(|(index, part)| {
            let name = &editor.lists.pages[index];
            let mark = if part.start == 0 {
                format!("{}# ", mark(!in_tasks && *name == editor.page))
            } else {
                " ".repeat(MARKER + NAME_MARK)
            };
            format!("{mark}{}", cut(&name[part], room)).into()
        });
        list(frame, regions.pages, lines.collect(), 0);
    }
    // What is offered while you type is drawn over a message, and so is a
    // popup: it waits for your answer.
    let suggesting = editor.suggest.as_ref().is_some_and(Suggest::is_shown);
    if regions.page.width > 0 {
        let at = page_area(editor, frame, regions.page, theme.accent, theme.border);
        if column.is_none() {
            cursor = at;
        }
        if suggesting {
            message_box(app, frame);
        }
        if let (Some(suggest), Some(at)) = (&editor.suggest, cursor) {
            suggestions(suggest, frame, regions.page, at, theme.accent, theme.border);
        }
    }
    status_bar(app, editor, frame, regions.status);
    cursor = screens_over_page(app, editor, frame, cursor);
    if !suggesting {
        message_box(app, frame);
    }
    if let Some(popup) = &editor.popup {
        let size = (frame.area().width, frame.area().height);
        cursor = match (popup, editor.link_box(size)) {
            (Popup::Links { links, selected }, Some(at)) => {
                links_popup(links, *selected, &at, editor, frame, theme);
                None
            }
            _ => self::popup(popup, frame, theme.accent, theme.error),
        };
    }
    if let Some(cursor) = cursor.filter(|_| !editor.loading) {
        frame.set_cursor_position(cursor);
    }
}

/// Draws the rows of a list that are in view.
fn list(frame: &mut Frame, area: Rect, lines: Vec<Line<'static>>, top: usize) {
    let visible = lines.into_iter().skip(top).take(usize::from(area.height));
    for (row, line) in visible.enumerate() {
        let y = area.y + u16::try_from(row).unwrap_or(0);
        if line.width() > 0 {
            put(frame, area, area.x, y, line);
        }
    }
}

/// Draws the graphs list. Returns the cursor position if it holds a text field.
fn graphs_list(
    editor: &Editor,
    frame: &mut Frame,
    area: Rect,
    error_color: Color,
) -> Option<Position> {
    let Mode::Graphs {
        selected,
        input,
        error,
    } = &editor.mode
    else {
        return None;
    };
    let mark = |selected: bool| if selected { "▶ " } else { "  " };
    let mut cursor = None;
    let mut lines: Vec<Line> = Vec::new();
    let names = editor.graphs.iter().map(|g| g.name.as_str());
    for (index, name) in names.chain(["+ New graph"]).enumerate() {
        match input {
            // The field is drawn over the selected row: an empty line holds its place.
            Some(_) if index == *selected => lines.push(Line::default()),
            _ => lines.push(format!("{}{name}", mark(index == *selected)).into()),
        }
    }
    if let Some(input) = input {
        let row = u16::try_from(selected.saturating_sub(editor.journals_top)).unwrap_or(u16::MAX);
        let y = area.y.saturating_add(row);
        if *selected >= editor.journals_top && y < area.bottom() {
            let width = area.width.saturating_sub(6);
            cursor = Some(field(frame, area, area.x + 2, y, width, input));
        }
    }
    if let Some(error) = error {
        lines.push(Span::styled(format!("  ✗ {error}"), Style::new().fg(error_color)).into());
    }
    list(frame, area, lines, editor.journals_top);
    cursor
}

/// The top or bottom border of a box `width` columns wide.
fn box_edge(left: char, right: char, title: &str, width: usize) -> String {
    let inner = width.saturating_sub(2);
    let label = if title.is_empty() {
        String::new()
    } else {
        format!(" {} ", cut(title, inner.saturating_sub(2)))
    };
    let fill = "─".repeat(inner.saturating_sub(label.width()));
    format!("{left}{label}{fill}{right}")
}

/// Draws the page as one scrolling document: a box for the page's own blocks,
/// then one for each linked reference. Returns the text cursor's position if visible.
fn page_area(
    editor: &Editor,
    frame: &mut Frame,
    area: Rect,
    accent: Color,
    dim: Color,
) -> Option<Position> {
    let at = editor.cursor;
    // The box that is edited, or selected when moving around, stands out.
    let in_page = matches!(editor.mode, Mode::Edit | Mode::Nav(Column::Editor));
    let border = |section: usize| {
        let active = in_page && section == at.section;
        Style::new().fg(if active { accent } else { dim })
    };
    let sides = |frame: &mut Frame, y: u16, section: usize| {
        put(frame, area, area.x, y, Span::styled("│", border(section)));
        if area.width > 1 {
            let side = Span::styled("│", border(section));
            put(frame, area, area.right() - 1, y, side);
        }
    };
    let mut cursor = None;

    for (screen_row, line) in editor
        .doc(area.width)
        .into_iter()
        .skip(editor.top)
        .take(usize::from(area.height))
        .enumerate()
    {
        let y = area.y + u16::try_from(screen_row).unwrap_or(0);
        match line {
            DocLine::Text {
                section,
                row,
                line,
                range,
            } => {
                let block = editor.shown(section, row, range.clone());
                let editing = editor.is_editing(section, row);
                let (indent, room) =
                    Editor::text_room(area.width, editor.drawn_depth(section, row));
                let x = area.x + TEXT_INDENT + u16::try_from(indent).unwrap_or(0);
                sides(frame, y, section);
                if line == 0 {
                    put(frame, area, x, y, "- ");
                }
                let text = &block.text;
                let wraps = editor.wraps(section, row);
                // The selected part of this line, as positions in `text`.
                let selected = editor.selection().filter(|_| editing).map(|selected| {
                    let clamp = |p: usize| p.clamp(range.start, range.end) - range.start;
                    clamp(selected.start)..clamp(selected.end)
                });
                let skip = if editing && !wraps { editor.hscroll } else { 0 };
                let style = |index: usize| match &selected {
                    Some(selected) if selected.contains(&index) => {
                        Style::new().add_modifier(Modifier::REVERSED)
                    }
                    _ => reference_style(&block, index, dim),
                };
                let mut shown = text_line(text, skip, room, style);
                // A line cut at the edge says so.
                if !wraps && !editing && width(text) > room {
                    shown = text_line(text, 0, room.saturating_sub(1), style);
                    shown.push_span("…");
                }
                if editor.is_finished(section, row) {
                    shown = shown.style(Style::new().fg(dim));
                }
                let text_x = x + u16::try_from(MARKER).unwrap_or(0);
                put(frame, area, text_x, y, shown);

                let stored = &editor.sections[section].rows[row].text;
                if editing && line_of(&screen_lines(stored, room, wraps), at.at) == line {
                    let column = width(&text[..at.at - range.start]);
                    if column >= skip && column - skip <= room {
                        let column = u16::try_from(column - skip).unwrap_or(0);
                        cursor = Some(Position::new(text_x + column, y));
                    }
                }
            }
            DocLine::Top(section, part) => {
                let title = &editor.section_title(section)[part];
                let edge = box_edge('┌', '┐', title, usize::from(area.width));
                put(frame, area, area.x, y, Span::styled(edge, border(section)));
            }
            DocLine::TitleRest(section, part) => {
                sides(frame, y, section);
                let title = editor.section_title(section)[part].to_string();
                let title = Span::styled(title, border(section));
                put(frame, area, area.x + TEXT_INDENT, y, title);
            }
            DocLine::Above { section, level } => {
                sides(frame, y, section);
                let (indent, shown) = above_row(editor, section, level, area.width, dim);
                let x = area.x + TEXT_INDENT + u16::try_from(indent).unwrap_or(0);
                put(frame, area, x, y, shown);
            }
            DocLine::Bottom(section) => {
                let edge = box_edge('└', '┘', "", usize::from(area.width));
                put(frame, area, area.x, y, Span::styled(edge, border(section)));
            }
            // The lines between the boxes.
            DocLine::Hierarchy | DocLine::Child(_) | DocLine::Title | DocLine::Empty => {
                let room = usize::from(area.width.saturating_sub(2));
                let shown = between_row(editor, &line, room, accent, dim);
                put(frame, area, area.x + 1, y, shown);
            }
        }
    }
    cursor.filter(|at| at.x < area.right().saturating_sub(1))
}

/// A line between the boxes: a title, a row of the hierarchy list, or "(none)".
fn between_row(
    editor: &Editor,
    line: &DocLine,
    room: usize,
    accent: Color,
    dim: Color,
) -> Span<'static> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    match line {
        DocLine::Hierarchy => Span::styled("Hierarchy", bold),
        DocLine::Child(row) => child_row(editor, *row, room, accent, dim),
        DocLine::Title => Span::styled("Linked references", bold),
        _ => Span::styled("(none)", Style::new().fg(dim)),
    }
}

/// A block above a linked reference, as its row shows it: how far it is
/// indented, and its first line, cut with `…` when there is more. It has
/// no marker, so it gets that room too.
fn above_row(
    editor: &Editor,
    section: usize,
    level: usize,
    page_width: u16,
    dim: Color,
) -> (usize, Line<'static>) {
    let (indent, room) = Editor::text_room(page_width, level);
    let (first, more) = editor.above_line(section, level);
    let text = Drawn::new(first);
    let text = text.row(0..text.text.len(), &editor.targets);
    let room = room + MARKER;
    let style = |index| reference_style(&text, index, dim);
    let shown = if more || width(&text.text) > room {
        let mut shown = text_line(&text.text, 0, room.saturating_sub(1), style);
        shown.push_span("…");
        shown
    } else {
        text_line(&text.text, 0, room, style)
    };
    (indent, shown.style(Style::new().fg(dim)))
}

/// How the character at `index` of a drawn text looks: a reference, or a
/// link with its own text, is underlined, or dim if its target is missing.
fn reference_style(shown: &Shown, index: usize, dim: Color) -> Style {
    match shown.reference(index) {
        Some(true) => Style::new().add_modifier(Modifier::UNDERLINED),
        Some(false) => Style::new().fg(dim),
        None => Style::new(),
    }
}

/// A row of the hierarchy list: only the last part of the name, indented
/// by its depth. The rows above say what it is under.
fn child_row(editor: &Editor, row: usize, room: usize, accent: Color, dim: Color) -> Span<'static> {
    let (depth, name) = &editor.children[row];
    let selected = editor.child == Some(row);
    let part = name.rsplit('/').next().unwrap_or(name);
    let mark = if selected { "▶ " } else { "  " };
    let text = format!("{mark}{}{part}", "  ".repeat(*depth));
    let style = Style::new().fg(if selected { accent } else { dim });
    Span::styled(cut(&text, room), style)
}

fn status_bar(app: &App, editor: &Editor, frame: &mut Frame, area: Rect) {
    let bar = editor.bar((frame.area().width, frame.area().height));
    let dim = Style::new().fg(app.config.border);
    let rows = std::iter::once(bar.first).chain(bar.more);
    for (row, y) in rows.zip(area.y..) {
        put(frame, area, area.x + 1, y, Span::styled(row, dim));
    }
    let mode = Style::new().fg(app.config.accent);
    put(
        frame,
        area,
        area.x + 1,
        area.y,
        Span::styled(bar.mode, mode),
    );
}

/// Draws the message box, if there is something to say.
fn message_box(app: &App, frame: &mut Frame) {
    let Some(notice) = notice(app, (frame.area().width, frame.area().height)) else {
        return;
    };
    frame.render_widget(Clear, notice.frame);
    let border = Block::bordered().border_style(app.config.border);
    frame.render_widget(border, notice.frame);
    let inside = notice.frame.inner(Margin::new(2, 1));
    for ((text, kind), y) in notice.rows.into_iter().zip(inside.y..) {
        let color = match kind {
            Kind::Working => app.config.accent,
            Kind::Message => app.config.error,
        };
        put(
            frame,
            inside,
            inside.x,
            y,
            Span::styled(text, Style::new().fg(color)),
        );
    }
}

/// Draws what is offered for the link being typed, in a box under the cursor
/// (above it when there is no room below): page names, or the first line of
/// each block with its page and the hint, or both, or files with the day they were
/// added. Where it fits on neither side, it
/// takes the larger one and shows the rows around the chosen one.
fn suggestions(
    suggest: &Suggest,
    frame: &mut Frame,
    page: Rect,
    cursor: Position,
    accent: Color,
    dim: Color,
) {
    if !suggest.is_shown() {
        return;
    }
    let plain = Style::new();
    let hint = suggest.hint();
    let said = hint.as_deref().map(|hint| (hint, plain.fg(dim), ""));
    let days: Vec<String> = match &suggest.offers {
        Offers::Files(files) => files.iter().map(day_added).collect(),
        _ => Vec::new(),
    };
    // The rows, and how wide the box is: at least, and at most.
    let (rows, least, most): (Vec<_>, _, _) = match &suggest.offers {
        Offers::Pages(names) => {
            let names = names.iter().map(|name| (name.as_str(), plain, ""));
            let rows = names.chain([("+ New page", plain.fg(dim), "")]);
            (rows.collect(), 12, 40)
        }
        Offers::Blocks(found) => {
            let blocks = found.blocks.iter();
            let rows = blocks.map(|hit| (first_line(&hit.content), plain, &*hit.page.name));
            (rows.chain(said).collect(), 12, 60)
        }
        Offers::Targets(names, found) => {
            let names = names.iter().map(|name| (name.as_str(), plain, "page"));
            let blocks = found.blocks.iter();
            let blocks = blocks.map(|hit| (first_line(&hit.content), plain, &*hit.page.name));
            (names.chain(blocks).chain(said).collect(), 12, 60)
        }
        Offers::Files(files) => {
            let rows = files.iter().zip(&days);
            let rows = rows.map(|(file, day)| (file.name.as_str(), plain, day.as_str()));
            // A third of it is as wide as a date.
            (rows.collect(), 30, 60)
        }
    };
    // Two columns between a row and its note.
    let gap = |note: &str| if note.is_empty() { 0 } else { 2 };
    let longest = rows
        .iter()
        .map(|(text, _, note)| width(text) + gap(note) + width(note));
    let room = usize::from(page.width).saturating_sub(4);
    let inner = longest.max().unwrap_or(0).clamp(least, most).min(room);
    let box_width = u16::try_from(inner + 4).unwrap_or(0).min(page.width);
    let box_height = u16::try_from(rows.len() + 2).unwrap_or(0);
    let below = cursor.y + 1;
    let room_below = page.bottom().saturating_sub(below);
    let room_above = cursor.y.saturating_sub(page.y);
    let (y, box_height) = if box_height <= room_below {
        (below, box_height)
    } else if box_height <= room_above {
        (cursor.y - box_height, box_height)
    } else if room_below >= room_above {
        (below, room_below)
    } else {
        (page.y, room_above)
    };
    // The borders and one row at least.
    if box_height < 3 {
        return;
    }
    let shown = usize::from(box_height - 2);
    let first = (suggest.selected + 1).saturating_sub(shown);
    let x = cursor
        .x
        .saturating_sub(2)
        .min(page.right().saturating_sub(box_width))
        .max(page.x);
    let area = Rect::new(x, y, box_width, box_height);
    frame.render_widget(Clear, area);
    frame.render_widget(Block::bordered().border_style(accent), area);
    let inside = Rect::new(area.x, area.y, area.width.saturating_sub(1), area.height);
    let rows = rows.into_iter().enumerate().skip(first).take(shown);
    for (index, (text, style, note)) in rows {
        let chosen = index == suggest.selected && suggest.rows() > 0;
        let style = if chosen { plain.fg(accent) } else { style };
        let mark = if chosen { "▶ " } else { "  " };
        let note = cut(note, inner / 3);
        let text = cut(text, inner.saturating_sub(gap(&note) + width(&note)));
        let space = inner.saturating_sub(width(&text) + width(&note));
        let line = Line::from(vec![
            Span::styled(format!("{mark}{text}{}", " ".repeat(space)), style),
            Span::styled(note, plain.fg(dim)),
        ]);
        let row = u16::try_from(index - first + 1).unwrap_or(0);
        put(frame, inside, area.x + 1, area.y + row, line);
    }
}

/// The left gutter of one row of a search result `rows` rows tall: a box
/// around the `▶` when the result is chosen and tall enough for one.
fn gutter(row: usize, rows: usize) -> &'static str {
    let middle = (rows - 1) / 2;
    match (rows, row) {
        (1, _) => "  ▶  ",
        (2, 0) => "┌ ▶ ┐",
        (_, 0) => "┌───┐",
        (_, row) if row + 1 == rows => "└───┘",
        (_, row) if row == middle => "│ ▶ │",
        _ => "│   │",
    }
}

/// Draws the search screen, the files list or the options, if one is open.
/// Returns where the cursor is then; `cursor` is where it is without them.
fn screens_over_page(
    app: &App,
    editor: &Editor,
    frame: &mut Frame,
    mut cursor: Option<Position>,
) -> Option<Position> {
    if let Some(search) = &editor.search {
        cursor = Some(search_screen(app, search, frame));
    }
    if let Some(files) = &editor.files {
        files_screen(app, files, frame);
        cursor = None;
    }
    if let Some(options) = &app.options {
        options_screen(app, options, frame);
        cursor = None;
    }
    cursor
}

/// The empty box of a screen over the page, with the `keys` it has. Returns
/// the room inside.
fn screen_over_page(
    title: &'static str,
    keys: &'static str,
    accent: Color,
    frame: &mut Frame,
) -> Rect {
    let screen = frame.area();
    let width = screen
        .width
        .saturating_sub(4)
        .clamp(screen.width.min(30), 90);
    let height = screen.height.saturating_sub(2).max(screen.height.min(6));
    let area = Rect::new(
        (screen.width - width) / 2,
        (screen.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .title(title)
        .title_bottom(keys)
        .border_style(accent);
    frame.render_widget(block, area);
    Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    )
}

/// Draws the files list: a row for each file, with its size, the day it was
/// added and how many blocks point at it. The question before a delete takes
/// the last rows.
fn files_screen(app: &App, list: &FileList, frame: &mut Frame) {
    let theme = &app.config;
    let keys = if list.asking {
        " y delete · n cancel "
    } else {
        " ↑↓ choose · Enter find blocks · d delete · Esc close "
    };
    let inside = screen_over_page(" Files ", keys, theme.accent, frame);
    let dim = Style::new().fg(theme.border);
    if list.files.is_empty() {
        let note = "No files yet. A Logseq import brings its files in.";
        put(frame, inside, inside.x, inside.y, Span::styled(note, dim));
        return;
    }
    let question = list.question();
    let room = usize::from(inside.width);
    let taken = question.as_ref().map_or(0, |lines| lines.len() + 1);
    let shown = usize::from(inside.height).saturating_sub(taken).max(1);
    // Scrolled just far enough to show the chosen file.
    let top = (list.selected + 1).saturating_sub(shown);
    for (index, file) in list.files.iter().enumerate().skip(top).take(shown) {
        let y = inside.y + u16::try_from(index - top).unwrap_or(0);
        // In a narrow window the name comes first.
        let about = files::about(file);
        let beside = room.saturating_sub(MARKER + width(&about) + 2);
        let (about, beside) = if beside < 12 {
            (String::new(), room.saturating_sub(MARKER))
        } else {
            (about, beside)
        };
        let name = cut(&file.name, beside);
        let gap = " ".repeat(room.saturating_sub(MARKER + width(&name) + width(&about)));
        let mark = if index == list.selected { "▶ " } else { "  " };
        let line = Line::from(vec![
            Span::styled(mark, theme.accent),
            Span::raw(name),
            Span::styled(format!("{gap}{about}"), dim),
        ]);
        put(frame, inside, inside.x, y, line);
    }
    let rows = shown.min(list.files.len());
    let below = inside.y + u16::try_from(rows + 1).unwrap_or(0);
    for (y, line) in (below..).zip(question.iter().flatten()) {
        let line = Span::styled(cut(line, room), theme.error);
        put(frame, inside, inside.x, y, line);
    }
}

/// Draws the search screen over the editor. Returns where the cursor belongs.
fn search_screen(app: &App, search: &Search, frame: &mut Frame) -> Position {
    let theme = &app.config;
    let keys = " ↑↓ choose · Enter open · Esc close ";
    let inside = screen_over_page(" Search ", keys, theme.accent, frame);

    // The query, scrolled sideways so the cursor stays in view.
    let room = usize::from(inside.width.saturating_sub(2));
    let at = search.input.cursor_column();
    let skip = (at + 1).saturating_sub(room).min(at);
    let query = clip(&search.input.display(), skip, room);
    put(frame, inside, inside.x, inside.y, format!("> {query}"));
    let cursor = Position::new(
        inside.x + 2 + u16::try_from(at - skip).unwrap_or(0),
        inside.y,
    );

    let results = Rect::new(
        inside.x,
        inside.y + 2,
        inside.width,
        inside.height.saturating_sub(2),
    );
    let rows = search.rows(usize::from(results.width).saturating_sub(GUTTER));
    let chosen = |row: &crate::search::ScreenRow| row.item == Some(search.selected);
    let first = rows.iter().position(chosen).unwrap_or(0);
    let count = rows.iter().filter(|row| chosen(row)).count();
    // Scrolled just far enough to show the chosen result whole.
    let shown = usize::from(results.height);
    let top = (first + count).saturating_sub(shown).min(first);
    for (index, row) in rows.iter().enumerate().skip(top).take(shown) {
        let y = results.y + u16::try_from(index - top).unwrap_or(0);
        if chosen(row) {
            let mark = gutter(index - first, count);
            put(
                frame,
                results,
                results.x,
                y,
                Span::styled(mark, theme.accent),
            );
        }
        let style = match row.kind {
            RowKind::Heading => Style::new().add_modifier(Modifier::BOLD),
            RowKind::Note | RowKind::More => Style::new().fg(theme.border),
            RowKind::Name => Style::new().fg(theme.accent),
            RowKind::Text => Style::new(),
        };
        // Headings start at the edge; results and notes after the gutter.
        let x = match row.kind {
            RowKind::Heading => results.x,
            _ => results.x + u16::try_from(GUTTER).unwrap_or(0),
        };
        let mut spans: Vec<Span<'static>> = Vec::new();
        for (at, c) in row.text.char_indices() {
            let marked = row.marks.iter().any(|mark| mark.contains(&at));
            let style = if marked {
                style.add_modifier(Modifier::REVERSED)
            } else {
                style
            };
            match spans.last_mut() {
                Some(span) if span.style == style => span.content.to_mut().push(c),
                _ => spans.push(Span::styled(c.to_string(), style)),
            }
        }
        put(frame, results, x, y, Line::from(spans));
    }
    cursor
}

/// Draws the box of links: what each one opens, and whether that is a page,
/// a block or a web address.
fn links_popup(
    links: &[Link],
    selected: usize,
    at: &LinkBox,
    editor: &Editor,
    frame: &mut Frame,
    theme: &Config,
) {
    frame.render_widget(Clear, at.frame);
    let border = Block::bordered()
        .title(" Open link ")
        .border_style(theme.accent);
    frame.render_widget(border, at.frame);
    let inside = at.frame.inner(Margin::new(1, 1));
    let dim = Style::new().fg(theme.border);
    let left = inside.x + 1;
    for (row, y) in at.rows.iter().zip(at.inside.y..) {
        let link = &links[row.link];
        let missing = matches!(link, Link::Block(id) if !editor.targets.contains_key(id));
        let style = if row.link == selected {
            Style::new().fg(theme.accent)
        } else if missing {
            dim
        } else {
            Style::new()
        };
        let mark = if row.first && row.link == selected {
            "▸ "
        } else {
            "  "
        };
        let text = format!("{mark}{}", row.text);
        put(frame, inside, left, y, Span::styled(text, style));
        if row.first {
            let kind = link.kind();
            let length = u16::try_from(kind.len() + 1).unwrap_or(0);
            let x = inside.right().saturating_sub(length).max(left);
            put(frame, inside, x, y, Span::styled(kind, dim));
        }
    }
    let hint = match links[selected] {
        Link::Web(_) => "↑↓ choose · Enter open in browser · c copy · Esc close",
        _ => "↑↓ choose · Enter open · Esc close",
    };
    put(frame, inside, left, at.inside.bottom(), hint);
}

/// Draws a popup in the middle of the screen. Returns the cursor position if it has a field.
fn popup(popup: &Popup, frame: &mut Frame, accent: Color, error_color: Color) -> Option<Position> {
    let screen = frame.area();
    let (title, height) = match popup {
        Popup::Rename { .. } => (" Rename page ", 4),
        Popup::Merge { .. } => (" Merge pages ", 5),
        // Drawn by `links_popup`.
        Popup::Links { .. } => return None,
    };
    // Wide enough for the longest message it has to show.
    let message = match popup {
        Popup::Rename { error, .. } => error.as_deref().map_or(0, |error| error.width() + 6),
        _ => 0,
    };
    let width = u16::try_from(message)
        .unwrap_or(u16::MAX)
        .max(46)
        .min(screen.width);
    let area = Rect::new(
        (screen.width - width) / 2,
        screen.height.saturating_sub(height) / 2,
        width,
        height.min(screen.height),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(Block::bordered().title(title).border_style(accent), area);
    let (x, y) = (area.x + 2, area.y + 1);
    match popup {
        Popup::Rename { input, error } => {
            let cursor = field(frame, area, x, y, 38.min(width.saturating_sub(8)), input);
            match error {
                Some(error) => put(
                    frame,
                    area,
                    x,
                    y + 1,
                    Span::styled(format!("✗ {error}"), Style::new().fg(error_color)),
                ),
                None => put(frame, area, x, y + 1, "Enter rename · Esc cancel"),
            }
            Some(cursor)
        }
        Popup::Merge {
            old,
            question,
            alone,
            ..
        } => {
            put(frame, area, x, y, format!("{question}."));
            let ask = if *alone {
                format!("Merge \"{old}\" into it?")
            } else {
                "Merge each into the page with its name?".to_string()
            };
            put(frame, area, x, y + 1, ask);
            put(frame, area, x, y + 2, "y merge · n cancel");
            None
        }
        Popup::Links { .. } => None,
    }
}

/// Draws the options screen over the middle of the editor.
fn options_screen(app: &App, options: &Options, frame: &mut Frame) {
    let theme = &app.config;
    let screen = frame.area();
    let rows = u16::try_from(options::ROWS.len()).unwrap_or(0);
    let width = 46.min(screen.width);
    let height = (rows + 4).min(screen.height);
    let area = Rect::new(
        (screen.width - width) / 2,
        (screen.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, area);
    let frame_block = Block::bordered()
        .title(" Options ")
        .border_style(theme.accent);
    frame.render_widget(frame_block, area);
    // Keep the text off the frame, however small the screen is.
    let inside = Rect::new(
        area.x,
        area.y,
        area.width.saturating_sub(1),
        area.height.saturating_sub(1),
    );
    // On a short screen the rows scroll, so the selected one is always seen.
    let shown = height.saturating_sub(4);
    let first = (options.selected + 1).saturating_sub(usize::from(shown));
    let rows = options::ROWS.iter().enumerate().skip(first);
    for ((row, name), y) in rows.zip(area.y + 1..area.y + 1 + shown) {
        let selected = row == options.selected;
        let value = if selected && options.capture {
            "press a key…".to_string()
        } else {
            options::shown(theme, row)
        };
        let mark = if selected { "▸" } else { " " };
        let style = if selected {
            Style::new().fg(theme.accent)
        } else {
            Style::new()
        };
        let line = Span::styled(format!("{mark} {name:<24} {value}"), style);
        put(frame, inside, area.x + 2, y, line);
    }
    let below = area.y + 2 + shown;
    let (text, color) = match &options.error {
        Some(error) => (format!("✗ {error}"), theme.error),
        None if options.selected >= options::UNDO => (
            "↑↓ select · Enter then the new key · Esc close".to_string(),
            theme.border,
        ),
        None => (
            "↑↓ select · ←→ change · Esc close".to_string(),
            theme.border,
        ),
    };
    let room = usize::from(width.saturating_sub(4));
    let hint = Span::styled(clip(&text, 0, room), Style::new().fg(color));
    put(frame, inside, area.x + 2, below, hint);
}

/// Says what unlocking will do, before it happens.
fn import_line(app: &App, file: &str, graph: &str) -> Line<'static> {
    let what = format!("{} → new graph \"{graph}\"", home_as_tilde(file));
    Line::from(vec![
        Span::styled("Import    ", Style::new().fg(app.config.border)),
        Span::raw(what),
    ])
}

/// Shows a path under the home folder as `~/…`.
fn home_as_tilde(path: &str) -> String {
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && path.starts_with(&format!("{home}/")) => {
            format!("~{}", &path[home.len()..])
        }
        _ => path.to_string(),
    }
}

/// `text` if it fits in `room` columns, otherwise its start and `…`.
pub(crate) fn cut(text: &str, room: usize) -> String {
    if width(text) <= room {
        text.to_string()
    } else {
        format!("{}…", clip(text, 0, room.saturating_sub(1)))
    }
}

/// The part of `text` from screen column `skip`, at most `width` columns wide.
fn clip(text: &str, skip: usize, width: usize) -> String {
    text_line(text, skip, width, |_| Style::new())
        .spans
        .into_iter()
        .map(|span| span.content)
        .collect()
}

/// One row of editor text: scrolled sideways by `skip`, cut to `width`, with
/// each character in the style of its position in `text`.
fn text_line(
    text: &str,
    skip: usize,
    width: usize,
    style: impl Fn(usize) -> Style,
) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut x = 0;
    for (index, c) in text.char_indices() {
        let w = char_width(c);
        if x < skip && x + w > skip {
            // A wide character cut in half by the left edge: keep its room.
            spans.push(Span::raw(" ".repeat(x + w - skip)));
        }
        if x >= skip {
            if x + w > skip + width {
                break;
            }
            let style = style(index);
            let c = if c == '\t' { ' ' } else { c };
            match spans.last_mut() {
                Some(span) if span.style == style => span.content.to_mut().push(c),
                _ => spans.push(Span::styled(c.to_string(), style)),
            }
        }
        x += w;
    }
    Line::from(spans)
}
