//! Tasks: a block is a task when it links to a state page. The state may
//! also be written as Logseq does, as a plain word: `TODO buy milk`.

use std::ops::Range;

use crate::refs::{RefSpan, TAG_TAIL, name_key, ref_spans, write_link};

/// The states a task can have: the names of their pages.
pub const STATES: [&str; 4] = ["LATER", "TODO", "DOING", "DONE"];

/// The place of a page in [`STATES`], if it is a state's page. Case is
/// ignored, as for every page name.
#[must_use]
pub fn state_index(name: &str) -> Option<usize> {
    let key = name_key(name);
    STATES.iter().position(|state| name_key(state) == key)
}

/// A state written as a plain word. Only at the very start of a block, in
/// capitals, and followed by white space or nothing.
pub(crate) fn plain_state(text: &str) -> Option<RefSpan> {
    let word = text.split(char::is_whitespace).next()?;
    STATES.contains(&word).then(|| RefSpan {
        range: 0..word.len(),
        label: None,
        name: word.to_string(),
    })
}

/// The first link to a state in `text`, and that state's place in [`STATES`].
fn first_state(text: &str) -> Option<(RefSpan, usize)> {
    ref_spans(text)
        .into_iter()
        .find_map(|span| state_index(&span.name).map(|state| (span, state)))
}

/// The state of a block: the first one its text links to. `None` if the
/// block is not a task.
#[must_use]
pub fn state_of(text: &str) -> Option<&'static str> {
    first_state(text).map(|(_, state)| STATES[state])
}

/// The change that moves a block to its next state: the part of `text` to
/// replace, and what to write there. No state becomes TODO; LATER and TODO
/// become DOING, and DOING becomes DONE, each in the form it was written in.
/// DONE is taken out again.
#[must_use]
pub fn next_state(text: &str) -> (Range<usize>, String) {
    let Some((span, state)) = first_state(text) else {
        // On the line of a code fence, the word would break the fence.
        let fence = text.trim_start_matches([' ', '\t']).starts_with("```");
        return (0..0, if fence { "TODO\n" } else { "TODO " }.to_string());
    };
    let next = match STATES[state] {
        "DOING" => "DONE",
        "DONE" => return (with_space(text, span.range), String::new()),
        _ => "DOING",
    };
    let written = &text[span.range.clone()];
    let new = if written.starts_with(['[', '#']) {
        write_link(written, next)
    } else {
        next.to_string()
    };
    (span.range, new)
}

/// The range of a link to take out, with the one space (or, when the link
/// is alone on its line, the line break) that would be left over. Never so
/// much that two words or two lines join.
fn with_space(text: &str, link: Range<usize>) -> Range<usize> {
    let (before, after) = (&text[..link.start], &text[link.end..]);
    let starts_line = before.is_empty() || before.ends_with('\n');
    let apart = starts_line || before.ends_with([' ', '\t', '(', '[', '{']);
    if (after.starts_with(' ') && apart) || (starts_line && after.starts_with('\n')) {
        link.start..link.end + 1
    } else if before.ends_with(' ')
        && (after.is_empty() || after.starts_with('\n') || after.starts_with(TAG_TAIL))
    {
        link.start - 1..link.end
    } else {
        link
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn press(text: &str) -> String {
        let (range, new) = next_state(text);
        let mut text = text.to_string();
        text.replace_range(range, &new);
        text
    }

    #[test]
    fn a_state_is_a_link_or_the_first_word() {
        for (text, state) in [
            ("TODO buy milk", Some("TODO")),
            ("TODO", Some("TODO")),
            ("DONE\nmore", Some("DONE")),
            ("LATER x #done", Some("LATER")),
            ("buy milk #todo", Some("TODO")),
            ("buy [[Doing]] milk", Some("DOING")),
            ("#[[DONE]] x", Some("DONE")),
            // Not at the start, not in capitals, or not a whole word.
            ("buy milk TODO", None),
            (" TODO x", None),
            ("Todo x", None),
            ("TODOs", None),
            ("TODO: x", None),
            ("#TODO/x", None),
            // Code.
            ("`TODO` x `#TODO`", None),
            ("```\n#TODO\n```", None),
        ] {
            assert_eq!(state_of(text), state, "{text}");
        }
    }

    #[test]
    fn the_next_state_keeps_the_form() {
        for (before, after) in [
            ("buy milk", "TODO buy milk"),
            ("", "TODO "),
            ("LATER x", "DOING x"),
            ("TODO x", "DOING x"),
            ("DOING x", "DONE x"),
            ("DONE x", "x"),
            ("DONE", ""),
            ("x #todo", "x #DOING"),
            ("[[todo]] x", "[[DOING]] x"),
            ("x #[[DOING]]y", "x #[[DONE]]y"),
            // The first state is the one that moves.
            ("TODO x #DONE", "DOING x #DONE"),
            // Code is not touched, and a fence stays a fence.
            ("`#TODO` x", "TODO `#TODO` x"),
            ("```\nx\n```", "TODO\n```\nx\n```"),
            // DONE goes with one space. Words and lines stay apart.
            ("a #DONE b", "a b"),
            ("a #DONE", "a"),
            ("a #DONE, b", "a, b"),
            ("a [[DONE]]b", "a b"),
            ("a[[DONE]] b", "a b"),
            ("a[[DONE]]b", "ab"),
            ("([[DONE]] b)", "(b)"),
            ("[[Alice]][[DONE]] b", "[[Alice]] b"),
            ("a,[[DONE]] b", "a, b"),
            ("a #DONE#b", "a #b"),
            ("a #DONE\nb", "a\nb"),
            ("a\n#DONE\nb", "a\nb"),
        ] {
            assert_eq!(press(before), after, "{before}");
        }
    }

    proptest! {
        /// Taking DONE out leaves the words around it as they were.
        #[test]
        fn no_words_join(before in "[aé\u{301}🙂 \n]{0,4}", after in "[aé🙂 \n]{0,4}") {
            let words = |text: &str| -> Vec<String> {
                text.split_whitespace().map(str::to_string).collect()
            };
            let left = press(&format!("{before}[[DONE]]{after}"));
            prop_assert_eq!(words(&left), words(&format!("{before}{after}")));
        }

        /// Four presses on a block that is no task go through the states and
        /// give the block back as it was.
        #[test]
        fn the_cycle_comes_back(mut text in "(\\[\\[|\\]\\]|#|TODO|DONE|done|a|,| |`|\n|```){0,8}") {
            // Each state in the text is gone after at most three presses.
            for _ in 0..3 * 8 {
                if state_of(&text).is_some() {
                    text = press(&text);
                }
            }
            prop_assert_eq!(state_of(&text), None);
            let todo = press(&text);
            prop_assert_eq!(state_of(&todo), Some("TODO"));
            let doing = press(&todo);
            prop_assert_eq!(state_of(&doing), Some("DOING"));
            let done = press(&doing);
            prop_assert_eq!(state_of(&done), Some("DONE"));
            prop_assert_eq!(press(&done), text);
        }
    }
}
