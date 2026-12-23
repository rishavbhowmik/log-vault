//! The options screen: every setting of `config.toml`, changed in place.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;

use crate::config::{COLORS, Change, Config, KeyBind, Setting, search_key};

pub const ROWS: [&str; 13] = [
    "Wrap blocks",
    "Wrap the focused block",
    "Wrap titles",
    "Wrap the pages list",
    "Page width",
    "Accent colour",
    "Border colour",
    "Error colour",
    "Task tracking",
    "Undo key",
    "Redo key",
    "Task key",
    "Search key",
];
/// The rows from here on are keys: Enter, then the new key.
pub const UNDO: usize = 9;
const REDO: usize = 10;
const TASK: usize = 11;
const SEARCH: usize = 12;

#[derive(Default)]
pub struct Options {
    pub selected: usize,
    /// Waiting for the new key of the selected row.
    pub capture: bool,
    pub error: Option<String>,
}

/// What a key press on the options screen did.
pub enum Outcome {
    Nothing,
    Close,
    /// A setting changed: `config` has it, and the file should get it too.
    Changed(Change),
}

/// A setting's value as shown on the screen.
#[must_use]
pub fn shown(config: &Config, row: usize) -> String {
    let yes_no = |on: bool| if on { "yes" } else { "no" }.to_string();
    match row {
        0 => yes_no(config.wrap.blocks),
        1 => yes_no(config.wrap.focused_block),
        2 => yes_no(config.wrap.titles),
        3 => yes_no(config.wrap.pages_list),
        4 => format!("{} %", config.editor_width_percent),
        5 => color_name(config.accent),
        6 => color_name(config.border),
        7 => color_name(config.error),
        8 => yes_no(config.tasks),
        UNDO => config.undo.label(),
        REDO => config.redo.label(),
        TASK => config.task.label(),
        _ => config.search.to_string(),
    }
}

fn color_index(color: Color) -> Option<usize> {
    COLORS.iter().position(|name| name.parse() == Ok(color))
}

fn color_name(color: Color) -> String {
    color_index(color).map_or_else(|| color.to_string(), |index| COLORS[index].to_string())
}

impl Options {
    pub fn key(&mut self, key: KeyEvent, config: &mut Config) -> Outcome {
        self.error = None;
        if self.capture {
            self.capture = false;
            return match key.code {
                KeyCode::Esc => Outcome::Nothing,
                _ => self.bind(key, config),
            };
        }
        match key.code {
            KeyCode::Esc => return Outcome::Close,
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down => self.selected = (self.selected + 1).min(ROWS.len() - 1),
            KeyCode::Enter if self.selected >= UNDO => self.capture = true,
            KeyCode::Left | KeyCode::Right | KeyCode::Enter | KeyCode::Char(' ') => {
                return self.change(key.code != KeyCode::Left, config);
            }
            _ => {}
        }
        Outcome::Nothing
    }

    /// Steps the selected setting to its next (or previous) value.
    fn change(&mut self, forward: bool, config: &mut Config) -> Outcome {
        let change = |table, key, value| Outcome::Changed(Change { table, key, value });
        let toggle = |on: &mut bool, table, key| {
            *on = !*on;
            change(table, key, Setting::Bool(*on))
        };
        let mut color = |slot: &mut Color, key| {
            let Some(index) = color_index(*slot) else {
                self.error = Some("A custom colour is changed in config.toml".into());
                return Outcome::Nothing;
            };
            let step = if forward { 1 } else { COLORS.len() - 1 };
            let name = COLORS[(index + step) % COLORS.len()];
            *slot = name.parse().unwrap_or(*slot);
            change("theme", key, Setting::Text(name.into()))
        };
        match self.selected {
            0 => toggle(&mut config.wrap.blocks, "wrap", "blocks"),
            1 => toggle(&mut config.wrap.focused_block, "wrap", "focused_block"),
            2 => toggle(&mut config.wrap.titles, "wrap", "titles"),
            3 => toggle(&mut config.wrap.pages_list, "wrap", "pages_list"),
            4 => {
                let percent = &mut config.editor_width_percent;
                *percent = if forward { *percent + 1 } else { *percent - 1 }.clamp(20, 90);
                change("layout", "editor_width_percent", Setting::Number(*percent))
            }
            5 => color(&mut config.accent, "accent"),
            6 => color(&mut config.border, "border"),
            7 => color(&mut config.error, "error"),
            8 => toggle(&mut config.tasks, "tasks", "enabled"),
            _ => Outcome::Nothing,
        }
    }

    /// Gives the pressed key to the selected action, if it may have it.
    fn bind(&mut self, key: KeyEvent, config: &mut Config) -> Outcome {
        if self.selected == SEARCH {
            let letter = match key.code {
                KeyCode::Char(c) if key.modifiers.difference(KeyModifiers::SHIFT).is_empty() => {
                    search_key(c.to_ascii_lowercase())
                }
                _ => Err("The search key must be one letter, a to z".into()),
            };
            return match letter {
                Ok(letter) => {
                    config.search = letter;
                    Outcome::Changed(Change {
                        table: "keys",
                        key: "search",
                        value: Setting::Text(letter.to_string()),
                    })
                }
                Err(problem) => {
                    self.error = Some(problem);
                    Outcome::Nothing
                }
            };
        }
        let mut keys = [
            (UNDO, "undo", &mut config.undo),
            (REDO, "redo", &mut config.redo),
            (TASK, "task", &mut config.task),
        ];
        let selected = self.selected;
        let taken = |bind| {
            keys.iter()
                .any(|(row, _, key)| *row != selected && **key == bind)
        };
        match KeyBind::pressed(key) {
            Ok(bind) if taken(bind) => {
                self.error = Some(format!("{} is already used", bind.label()));
            }
            Ok(bind) => {
                let Some((_, name, slot)) = keys.iter_mut().find(|(row, ..)| *row == selected)
                else {
                    return Outcome::Nothing;
                };
                **slot = bind;
                return Outcome::Changed(Change {
                    table: "keys",
                    key: name,
                    value: Setting::Text(bind.to_string()),
                });
            }
            Err(problem) => self.error = Some(problem),
        }
        Outcome::Nothing
    }
}
