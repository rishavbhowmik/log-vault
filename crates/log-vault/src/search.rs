//! The search screen: what was typed, what was found, and how the results
//! are laid out in rows. No drawing and no database in here.

use std::ops::Range;

use chrono::{Datelike, NaiveDate};
use lv_core::journal_date;
use lv_store::{MIN_SEARCH_CHARS, PageInfo, TextHit};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::input::LineInput;
use crate::outline::{char_width, line_of, screen_lines, width};

/// Results shown at first, and added by each "more" row.
pub const PAGE_STEP: usize = 3;
pub const TEXT_STEP: usize = 5;
/// Columns left of every result, for the box that marks the chosen one.
pub const GUTTER: usize = 6;
/// Rows of a block's text shown under its page.
const TEXT_ROWS: usize = 3;

/// What a search found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub pages: Vec<PageInfo>,
    /// There are more pages than these.
    pub more_pages: bool,
    pub text: Vec<TextHit>,
    pub more_text: bool,
}

/// One thing that can be chosen with the arrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Page(usize),
    MorePages,
    Text(usize),
    MoreText,
}

/// What a key press on the search screen asks for.
pub enum Action {
    Nothing,
    Close,
    /// Search again: the query, or how many results are wanted, changed.
    Ask,
    Open(String),
    /// Open the page with the cursor at the match in this block.
    Jump {
        page: String,
        content: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Heading,
    /// Said in place of results: nothing found, or what to type.
    Note,
    /// A page name.
    Name,
    /// Part of a block's text.
    Text,
    More,
}

/// One row of the results, as drawn right of the gutter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenRow {
    /// The item this row belongs to, as an index into [`Search::items`].
    pub item: Option<usize>,
    pub kind: RowKind,
    pub text: String,
    /// The parts of `text` that match what was typed.
    pub marks: Vec<Range<usize>>,
}

pub struct Search {
    pub input: LineInput,
    pub found: Found,
    /// The chosen item, as an index into [`Search::items`].
    pub selected: usize,
    /// How many pages and text results to ask for.
    pub pages: usize,
    pub text: usize,
    /// The number of the newest question sent. Older answers are dropped.
    pub waiting: u64,
    /// After "more": the item to choose when the answer comes.
    grown: Option<usize>,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            input: LineInput::new(""),
            found: Found::default(),
            selected: 0,
            pages: PAGE_STEP,
            text: TEXT_STEP,
            waiting: 0,
            grown: None,
        }
    }
}

impl Search {
    /// What was typed, without spaces around it.
    #[must_use]
    pub fn query(&self) -> &str {
        self.input.text().trim()
    }

    /// Everything that can be chosen, top to bottom.
    #[must_use]
    pub fn items(&self) -> Vec<Item> {
        let mut items: Vec<Item> = (0..self.found.pages.len()).map(Item::Page).collect();
        if self.found.more_pages {
            items.push(Item::MorePages);
        }
        items.extend((0..self.found.text.len()).map(Item::Text));
        if self.found.more_text {
            items.push(Item::MoreText);
        }
        items
    }

    pub fn key(&mut self, key: KeyEvent) -> Action {
        let items = self.items();
        match key.code {
            KeyCode::Esc => return Action::Close,
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down => self.selected = (self.selected + 1).min(items.len().saturating_sub(1)),
            KeyCode::Enter => match items.get(self.selected) {
                Some(Item::Page(index)) => {
                    return Action::Open(self.found.pages[*index].name.clone());
                }
                Some(Item::Text(index)) => {
                    let hit = &self.found.text[*index];
                    return Action::Jump {
                        page: hit.page.name.clone(),
                        content: hit.content.clone(),
                    };
                }
                // The first new result lands where this row is now.
                Some(more) => {
                    if *more == Item::MorePages {
                        self.pages += PAGE_STEP;
                    } else {
                        self.text += TEXT_STEP;
                    }
                    self.grown = Some(self.selected);
                    return Action::Ask;
                }
                None => {}
            },
            _ => return self.typed(|input| input.key(key)),
        }
        Action::Nothing
    }

    /// Text pasted into the terminal goes into the query.
    pub fn paste(&mut self, text: &str) -> Action {
        self.typed(|input| input.paste(text))
    }

    /// Lets the field change, and asks again if the query is another one.
    fn typed<T>(&mut self, change: impl FnOnce(&mut LineInput) -> T) -> Action {
        let before = self.query().to_string();
        change(&mut self.input);
        if self.query() == before {
            return Action::Nothing;
        }
        (self.pages, self.text, self.grown) = (PAGE_STEP, TEXT_STEP, None);
        Action::Ask
    }

    /// Takes the answer to question `id`, unless a newer one was sent.
    pub fn receive(&mut self, id: u64, found: Found) {
        if id != self.waiting {
            return;
        }
        self.found = found;
        let last = self.items().len().saturating_sub(1);
        self.selected = self.grown.take().unwrap_or(0).min(last);
    }

    /// The results as rows, for text `room` columns wide.
    #[must_use]
    pub fn rows(&self, room: usize) -> Vec<ScreenRow> {
        let row = |item, kind, text: &str| ScreenRow {
            item,
            kind,
            text: text.to_string(),
            marks: Vec::new(),
        };
        let query = self.query();
        if query.is_empty() {
            let note = "Type to search page names and text";
            return vec![row(None, RowKind::Note, note)];
        }
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut rows = vec![row(None, RowKind::Heading, "Pages")];
        let mut item = 0;
        for page in &self.found.pages {
            let shown = match date_in_words(&page.name).filter(|_| page.is_journal) {
                Some(date) => format!("{}  {date}", page.name),
                None => page.name.clone(),
            };
            rows.push(name_row(item, &shown, &words, room));
            item += 1;
        }
        if self.found.pages.is_empty() {
            rows.push(row(None, RowKind::Note, "No pages found"));
        }
        if self.found.more_pages {
            rows.push(row(Some(item), RowKind::More, "↓ more pages"));
            item += 1;
        }
        rows.push(row(None, RowKind::Note, ""));
        rows.push(row(None, RowKind::Heading, "Text"));
        if !words
            .iter()
            .any(|word| word.chars().count() >= MIN_SEARCH_CHARS)
        {
            let note = "Type 3 or more letters to search text";
            rows.push(row(None, RowKind::Note, note));
        } else if self.found.text.is_empty() {
            rows.push(row(None, RowKind::Note, "No text found"));
        }
        for hit in &self.found.text {
            rows.push(name_row(item, &hit.page.name, &[], room));
            rows.extend(text_rows(item, &hit.content, &words, room));
            item += 1;
        }
        if self.found.more_text {
            rows.push(row(Some(item), RowKind::More, "↓ more text"));
        }
        rows
    }
}

/// A page name on one row: cut with `…` if it is too long, never wrapped.
fn name_row(item: usize, name: &str, words: &[&str], room: usize) -> ScreenRow {
    let text = cut(name, room);
    let marks = find_all(&text, words);
    ScreenRow {
        item: Some(item),
        kind: RowKind::Name,
        text,
        marks,
    }
}

/// Up to three rows of a block, with the first match in view.
fn text_rows(item: usize, content: &str, words: &[&str], room: usize) -> Vec<ScreenRow> {
    // One paragraph: line breaks and tabs are a space, the same number of bytes.
    let flat: String = content
        .chars()
        .map(|c| if c == '\n' || c == '\t' { ' ' } else { c })
        .collect();
    let marks = find_all(&flat, words);
    // Two columns are kept for the `…` of a cut block.
    let lines = screen_lines(&flat, room.saturating_sub(2).max(1), true);
    let matched = marks.first().map_or(0, |mark| line_of(&lines, mark.start));
    let start = matched.min(lines.len().saturating_sub(TEXT_ROWS));
    let end = (start + TEXT_ROWS).min(lines.len());
    (start..end)
        .map(|index| {
            let line = lines[index].clone();
            let before = if index == start && start > 0 {
                "… "
            } else {
                ""
            };
            let after = if index + 1 == end && end < lines.len() {
                "…"
            } else {
                ""
            };
            let part = flat[line.clone()].trim_end();
            let marks = marks
                .iter()
                .filter(|mark| mark.start < line.start + part.len() && mark.end > line.start)
                .map(|mark| {
                    let clamp =
                        |at: usize| at.clamp(line.start, line.start + part.len()) - line.start;
                    before.len() + clamp(mark.start)..before.len() + clamp(mark.end)
                })
                .collect();
            ScreenRow {
                item: Some(item),
                kind: RowKind::Text,
                text: format!("{before}{part}{after}"),
                marks,
            }
        })
        .collect()
}

/// `text`, or its start and `…` if it is wider than `room` columns.
#[must_use]
pub fn cut(text: &str, room: usize) -> String {
    if width(text) <= room {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 1;
    for c in text.chars() {
        used += char_width(c);
        if used > room {
            break;
        }
        out.push(c);
    }
    out + "…"
}

/// Every place one of the `words` is in `text`, whatever the case, in order.
#[must_use]
pub fn find_all(text: &str, words: &[&str]) -> Vec<Range<usize>> {
    let same = |a: char, b: char| a.to_lowercase().eq(b.to_lowercase());
    let mut found = Vec::new();
    for word in words.iter().filter(|word| !word.is_empty()) {
        for (start, _) in text.char_indices() {
            let mut rest = text[start..].chars();
            let mut end = start;
            let matches = word.chars().all(|w| {
                rest.next().is_some_and(|c| {
                    end += c.len_utf8();
                    same(c, w)
                })
            });
            if matches {
                found.push(start..end);
            }
        }
    }
    found.sort_by_key(|range| (range.start, range.end));
    found
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// `3rd`, `11th`, `22nd`.
fn ordinal(day: u32) -> String {
    let suffix = match (day % 10, day % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{day}{suffix}")
}

/// The month and weekday of a date, in words.
fn names(date: NaiveDate) -> (&'static str, &'static str) {
    (
        MONTHS[date.month0() as usize],
        DAYS[date.weekday().num_days_from_monday() as usize],
    )
}

/// A journal's date in words: `Tuesday, Nov 3rd`.
#[must_use]
pub fn date_in_words(name: &str) -> Option<String> {
    let date = journal_date(name)?;
    let (month, weekday) = names(date);
    Some(format!(
        "{weekday}, {} {}",
        &month[..3],
        ordinal(date.day())
    ))
}

/// Whether a journal matches every word, by its date as written
/// (`2026-11-03`, `2026-11`) or in words (`nov`, `november`, `tuesday`, `3`, `3rd`).
#[must_use]
pub fn journal_matches(name: &str, words: &[&str]) -> bool {
    let Some(date) = journal_date(name) else {
        return false;
    };
    let (month, weekday) = names(date);
    let day = date.day();
    let days = [day.to_string(), format!("{day:02}"), ordinal(day)];
    !words.is_empty()
        && words.iter().all(|word| {
            let word = word.to_lowercase();
            name.starts_with(&word)
                || month.to_lowercase().starts_with(&word)
                || weekday.to_lowercase().starts_with(&word)
                || days.contains(&word)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journals_match_their_date_in_words() {
        // 2026-11-03 is a Tuesday.
        assert_eq!(
            date_in_words("2026-11-03").as_deref(),
            Some("Tuesday, Nov 3rd")
        );
        for query in [
            "2026-11-03",
            "2026-11",
            "nov 3",
            "3 NOV",
            "november",
            "tue",
            "3rd",
        ] {
            let words: Vec<&str> = query.split_whitespace().collect();
            assert!(journal_matches("2026-11-03", &words), "{query}");
        }
        for query in ["nov 13", "dec", "monday", "11", ""] {
            let words: Vec<&str> = query.split_whitespace().collect();
            assert!(!journal_matches("2026-11-03", &words), "{query}");
        }
    }

    #[test]
    fn a_long_block_is_cut_around_its_first_match() {
        let content = "one two three four five six seven eight nine ten\neleven twelve COFFEE";
        let rows = text_rows(0, content, &["coffee"], 16);
        let text: Vec<&str> = rows.iter().map(|row| row.text.as_str()).collect();
        assert_eq!(text, ["… nine ten", "eleven twelve", "COFFEE"]);
        let rows = text_rows(0, content, &["two"], 16);
        let text: Vec<&str> = rows.iter().map(|row| row.text.as_str()).collect();
        assert_eq!(text, ["one two three", "four five six", "seven eight…"]);
        // Short enough: all of it, nothing cut.
        let rows = text_rows(0, "a coffee", &["coffee"], 16);
        assert_eq!((rows.len(), rows[0].text.as_str()), (1, "a coffee"));
        assert_eq!(rows[0].marks.first(), Some(&(2..8)));
        assert_eq!(cut("Coffee beans", 8), "Coffee …");
    }
}
