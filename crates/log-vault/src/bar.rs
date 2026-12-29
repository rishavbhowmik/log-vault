//! The bottom bar with the shortcuts, and the message box above it: what is
//! in them and where they are. [`crate::ui`] draws them.

use ratatui::layout::Rect;

use crate::app::{App, Screen};
use crate::config::KeyBind;
use crate::editor::{Column, Editor, Mode};
use crate::outline::{screen_lines, width};
use crate::ui::cut;

/// Ticks (100 ms each) work has to take before the spinner shows. Saving is
/// quicker than that, and would only flash.
pub const SLOW_TICKS: usize = 3;
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// The most rows the open bar takes.
const BAR_ROWS: u16 = 3;
/// The most rows, and columns of text, of one message.
const MESSAGE_ROWS: usize = 3;
const MESSAGE_WIDTH: usize = 72;
/// Between two shortcuts.
const DOT: &str = " · ";

/// Between two parts of the bar.
const PART: &str = " │ ";

/// What the bottom bar shows.
pub struct Bar {
    pub mode: &'static str,
    /// The first row: `NAV │ Yoga │ ↑↓ choose a day`, then room, then
    /// `│ f search │ h shortcuts`. It starts with the mode.
    pub first: String,
    /// The rows below it while the bar is open.
    pub more: Vec<String>,
}

/// The keys of the current mode, as the bar shows them.
struct Shortcuts {
    /// What you would do next from where you are. Shown while the bar is closed.
    next: Vec<String>,
    /// How to search from here. Always shown.
    search: String,
    /// The key of the bar itself, where it is one.
    bar: &'static str,
    /// All others, the most useful first. Shown while the bar is open.
    all: Vec<String>,
}

/// The message box: where it is, and its rows. A row is part of a message,
/// or the spinner with what it is waiting for.
pub struct Notice {
    pub frame: Rect,
    pub rows: Vec<(String, Kind)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Working,
    Message,
}

impl Editor {
    /// Whether `h` opens and closes the bar now. Where you can type, it is a letter.
    pub(crate) fn takes_h(&self) -> bool {
        let moving = matches!(self.mode, Mode::Nav(_) | Mode::Graphs { input: None, .. });
        moving && self.popup.is_none() && !self.is_covered()
    }

    /// The bottom bar on a screen of this size. Where it is narrow, the next
    /// steps go first, then the search, then the key of the bar.
    #[must_use]
    pub fn bar(&self, (columns, height): (u16, u16)) -> Bar {
        let columns = usize::from(columns);
        // A space at both ends of a row.
        let room = columns.saturating_sub(2);
        let mode = match self.mode {
            Mode::Edit => "EDIT",
            Mode::Nav(_) => "NAV",
            Mode::Graphs { .. } => "GRAPHS",
        };
        let left = format!("{mode}{PART}{}", cut(&self.graph.name, columns / 3));
        let Shortcuts {
            next,
            search,
            bar,
            all,
        } = self.shortcuts();
        // A popup, the search screen and the files list say their own keys.
        let covered = self.popup.is_some() || self.is_covered();
        let both = [search.as_str(), bar].map(|part| match part {
            "" => String::new(),
            part => format!("{PART}{part}"),
        });
        let fits = |right: &String| !covered && width(&left) + width(right) <= room;
        let right = [both.concat(), both[1].clone()].into_iter().find(fits);
        let right = right.unwrap_or_default();

        let beside = room.saturating_sub(width(&left) + width(&right) + width(PART));
        let mut rows = if covered {
            Vec::new()
        } else if self.memory.bar_open {
            let most = 1 + (height.saturating_sub(1) / 4).min(BAR_ROWS - 1);
            fill(&all, beside, room, usize::from(most))
        } else {
            fill(&next, beside, 0, 1)
        }
        .into_iter();
        let middle = match rows.next() {
            Some(row) if !row.is_empty() => format!("{PART}{row}"),
            _ => String::new(),
        };
        let gap = room.saturating_sub(width(&left) + width(&middle) + width(&right));
        Bar {
            mode,
            first: format!("{left}{middle}{}{right}", " ".repeat(gap)),
            more: rows.collect(),
        }
    }

    /// The shortcuts of the current mode, and of the place you are in.
    fn shortcuts(&self) -> Shortcuts {
        let short = |key: KeyBind, what: &str| {
            let key = key.label().replace("Ctrl-", "^");
            format!("{key} {what}")
        };
        let fixed = |keys: &[&str]| keys.iter().map(ToString::to_string).collect::<Vec<_>>();
        let keys = self.keys;
        // Where `f` would be typed, or does nothing, Esc comes first.
        let after_esc = format!("Esc then {} search", self.search_key);
        let bar = match (self.takes_h(), self.memory.bar_open) {
            (false, _) => "",
            (true, true) => "h hide",
            (true, false) => "h shortcuts",
        };
        let (next, search, all) = match &self.mode {
            Mode::Edit => {
                let offered = self.suggest.as_ref().filter(|suggest| suggest.is_shown());
                let next: &[&str] = match offered {
                    Some(suggest) if suggest.rows() > 0 => {
                        &["↑↓ choose", "Enter insert", "Esc close"]
                    }
                    Some(_) => &["Esc close"],
                    None => &["Enter new block", "Esc move around"],
                };
                let mut all = fixed(&[
                    "Enter new block",
                    "Esc move around",
                    "Shift-Enter new line",
                    "Tab indent",
                ]);
                all.push(short(keys.open_link, "links"));
                if self.tasks {
                    all.push(short(keys.task, "task"));
                }
                all.extend([
                    short(keys.open_block, "block"),
                    short(keys.back, "back"),
                    short(keys.undo, "undo"),
                    short(keys.redo, "redo"),
                    short(keys.copy, "copy"),
                    short(keys.cut, "cut"),
                    short(keys.paste, "paste"),
                ]);
                all.extend(fixed(&["^F full screen", "^Q quit"]));
                (fixed(next), after_esc, all)
            }
            Mode::Nav(column) => {
                let next: &[&str] = match column {
                    Column::Journals => &["↑↓ choose a day", "Enter edit"],
                    Column::Pages => &["↑↓ choose a page", "Enter edit"],
                    Column::Tasks => &["↑↓ choose a state", "Enter edit"],
                    Column::Editor if self.child.is_some() => &["↑↓ choose a page", "Enter open"],
                    Column::Editor => &["Enter edit", "←→ lists"],
                };
                let all = fixed(&[
                    "←→ column",
                    "↑↓ move",
                    if self.child.is_some() {
                        "Enter open"
                    } else {
                        "Enter edit"
                    },
                    "r rename",
                    "u parent",
                    "g graphs",
                    "l files",
                    "o options",
                    "^F full screen",
                    "^Q quit",
                ]);
                (fixed(next), format!("{} search", self.search_key), all)
            }
            // Esc only leaves the field here.
            Mode::Graphs { input: Some(_), .. } => {
                let next = fixed(&["Enter save", "Esc cancel"]);
                (next.clone(), String::new(), next)
            }
            Mode::Graphs { .. } => (
                fixed(&["↑↓ choose", "Enter open", "Esc back"]),
                after_esc,
                fixed(&["↑↓ choose", "Enter open", "r rename", "Esc back", "^Q quit"]),
            ),
        };
        Shortcuts {
            next,
            search,
            bar,
            all,
        }
    }
}

/// Puts the shortcuts on rows, whole: `first` columns on the first row and
/// `rest` on the others. What has no room on `most` rows is left out, and `…`
/// says so.
fn fill(shortcuts: &[String], first: usize, rest: usize, most: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    for (index, shortcut) in shortcuts.iter().enumerate() {
        let full = rows.len() == most;
        // The last row keeps room for the `…`, while something may follow.
        let kept = if full && index + 1 < shortcuts.len() {
            2
        } else {
            0
        };
        let room = if rows.len() == 1 { first } else { rest };
        let row = rows.last_mut().expect("there is always a row");
        let gap = if row.is_empty() { "" } else { DOT };
        let needed = width(row) + width(gap) + width(shortcut);
        if needed + kept <= room {
            row.push_str(gap);
            row.push_str(shortcut);
        } else if full {
            *row += if width(row) + 2 <= room { " …" } else { "" };
            break;
        } else {
            rows.push(shortcut.clone());
        }
    }
    rows
}

/// The spinner and what it is waiting for, if anything is running.
#[must_use]
pub fn busy(app: &App) -> Option<String> {
    let running = app.busy.iter().find(|label| !label.is_empty());
    running.map(|label| format!("{} {label}", SPINNER[app.ticks % SPINNER.len()]))
}

/// The message box over the editor, on a screen of this size: right above the bar, at the right. If
/// the row you type in is there, it goes to the top of the screen.
#[must_use]
pub fn notice(app: &App, size: (u16, u16)) -> Option<Notice> {
    let Screen::Editor(editor) = &app.screen else {
        return None;
    };
    let status = editor.regions(size).status;
    // The borders, and a space beside the text.
    let room = usize::from(status.width.saturating_sub(4)).min(MESSAGE_WIDTH);
    let mut rows = Vec::new();
    if let Some(working) = busy(app).filter(|_| app.working_ticks > SLOW_TICKS) {
        rows.push((cut(&working, room), Kind::Working));
    }
    if let Some(message) = &editor.alert {
        let mut parts = screen_lines(message, room.max(1), true);
        if parts.len() > MESSAGE_ROWS {
            // `cut` ends it with `…`.
            parts.truncate(MESSAGE_ROWS);
            parts[MESSAGE_ROWS - 1].end = message.len();
        }
        let text = parts.into_iter().map(|part| message[part].trim_end());
        rows.extend(text.map(|text| (cut(text, room), Kind::Message)));
    }
    rows.truncate(usize::from(status.y.saturating_sub(2)));
    let widest = rows.iter().map(|(text, _)| width(text)).max()?;
    let cells = |cells: usize| u16::try_from(cells).unwrap_or(0);
    let columns = cells(widest + 4).min(status.width);
    let height = cells(rows.len() + 2);
    let typing = editor.typing_row(size);
    let covered = |y: u16| typing.is_some_and(|row| (y..y + height).contains(&row));
    let above_bar = status.y - height;
    let y = if covered(above_bar) && !covered(0) {
        0
    } else {
        above_bar
    };
    Some(Notice {
        frame: Rect::new(status.width - columns, y, columns, height),
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn what_fits_is_shown_and_the_rest_is_left_out() {
        let keys = ["a one".to_string(), "b two".into(), "c three".into()];
        // All three fit exactly on two rows: nothing is left out.
        assert_eq!(fill(&keys, 13, 7, 2), ["a one · b two", "c three"]);
        // On one row the last one is left out, and `…` says so.
        assert_eq!(fill(&keys, 15, 0, 1), ["a one · b two …"]);
        assert_eq!(fill(&keys, 23, 0, 1), ["a one · b two · c three"]);
    }
}
