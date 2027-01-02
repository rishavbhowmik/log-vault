//! The files list: every stored file of the graph, and the only place in this
//! app to delete one. No drawing and no database in here.

use lv_core::Uuid;
use lv_store::FileInfo;
use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::suggest::day_added;

/// How many files `PageUp` and `PageDown` go.
const JUMP: usize = 10;

/// What a key press in the files list asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Nothing,
    Close,
    /// Search for the blocks that hold the file with this name.
    Find(String),
    Delete(Uuid),
}

pub struct FileList {
    /// The one added last first.
    pub files: Vec<FileInfo>,
    pub selected: usize,
    /// Asking whether to delete the selected file.
    pub asking: bool,
}

impl FileList {
    #[must_use]
    pub fn new(files: Vec<FileInfo>) -> Self {
        Self {
            files,
            selected: 0,
            asking: false,
        }
    }

    pub fn key(&mut self, key: KeyEvent) -> Action {
        let last = self.files.len().saturating_sub(1);
        let file = self.files.get(self.selected);
        match key.code {
            KeyCode::Char('y') if self.asking => {
                self.asking = false;
                return file.map_or(Action::Nothing, |file| Action::Delete(file.id));
            }
            KeyCode::Char('n') | KeyCode::Esc if self.asking => self.asking = false,
            // The question waits for its answer.
            _ if self.asking => {}
            KeyCode::Esc => return Action::Close,
            KeyCode::Enter => {
                return file.map_or(Action::Nothing, |file| Action::Find(file.name.clone()));
            }
            KeyCode::Char('d') if key.modifiers.is_empty() => self.asking = file.is_some(),
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down => self.selected = (self.selected + 1).min(last),
            KeyCode::PageUp => self.selected = self.selected.saturating_sub(JUMP),
            KeyCode::PageDown => self.selected = (self.selected + JUMP).min(last),
            _ => {}
        }
        Action::Nothing
    }

    /// Takes the files that are there after one was deleted.
    pub fn receive(&mut self, files: Vec<FileInfo>) {
        self.selected = self.selected.min(files.len().saturating_sub(1));
        self.files = files;
    }

    /// What is asked before the selected file is deleted.
    #[must_use]
    pub fn question(&self) -> Option<[String; 2]> {
        let file = self.files.get(self.selected).filter(|_| self.asking)?;
        let blocks = match file.blocks {
            0 => "No block points".to_string(),
            1 => "1 block points".to_string(),
            many => format!("{many} blocks point"),
        };
        Some([
            format!("Delete \"{}\"?", file.name),
            format!("{blocks} at it. This can't be undone."),
        ])
    }
}

/// What stands beside a file's name: its size, the day it was added, and how
/// many blocks point at it.
#[must_use]
pub fn about(file: &FileInfo) -> String {
    let blocks = match file.blocks {
        0 => "in no block".to_string(),
        1 => "in 1 block".to_string(),
        many => format!("in {many} blocks"),
    };
    format!("{} · {} · {blocks}", size(file.size), day_added(file))
}

/// A size as the Finder counts: 1 MB is 1,000,000 bytes.
fn size(bytes: i64) -> String {
    match bytes {
        1 => return "1 byte".to_string(),
        ..1000 => return format!("{bytes} bytes"),
        _ => {}
    }
    // In tenths of the unit, rounded.
    let mut unit = 1000;
    for name in ["KB", "MB"] {
        let tenths = (bytes + unit / 20) / (unit / 10);
        if tenths < 10_000 {
            return format!("{}.{} {name}", tenths / 10, tenths % 10);
        }
        unit *= 1000;
    }
    let tenths = (bytes + unit / 20) / (unit / 10);
    format!("{}.{} GB", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::size;

    #[test]
    fn sizes_are_short() {
        for (bytes, text) in [
            (0, "0 bytes"),
            (1, "1 byte"),
            (999, "999 bytes"),
            (1000, "1.0 KB"),
            (1949, "1.9 KB"),
            (1950, "2.0 KB"),
            (999_949, "999.9 KB"),
            (999_950, "1.0 MB"),
            (12_345_678, "12.3 MB"),
            (999_950_000, "1.0 GB"),
            (5_000_000_000_000, "5000.0 GB"),
        ] {
            assert_eq!(size(bytes), text);
        }
    }
}
