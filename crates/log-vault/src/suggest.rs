//! Suggestions while a link is typed: page names for `[[name`, `#name` or
//! `#[[name`, blocks for `((words`, files for `((file:words`, and pages and
//! blocks for `[text]((words`. `lv_core::typed_link` finds that link.
//! No drawing and no database in here.

use chrono::{DateTime, Local};
use lv_core::{LinkForm, TypedLink, block_ref_text, file_ref_text, page_target_text, tag_text};
use lv_store::{BlockOffers, FileInfo, MIN_SEARCH_CHARS};

/// Pages, blocks and files offered at most.
pub const MAX_OFFERS: usize = 6;

/// What is offered, best first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offers {
    /// Page names. A row `+ New page` comes after them.
    Pages(Vec<String>),
    /// Blocks, and a hint after them if not every block was searched.
    Blocks(BlockOffers),
    /// Stored files, each with the day it was added.
    Files(Vec<FileInfo>),
    /// Page names, then blocks, for a link with its own text. No new page is
    /// offered: any name can be typed.
    Targets(Vec<String>, BlockOffers),
}

impl Offers {
    /// Nothing to offer yet for a link of this form.
    #[must_use]
    pub fn none(form: LinkForm) -> Self {
        match form {
            LinkForm::Block => Self::Blocks(BlockOffers::default()),
            LinkForm::File => Self::Files(Vec::new()),
            LinkForm::Labelled => Self::Targets(Vec::new(), BlockOffers::default()),
            _ => Self::Pages(Vec::new()),
        }
    }

    /// Of the pages and blocks found for a link with its own text: half of
    /// each, or more of one where there are few of the other. A name that
    /// can't be written in such a link is left out.
    #[must_use]
    pub fn targets(mut names: Vec<String>, mut found: BlockOffers) -> Self {
        names.retain(|name| page_target_text(name).is_some());
        names.truncate(MAX_OFFERS - found.blocks.len().min(MAX_OFFERS / 2));
        found.blocks.truncate(MAX_OFFERS - names.len());
        Self::Targets(names, found)
    }
}

/// The day a file was added, where you are.
#[must_use]
pub fn day_added(file: &FileInfo) -> String {
    let time = DateTime::from_timestamp(file.added, 0).unwrap_or_default();
    time.with_timezone(&Local).format("%Y-%m-%d").to_string()
}

pub struct Suggest {
    pub typed: TypedLink,
    pub offers: Offers,
    /// The chosen row.
    pub selected: usize,
    /// The number of the newest question sent. Older answers are dropped.
    pub waiting: u64,
}

impl Suggest {
    /// How many rows there are to choose from. With none, only `Esc` is a key
    /// of the box.
    #[must_use]
    pub fn rows(&self) -> usize {
        match &self.offers {
            Offers::Pages(names) => names.len() + 1,
            Offers::Blocks(found) => found.blocks.len(),
            Offers::Files(files) => files.len(),
            Offers::Targets(names, found) => names.len() + found.blocks.len(),
        }
    }

    /// Said under the blocks when only the hottest ones were looked at.
    #[must_use]
    pub fn hint(&self) -> Option<String> {
        match &self.offers {
            Offers::Blocks(found) | Offers::Targets(_, found) if found.only_hot => Some(format!(
                "Type {MIN_SEARCH_CHARS} letters to search all blocks"
            )),
            _ => None,
        }
    }

    /// Whether the box is on screen: there is something to choose, or to say.
    #[must_use]
    pub fn is_shown(&self) -> bool {
        self.rows() > 0 || self.hint().is_some()
    }

    pub fn step(&mut self, down: bool) {
        self.selected = if down {
            (self.selected + 1).min(self.rows().saturating_sub(1))
        } else {
            self.selected.saturating_sub(1)
        };
    }

    /// The whole link to write for the chosen row. `None` leaves what was
    /// typed as it is: `+ New page` on a tag, or on nothing typed yet.
    #[must_use]
    pub fn link(&self) -> Option<String> {
        let block = |found: &BlockOffers, at: usize| {
            let hit = found.blocks.get(at)?;
            Some(block_ref_text(hit.block))
        };
        let names = match &self.offers {
            Offers::Pages(names) => names,
            Offers::Blocks(found) => return block(found, self.selected),
            Offers::Targets(names, found) => {
                return match names.get(self.selected) {
                    Some(name) => page_target_text(name),
                    None => block(found, self.selected - names.len()),
                };
            }
            Offers::Files(files) => {
                return files.get(self.selected).map(|file| file_ref_text(file.id));
            }
        };
        let typed = self.typed.name.trim();
        let name = match names.get(self.selected) {
            Some(name) => name.as_str(),
            None if typed.is_empty() => return None,
            None => typed,
        };
        match self.typed.form {
            LinkForm::Brackets => Some(format!("[[{name}]]")),
            LinkForm::TagBrackets => Some(format!("#[[{name}]]")),
            LinkForm::Tag => names.get(self.selected).map(|name| tag_text(name)),
            LinkForm::Block | LinkForm::File | LinkForm::Labelled => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lv_core::typed_link;

    #[test]
    fn the_chosen_row_is_written_in_the_form_typed() {
        let suggest = |text: &str, selected: usize| Suggest {
            typed: typed_link(text, text.len()).unwrap(),
            offers: Offers::Pages(vec!["Alice".into(), "Alicia Keys".into()]),
            selected,
            waiting: 0,
        };
        assert_eq!(suggest("[[Ali", 0).link().as_deref(), Some("[[Alice]]"));
        assert_eq!(suggest("#Ali", 0).link().as_deref(), Some("#Alice"));
        assert_eq!(
            suggest("#Ali", 1).link().as_deref(),
            Some("#[[Alicia Keys]]")
        );
        // `+ New page`: exactly what was typed.
        assert_eq!(suggest("[[Ali", 2).link().as_deref(), Some("[[Ali]]"));
        assert_eq!(suggest("#Ali", 2).link(), None);
        assert_eq!(suggest("[[", 2).link(), None);
        // After a text, a name that fits there. No row for a new page.
        let mut labelled = suggest("[x]((Al", 0);
        let names = ["a))", "Alice", "c", "d", "e", "f", "g", "h"];
        let names = names.map(String::from).to_vec();
        labelled.offers = Offers::targets(names, BlockOffers::default());
        assert_eq!(labelled.rows(), MAX_OFFERS);
        assert_eq!(labelled.link().as_deref(), Some("((Alice))"));
        // No row for a new page after blocks, and no list without any.
        let mut blocks = suggest("((ab", 0);
        blocks.offers = Offers::Blocks(BlockOffers::default());
        blocks.step(true);
        assert!(!blocks.is_shown());
        assert_eq!(
            (blocks.rows(), blocks.selected, blocks.link()),
            (0, 0, None)
        );
    }
}
