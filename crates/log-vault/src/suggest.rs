//! Suggestions of page names while a link is typed: `[[name`, `#name` or
//! `#[[name`. No drawing and no database in here.

use lv_core::tag_text;

/// Names shown at most. `+ New page` comes after them.
pub const MAX_NAMES: usize = 6;

/// How the link being typed is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// `[[name]]`
    Brackets,
    /// `#[[name]]`
    TagBrackets,
    /// `#name`
    Tag,
}

/// A link that is being typed, up to the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    /// Where the link starts in the block's text: its `[[` or `#`.
    pub start: usize,
    pub form: Form,
    /// The name so far.
    pub name: String,
}

/// The link the cursor is in the middle of typing, if any. `at` is the
/// cursor's position in `text`.
#[must_use]
pub fn typed_link(text: &str, at: usize) -> Option<Typed> {
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[line_start..at];
    // Inside inline code nothing is a link.
    if line.matches('`').count() % 2 == 1 {
        return None;
    }
    let after_space = |i: usize| {
        line[..i]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace)
    };
    if let Some(open) = line.rfind("[[") {
        let name = &line[open + 2..];
        if !name.contains(['[', ']']) {
            let tag = line[..open].ends_with('#') && after_space(open - 1);
            return Some(Typed {
                start: line_start + open - usize::from(tag),
                form: if tag {
                    Form::TagBrackets
                } else {
                    Form::Brackets
                },
                name: name.to_string(),
            });
        }
    }
    let hash = line.rfind('#')?;
    let name = &line[hash + 1..];
    let plain = !name.contains(|c: char| c.is_whitespace() || c == '[' || c == ']');
    (plain && after_space(hash)).then(|| Typed {
        start: line_start + hash,
        form: Form::Tag,
        name: name.to_string(),
    })
}

pub struct Suggest {
    pub typed: Typed,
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
            None if typed.is_empty() || self.typed.form == Form::Tag => return None,
            None => typed,
        };
        Some(match self.typed.form {
            Form::Brackets => format!("[[{name}]]"),
            Form::TagBrackets => format!("#[[{name}]]"),
            Form::Tag => tag_text(name),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_being_typed_is_found() {
        let typed = |text: &str| typed_link(text, text.len()).map(|t| (t.start, t.form, t.name));
        assert_eq!(typed("call [[Ali"), Some((5, Form::Brackets, "Ali".into())));
        assert_eq!(typed("[["), Some((0, Form::Brackets, String::new())));
        assert_eq!(
            typed("a #[[Big ca"),
            Some((2, Form::TagBrackets, "Big ca".into()))
        );
        assert_eq!(typed("line\nsee #to"), Some((9, Form::Tag, "to".into())));
        assert_eq!(typed("#"), Some((0, Form::Tag, String::new())));
        // Closed links, headings, `a#b` and code are not links being typed.
        for text in [
            "[[Alice]]",
            "[[Alice]] and",
            "# Heading",
            "a#b",
            "`[[co",
            "#tag done",
        ] {
            assert_eq!(typed(text), None, "{text}");
        }
    }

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
