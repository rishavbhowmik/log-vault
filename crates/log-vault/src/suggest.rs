//! Suggestions of page names while a link is typed: `[[name`, `#name` or
//! `#[[name`. `lv_core::typed_link` finds that link. No drawing and no
//! database in here.

use lv_core::{LinkForm, TypedLink, tag_text};

/// Names shown at most. `+ New page` comes after them.
pub const MAX_NAMES: usize = 6;

pub struct Suggest {
    pub typed: TypedLink,
    /// Page names that match, best first.
    pub names: Vec<String>,
    /// The chosen row. The row after the names is `+ New page`.
    pub selected: usize,
    /// The number of the newest question sent. Older answers are dropped.
    pub waiting: u64,
}

impl Suggest {
    pub fn step(&mut self, down: bool) {
        self.selected = if down {
            (self.selected + 1).min(self.names.len())
        } else {
            self.selected.saturating_sub(1)
        };
    }

    /// The whole link to write for the chosen row. `None` leaves what was
    /// typed as it is: `+ New page` on a tag, or on nothing typed yet.
    #[must_use]
    pub fn link(&self) -> Option<String> {
        let chosen = self.names.get(self.selected);
        let typed = self.typed.name.trim();
        let name = match chosen {
            Some(name) => name.as_str(),
            None if typed.is_empty() || self.typed.form == LinkForm::Tag => return None,
            None => typed,
        };
        Some(match self.typed.form {
            LinkForm::Brackets => format!("[[{name}]]"),
            LinkForm::TagBrackets => format!("#[[{name}]]"),
            LinkForm::Tag => tag_text(name),
        })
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
            names: vec!["Alice".into(), "Alicia Keys".into()],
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
    }
}
