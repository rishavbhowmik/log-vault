//! A single-line text field. Used for every form field so that passwords can
//! be wiped from memory (a full text editor keeps undo copies we can't reach).

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use unicode_width::UnicodeWidthStr;
use zeroize::{Zeroize, Zeroizing};

/// Fixed capacity: the buffer never reallocates, so no stray copies of a
/// password are left behind in freed memory.
const CAPACITY: usize = 512;

pub struct LineInput {
    value: Zeroizing<String>,
    /// Cursor position as a byte offset into `value` (always on a char boundary).
    cursor: usize,
    pub masked: bool,
}

impl LineInput {
    #[must_use]
    pub fn new(text: &str) -> Self {
        let mut value = Zeroizing::new(String::with_capacity(CAPACITY));
        if text.len() <= CAPACITY {
            value.push_str(text);
        }
        Self {
            cursor: value.len(),
            value,
            masked: false,
        }
    }

    #[must_use]
    pub fn masked() -> Self {
        Self {
            masked: true,
            ..Self::new("")
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.value
    }

    /// Moves the text out, leaving the field empty.
    pub fn take(&mut self) -> Zeroizing<String> {
        self.cursor = 0;
        std::mem::replace(
            &mut self.value,
            Zeroizing::new(String::with_capacity(CAPACITY)),
        )
    }

    /// Pasted text: its first line goes in at the cursor, as if typed.
    pub fn paste(&mut self, text: &str) {
        let line = text.lines().next().unwrap_or("");
        for c in line.chars().filter(|c| !c.is_control()) {
            self.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
    }

    /// Wipes the text.
    pub fn clear(&mut self) {
        self.value.zeroize();
        self.cursor = 0;
    }

    /// What to draw: the text, or one dot per character.
    #[must_use]
    pub fn display(&self) -> String {
        if self.masked {
            "•".repeat(self.value.chars().count())
        } else {
            self.value.to_string()
        }
    }

    /// The cursor's column within [`Self::display`].
    #[must_use]
    pub fn cursor_column(&self) -> usize {
        let before = &self.value[..self.cursor];
        if self.masked {
            before.chars().count()
        } else {
            before.width()
        }
    }

    /// Handles an editing key. Returns `false` if the key isn't for the field.
    pub fn key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                if self.value.len() + c.len_utf8() <= CAPACITY {
                    self.value.insert(self.cursor, c);
                    self.cursor += c.len_utf8();
                }
            }
            KeyCode::Backspace => {
                if let Some(c) = self.value[..self.cursor].chars().next_back() {
                    self.cursor -= c.len_utf8();
                    self.value.remove(self.cursor);
                }
            }
            KeyCode::Delete => {
                if self.cursor < self.value.len() {
                    self.value.remove(self.cursor);
                }
            }
            KeyCode::Left => {
                self.cursor -= self.value[..self.cursor]
                    .chars()
                    .next_back()
                    .map_or(0, char::len_utf8);
            }
            KeyCode::Right => {
                self.cursor += self.value[self.cursor..]
                    .chars()
                    .next()
                    .map_or(0, char::len_utf8);
            }
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.value.len(),
            _ => return false,
        }
        true
    }
}
