//! Undo and redo for one page.
//!
//! A step stores the rows it changed, as they were before and after, so
//! undoing puts back real text instead of replaying an edit backwards.

use crate::outline::Row;

/// Steps kept per page. Older ones are forgotten.
const MAX_STEPS: usize = 1000;

/// Where the cursor is: a section of the page, a row in it, a position in
/// the row's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Place {
    pub section: usize,
    pub row: usize,
    pub at: usize,
}

/// What kind of edit this is. A run of one kind is one step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Typing,
    Deleting,
    /// Anything that changes the blocks themselves. Always its own step.
    Structure,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Step {
    section: usize,
    /// The first row that changed.
    start: usize,
    old: Vec<Row>,
    new: Vec<Row>,
    before: Place,
    after: Place,
}

/// An edit in progress: the section as it was when the run began.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    kind: Kind,
    rows: Vec<Row>,
    place: Place,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    open: Option<Open>,
}

impl History {
    /// The section with an unfinished run of edits, if any. It must be
    /// [`Self::commit`]ted before anything else happens to the history.
    #[must_use]
    pub fn open_section(&self) -> Option<usize> {
        self.open.as_ref().map(|open| open.place.section)
    }

    /// True if an edit of this kind, here, just continues the open run.
    #[must_use]
    pub fn continues(&self, kind: Kind, section: usize) -> bool {
        kind != Kind::Structure
            && self
                .open
                .as_ref()
                .is_some_and(|open| open.kind == kind && open.place.section == section)
    }

    /// Call before an edit that starts a new run. `rows` is the section
    /// about to change, `place` the cursor.
    pub fn begin(&mut self, kind: Kind, place: Place, rows: &[Row]) {
        debug_assert!(self.open.is_none(), "commit the open run first");
        self.open = Some(Open {
            kind,
            rows: rows.to_vec(),
            place,
        });
    }

    /// Ends the open run. `rows` is its section as it is now.
    pub fn commit(&mut self, rows: &[Row], place: Place) {
        let Some(open) = self.open.take() else { return };
        let same = |(a, b): &(&Row, &Row)| a == b;
        let head = open.rows.iter().zip(rows).take_while(same).count();
        if head == open.rows.len() && head == rows.len() {
            return; // nothing changed
        }
        let (old, new) = (&open.rows[head..], &rows[head..]);
        let tail = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take_while(same)
            .count();
        self.undo.push(Step {
            section: open.place.section,
            start: head,
            old: old[..old.len() - tail].to_vec(),
            new: new[..new.len() - tail].to_vec(),
            before: open.place,
            after: place,
        });
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// The section the next undo (or redo) changes.
    #[must_use]
    pub fn next_section(&self, redo: bool) -> Option<usize> {
        let steps = if redo { &self.redo } else { &self.undo };
        steps.last().map(|step| step.section)
    }

    /// Takes back the last step (or, with `redo`, does it again) in `rows`,
    /// the section [`Self::next_section`] named. Returns where the cursor goes.
    ///
    /// # Errors
    /// The rows are not as the step left them: the history no longer fits
    /// the page and is dropped. Nothing is changed then.
    #[allow(clippy::result_unit_err)]
    pub fn step(&mut self, redo: bool, rows: &mut Vec<Row>) -> Result<Option<Place>, ()> {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some(step) = from.pop() else {
            return Ok(None);
        };
        let (expect, put, place) = if redo {
            (&step.old, &step.new, step.after)
        } else {
            (&step.new, &step.old, step.before)
        };
        let end = step.start + expect.len();
        if rows.get(step.start..end) != Some(expect.as_slice()) {
            *self = Self::default();
            return Err(());
        }
        rows.splice(step.start..end, put.iter().cloned());
        to.push(step);
        Ok(Some(place))
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.undo.is_empty() && self.redo.is_empty() && self.open.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::{blocks_from_rows, rows_from_blocks};

    fn rows_from_text(text: &str) -> Vec<Row> {
        rows_from_blocks(lv_core::parse(text))
    }

    fn text_from_rows(rows: &[Row]) -> String {
        lv_core::render(&blocks_from_rows(rows))
    }

    fn place(row: usize, at: usize) -> Place {
        Place {
            section: 0,
            row,
            at,
        }
    }

    #[test]
    fn steps_go_back_and_forth() {
        let mut rows = rows_from_text("- a\n- b\n- c");
        let mut history = History::default();

        history.begin(Kind::Typing, place(1, 1), &rows);
        rows[1].text.push_str("ee");
        assert!(history.continues(Kind::Typing, 0));
        assert!(!history.continues(Kind::Deleting, 0) && !history.continues(Kind::Typing, 1));
        history.commit(&rows, place(1, 3));

        history.begin(Kind::Structure, place(1, 3), &rows);
        let removed = rows.remove(2).id;
        history.commit(&rows, place(1, 3));

        // A run that changed nothing is not a step.
        history.begin(Kind::Typing, place(0, 0), &rows);
        history.commit(&rows, place(0, 0));

        assert_eq!(history.step(false, &mut rows), Ok(Some(place(1, 3))));
        assert_eq!(text_from_rows(&rows), "- a\n- bee\n- c");
        assert_eq!(rows[2].id, removed, "the same block is back");
        assert_eq!(history.step(false, &mut rows), Ok(Some(place(1, 1))));
        assert_eq!(text_from_rows(&rows), "- a\n- b\n- c");
        assert_eq!(history.step(false, &mut rows), Ok(None));
        assert_eq!(history.step(true, &mut rows), Ok(Some(place(1, 3))));
        assert_eq!(text_from_rows(&rows), "- a\n- bee\n- c");

        // A new edit drops what could be redone.
        history.begin(Kind::Typing, place(0, 1), &rows);
        rows[0].text.push('!');
        history.commit(&rows, place(0, 2));
        assert_eq!(history.step(true, &mut rows), Ok(None));
    }

    #[test]
    fn a_page_changed_behind_its_back_drops_the_history() {
        let mut rows = rows_from_text("- a");
        let mut history = History::default();
        history.begin(Kind::Typing, place(0, 1), &rows);
        rows[0].text.push('b');
        history.commit(&rows, place(0, 2));

        rows[0].text = "something else".into();
        assert_eq!(history.step(false, &mut rows), Err(()));
        assert_eq!(rows[0].text, "something else");
        assert!(history.is_empty());
    }
}
