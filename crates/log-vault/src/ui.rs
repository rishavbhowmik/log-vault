//! Drawing. Reads the state, never changes it.

use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};
use unicode_width::UnicodeWidthStr;

use crate::app::{App, DbForm, FORM_FIRST_ROW, FORM_PATH_ROW, Screen};
use crate::backend::graph_name;
use crate::editor::{Column, DocLine, Editor, MARKER, Mode, Popup, TEXT_INDENT};
use crate::input::LineInput;
use crate::options::{self, Options};
use crate::outline::{char_width, line_of, screen_lines, width};

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const LABEL_WIDTH: u16 = 10;
const FORM_LEFT: u16 = 3;

pub fn render(app: &App, frame: &mut Frame) {
    match &app.screen {
        Screen::Database(form) => database(app, form, frame),
        Screen::Editor(editor) => self::editor(app, editor, frame),
    }
}

/// The spinner and what it is waiting for, if anything is running.
fn busy(app: &App) -> Option<String> {
    let running = app.busy.iter().find(|label| !label.is_empty());
    running.map(|label| format!("{} {label}", SPINNER[app.ticks % SPINNER.len()]))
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

    if let Some(file) = &app.import {
        put(frame, area, FORM_LEFT, below + 2, import_line(app, file));
    }

    let hints = if form.create {
        "Enter create · Tab next · ^Q quit"
    } else {
        "Enter open · ^Q quit"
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
    if regions.pages_frame.width > 0 {
        let block = Block::bordered()
            .title(" Pages ")
            .border_style(frame_style(column == Some(Column::Pages)));
        frame.render_widget(block, regions.pages_frame);
        // A long name wraps onto more rows, or is cut with `…`.
        let room = usize::from(regions.pages.width).saturating_sub(MARKER);
        let rows = editor.pages_rows(regions.pages).into_iter();
        let lines = rows.map(|(index, part)| {
            let name = &editor.lists.pages[index];
            let first = part.start == 0;
            let mark = if first {
                mark(*name == editor.page)
            } else {
                "  "
            };
            format!("{mark}{}", cut(&name[part], room)).into()
        });
        list(frame, regions.pages, lines.collect(), 0);
    }
    if regions.page.width > 0 {
        let at = page_area(editor, frame, regions.page, theme.accent, theme.border);
        if column.is_none() {
            cursor = at;
        }
    }
    status_bar(app, editor, frame, regions.status);
    if let Some(popup) = &editor.popup {
        cursor = self::popup(popup, frame, theme.accent, theme.error);
    }
    if let Some(options) = &app.options {
        options_screen(app, options, frame);
        cursor = None;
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
    for (index, graph) in editor.graphs.iter().enumerate() {
        lines.push(format!("{}{}", mark(index == *selected), graph.name).into());
    }
    match input {
        None => {
            let new_selected = *selected == editor.graphs.len();
            lines.push(format!("{}+ New graph", mark(new_selected)).into());
        }
        Some(input) => {
            let row = lines.len().saturating_sub(editor.journals_top);
            let y = area.y + u16::try_from(row).unwrap_or(0);
            lines.push(Line::default()); // the field is drawn over this row
            if y < area.bottom() {
                let width = area.width.saturating_sub(6);
                cursor = Some(field(frame, area, area.x + 2, y, width, input));
            }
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
    let editing = matches!(editor.mode, Mode::Edit | Mode::Nav(Column::Editor));
    let border = |section: usize| {
        let active = editing && section == at.section;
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
                let block = &editor.sections[section].rows[row];
                let focused = (section, row) == (at.section, at.row);
                let (indent, room) = Editor::text_room(area.width, block.depth);
                let x = area.x + TEXT_INDENT + u16::try_from(indent).unwrap_or(0);
                sides(frame, y, section);
                if line == 0 {
                    put(frame, area, x, y, "- ");
                }
                let text = &block.text[range.clone()];
                let wraps = editor.wraps(section, row);
                // The selected part of this line, as positions in `text`.
                let selected = editor.selection().filter(|_| focused).map(|selected| {
                    let clamp = |p: usize| p.clamp(range.start, range.end) - range.start;
                    clamp(selected.start)..clamp(selected.end)
                });
                let skip = if focused && !wraps { editor.hscroll } else { 0 };
                let mut shown = text_line(text, skip, room, selected.as_ref());
                // A line cut at the edge says so.
                if !wraps && !focused && width(text) > room {
                    shown = text_line(text, 0, room.saturating_sub(1), None);
                    shown.push_span("…");
                }
                let text_x = x + u16::try_from(MARKER).unwrap_or(0);
                put(frame, area, text_x, y, shown);

                let lines = screen_lines(&block.text, room, wraps);
                if focused && line_of(&lines, at.at) == line {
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
                put(
                    frame,
                    area,
                    area.x + TEXT_INDENT,
                    y,
                    Span::styled(title, border(section)),
                );
            }
            DocLine::Bottom(section) => {
                let edge = box_edge('└', '┘', "", usize::from(area.width));
                put(frame, area, area.x, y, Span::styled(edge, border(section)));
            }
            DocLine::Title => {
                let bold = Style::new().add_modifier(Modifier::BOLD);
                put(
                    frame,
                    area,
                    area.x + 1,
                    y,
                    Span::styled("Linked references", bold),
                );
            }
            DocLine::Empty => put(
                frame,
                area,
                area.x + 1,
                y,
                Span::styled("(none)", Style::new().fg(dim)),
            ),
        }
    }
    cursor.filter(|at| at.x < area.right().saturating_sub(1))
}

fn status_bar(app: &App, editor: &Editor, frame: &mut Frame, area: Rect) {
    let hints = match editor.mode {
        Mode::Edit => format!(
            "EDIT · Esc navigate · Enter new block · Shift-Enter new line · Tab indent · {} undo · ^Q quit",
            app.config.undo.label().replace("Ctrl-", "^")
        ),
        Mode::Nav(_) => {
            "NAV · ←→ column · ↑↓ move in it · Enter or Esc edit · r rename · g graphs · o options"
                .to_string()
        }
        Mode::Graphs { .. } => "GRAPHS · ↑↓ select · Enter open · Esc back".to_string(),
    };
    // Background work wins over alerts: it is short-lived and must be visible.
    let (right, color) = match (busy(app), &editor.alert) {
        (Some(working), _) => (working, app.config.accent),
        (None, Some(alert)) => (alert.clone(), app.config.error),
        // Nothing to report: say which graph this is.
        (None, None) => (editor.graph.name.clone(), app.config.border),
    };
    let room = usize::from(area.width).saturating_sub(right.width() + 3);
    let left = clip(&hints, 0, room);
    let gap = usize::from(area.width).saturating_sub(left.width() + right.width() + 2);
    let line = Line::from(vec![
        Span::styled(
            format!(" {left}{}", " ".repeat(gap)),
            Style::new().fg(app.config.border),
        ),
        Span::styled(right, Style::new().fg(color)),
    ]);
    put(frame, area, area.x, area.y, line);
}

/// Draws a popup in the middle of the screen. Returns the cursor position if it has a field.
fn popup(popup: &Popup, frame: &mut Frame, accent: Color, error_color: Color) -> Option<Position> {
    let screen = frame.area();
    let (title, height) = match popup {
        Popup::Rename { .. } => (" Rename page ", 4),
        Popup::Merge { .. } => (" Merge pages ", 5),
    };
    let width = 46.min(screen.width);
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
            let cursor = field(frame, area, x, y, width.saturating_sub(8), input);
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
        Popup::Merge { old, new } => {
            put(frame, area, x, y, format!("\"{new}\" already exists."));
            put(frame, area, x, y + 1, format!("Merge \"{old}\" into it?"));
            put(frame, area, x, y + 2, "y merge · n cancel");
            None
        }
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
    for (row, name) in options::ROWS.iter().enumerate() {
        let y = area.y + 1 + u16::try_from(row).unwrap_or(0);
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
    let below = area.y + 2 + rows;
    let (text, color) = match &options.error {
        Some(error) => (format!("✗ {error}"), theme.error),
        None if options.selected >= options::ROWS.len() - 2 => (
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
fn import_line(app: &App, file: &str) -> Line<'static> {
    let what = format!(
        "{} → new graph \"{}\"",
        home_as_tilde(file),
        graph_name(file)
    );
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
fn cut(text: &str, room: usize) -> String {
    if width(text) <= room {
        text.to_string()
    } else {
        format!("{}…", clip(text, 0, room.saturating_sub(1)))
    }
}

/// The part of `text` from screen column `skip`, at most `width` columns wide.
fn clip(text: &str, skip: usize, width: usize) -> String {
    text_line(text, skip, width, None)
        .spans
        .into_iter()
        .map(|span| span.content)
        .collect()
}

/// One row of editor text: scrolled sideways by `skip`, cut to `width`, with
/// the `selected` part (positions in `text`) highlighted.
fn text_line(
    text: &str,
    skip: usize,
    width: usize,
    selected: Option<&std::ops::Range<usize>>,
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
            let highlighted = selected.is_some_and(|range| range.contains(&index));
            let style = if highlighted {
                Style::new().add_modifier(Modifier::REVERSED)
            } else {
                Style::new()
            };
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
