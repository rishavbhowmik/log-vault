//! Suggestions while a link is typed: page names for `[[name`, `#name` or
//! `#[[name`, blocks for `((words`. `lv_core::typed_link` finds that link.
//! No drawing and no database in here.

use lv_core::{LinkForm, TypedLink, block_ref_text, tag_text};
use lv_store::{BlockOffers, MIN_SEARCH_CHARS};

/// Pages or blocks offered at most.
pub const MAX_OFFERS: usize = 6;

/// What is offered, best first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offers {
    /// Page names. A row `+ New page` comes after them.
    Pages(Vec<String>),
    /// Blocks, and a hint after them if not every block was searched.
    Blocks(BlockOffers),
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
        }
    }

    /// Said under the blocks when only the hottest ones were looked at.
    #[must_use]
    pub fn hint(&self) -> Option<String> {
        match &self.offers {
            Offers::Blocks(found) if found.only_hot => Some(format!(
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
        let names = match &self.offers {
            Offers::Pages(names) => names,
            Offers::Blocks(found) => {
                return found
                    .blocks
                    .get(self.selected)
                    .map(|hit| block_ref_text(hit.block));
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
            LinkForm::Block => None,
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
