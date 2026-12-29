//! The editing core: a section's blocks as rows, and the edits on them.
//! Pure: no terminal, no I/O. Positions in a block's text are byte offsets,
//! always on a character boundary.

use std::ops::Range;

use lv_core::{Block, Uuid, block_refs, file_refs, next_state, parse, stored_form};
use lv_store::new_block_id;
use unicode_width::UnicodeWidthChar;

/// One block on screen. `depth` 0 is the top level of its section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The id of the block, from the moment its row is made.
    pub id: Uuid,
    pub depth: usize,
    /// The block's text. `\n` separates its lines. Never has the `- ` marker.
    pub text: String,
}

/// A tab is drawn as one space.
#[must_use]
pub fn char_width(c: char) -> usize {
    if c == '\t' { 1 } else { c.width().unwrap_or(0) }
}

/// Screen columns `text` takes.
#[must_use]
pub fn width(text: &str) -> usize {
    text.chars().map(char_width).sum()
}

impl Row {
    /// A new block, with an id of its own.
    #[must_use]
    pub fn new(depth: usize, text: String) -> Self {
        Self {
            id: new_block_id(),
            depth,
            text,
        }
    }
}

/// The rows of a section's stored blocks. Always at least one row.
#[must_use]
pub fn rows_from_blocks(blocks: Vec<Block>) -> Vec<Row> {
    let mut rows: Vec<Row> = blocks
        .into_iter()
        .map(|block| Row {
            id: block.id.unwrap_or_else(new_block_id),
            depth: block.depth,
            text: block.content,
        })
        .collect();
    if rows.is_empty() {
        rows.push(Row::new(0, String::new()));
    }
    rows
}

/// The blocks to store for these rows. Empty blocks at the end are left out.
#[must_use]
pub fn blocks_from_rows(rows: &[Row]) -> Vec<Block> {
    let used = rows
        .iter()
        .rposition(|row| !row.text.trim().is_empty())
        .map_or(0, |last| last + 1);
    let blocks: Vec<Block> = rows[..used]
        .iter()
        .map(|row| Block {
            id: Some(row.id),
            depth: row.depth,
            content: row.text.clone(),
        })
        .collect();
    stored_form(&blocks)
}

/// Whether two lists of stored blocks are the same. A part that was split
/// off a block has no id until it is stored, so it fits any id.
#[must_use]
pub fn same_blocks(a: &[Block], b: &[Block]) -> bool {
    let same = |(a, b): (&Block, &Block)| {
        (a.depth, &a.content) == (b.depth, &b.content)
            && (a.id == b.id || a.id.is_none() || b.id.is_none())
    };
    a.len() == b.len() && a.iter().zip(b).all(same)
}

/// The screen lines of a block's text, as byte ranges. Every line of the
/// text gives at least one. With `wrap`, a line longer than `width` columns
/// continues on the next screen line, broken after a space where it can.
#[must_use]
pub fn screen_lines(text: &str, width: usize, wrap: bool) -> Vec<Range<usize>> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut base = 0;
    for line in text.split('\n') {
        let mut start = 0;
        if wrap {
            let mut x = 0;
            let mut after_space = None;
            for (i, c) in line.char_indices() {
                let w = char_width(c);
                if x + w > width && i > start {
                    let cut = after_space.filter(|at| *at > start).unwrap_or(i);
                    lines.push(base + start..base + cut);
                    start = cut;
                    x = self::width(&line[cut..i]);
                    after_space = None;
                }
                x += w;
                if c == ' ' {
                    after_space = Some(i + 1);
                }
            }
        }
        lines.push(base + start..base + line.len());
        base += line.len() + 1;
    }
    lines
}

/// The screen line the position `at` is on. A position where a long line
/// was broken belongs to the line that starts there.
#[must_use]
pub fn line_of(lines: &[Range<usize>], at: usize) -> usize {
    lines.iter().rposition(|l| l.start <= at).unwrap_or(0)
}

/// The position at screen column `x` of screen line `line`.
#[must_use]
pub fn position_at(text: &str, lines: &[Range<usize>], line: usize, x: usize) -> usize {
    let range = lines[line].clone();
    let mut column = 0;
    let mut at = range.end;
    for (i, c) in text[range.clone()].char_indices() {
        column += char_width(c);
        if column > x {
            at = range.start + i;
            break;
        }
    }
    // The end of a broken line is the start of the next one: stay on this one.
    let broken = lines
        .get(line + 1)
        .is_some_and(|next| next.start == range.end);
    if broken && at == range.end && range.start < range.end {
        at = before(text, at);
    }
    at
}

/// The position one character before `at`.
#[must_use]
pub fn before(text: &str, at: usize) -> usize {
    text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
}

/// The position one character after `at`.
#[must_use]
pub fn after(text: &str, at: usize) -> usize {
    text[at..]
        .chars()
        .next()
        .map_or(text.len(), |c| at + c.len_utf8())
}

/// Start and end of the line of text (not screen line) `at` is on.
#[must_use]
pub fn text_line(text: &str, at: usize) -> Range<usize> {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    start..end
}

/// The row after `row` and all its children.
#[must_use]
pub fn subtree_end(rows: &[Row], row: usize) -> usize {
    let depth = rows[row].depth;
    rows[row + 1..]
        .iter()
        .position(|r| r.depth <= depth)
        .map_or(rows.len(), |n| row + 1 + n)
}

/// Makes the depths a valid tree: the first row at the top, and no row more
/// than one level deeper than the row above it.
fn tidy(rows: &mut [Row]) {
    let mut limit = 0;
    for row in rows {
        row.depth = row.depth.min(limit);
        limit = row.depth + 1;
    }
}

/// Enter at a position: breaks the block in two. The text after it goes to a
/// new block, see [`open_below`]. A line break right there is used up. A
/// reference to a block or a file stays whole: the break is after it. At the
/// start, a new empty block goes above instead, so the block with the text
/// keeps its id and its children.
///
/// In a nested block without text, with no sibling after it, the block goes
/// one level up, with its children. A block with a later sibling stays: one
/// level up it would take that one over as a child.
///
/// Returns the row and position of the cursor.
pub fn enter(rows: &mut Vec<Row>, row: usize, at: usize) -> (usize, usize) {
    let depth = rows[row].depth;
    if rows[row].text.trim().is_empty() {
        let next = rows.get(subtree_end(rows, row));
        let last = next.is_none_or(|next| next.depth < depth);
        if last && outdent(rows, row) {
            return (row, 0);
        }
        return (open_below(rows, row), 0);
    }
    if at == 0 {
        rows.insert(row, Row::new(depth, String::new()));
        return (row + 1, 0);
    }
    let text = &rows[row].text;
    let blocks = block_refs(text).into_iter().map(|link| link.range);
    let files = file_refs(text).into_iter().map(|link| link.range);
    let inside = blocks.chain(files).find(|r| r.start < at && at < r.end);
    let at = inside.map_or(at, |range| range.end);
    let mut rest = rows[row].text.split_off(at);
    if rows[row].text.ends_with('\n') {
        rows[row].text.pop();
    } else if rest.starts_with('\n') {
        rest.remove(0);
    }
    let new = open_below(rows, row);
    rows[new].text = rest;
    (new, 0)
}

/// A new empty block on the row right below. If `row` has children
/// that is its first child, otherwise its next sibling. Returns the new row.
pub fn open_below(rows: &mut Vec<Row>, row: usize) -> usize {
    let depth = rows[row].depth;
    let has_children = rows.get(row + 1).is_some_and(|next| next.depth > depth);
    let new = Row::new(depth + usize::from(has_children), String::new());
    rows.insert(row + 1, new);
    row + 1
}

/// Backspace at the start of a block: its text joins the block above, and
/// its children stay below. Returns where the two texts meet.
pub fn join_up(rows: &mut Vec<Row>, row: usize) -> Option<usize> {
    if row == 0 {
        return None;
    }
    let end = subtree_end(rows, row);
    let gone = rows.remove(row);
    // Children of the block that went: if the block above was their
    // grandparent, they move up one level to become its children.
    let above = rows[row - 1].depth;
    for child in &mut rows[row..end - 1] {
        child.depth -= gone.depth.saturating_sub(above);
    }
    let meet = rows[row - 1].text.len();
    rows[row - 1].text.push_str(&gone.text);
    tidy(rows);
    Some(meet)
}

/// Tab: the block and its children go one level deeper, under the block above.
pub fn indent(rows: &mut [Row], row: usize) -> bool {
    if row == 0 || rows[row].depth > rows[row - 1].depth {
        return false;
    }
    let end = subtree_end(rows, row);
    rows[row..end].iter_mut().for_each(|r| r.depth += 1);
    true
}

/// Shift+Tab: the block and its children go one level up.
pub fn outdent(rows: &mut [Row], row: usize) -> bool {
    if rows[row].depth == 0 {
        return false;
    }
    let end = subtree_end(rows, row);
    rows[row..end].iter_mut().for_each(|r| r.depth -= 1);
    true
}

/// `- ` typed at the start of a line. `at` is right after the `-`.
/// On the first line the marker just goes: the block is already a block.
/// On a later line, that line and the ones after it become a new block
/// below. Returns the row and position of the cursor.
pub fn marker(rows: &mut Vec<Row>, row: usize, at: usize) -> (usize, usize) {
    let line = text_line(&rows[row].text, at).start;
    let rest = rows[row].text[at..].to_string();
    if line == 0 {
        rows[row].text = rest;
        return (row, 0);
    }
    rows[row].text.truncate(line - 1);
    let new = open_below(rows, row);
    rows[new].text = rest;
    (new, 0)
}

/// Moves the task state of a block on. The cursor stays on its character.
/// Returns its new position.
pub fn next_task(text: &mut String, at: usize) -> usize {
    let (range, new) = next_state(text);
    text.replace_range(range.clone(), &new);
    if at >= range.end {
        at - range.len() + new.len()
    } else {
        at.min(range.start + new.len())
    }
}

/// Pastes `text` at a position. Its lines go into the block as lines; a line
/// starting with `- ` starts a new block, and so do the lines after it
/// (read as block text, with indentation as depth). Returns the cursor.
pub fn paste(rows: &mut Vec<Row>, row: usize, at: usize, text: &str) -> (usize, usize) {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let is_block = |line: &str| {
        let line = line.trim_start_matches([' ', '\t']);
        line.trim_end() == "-" || line.starts_with("- ")
    };
    let mut offset = 0;
    let mut blocks_from = text.len();
    for line in text.split('\n') {
        if is_block(line) {
            blocks_from = offset;
            break;
        }
        offset += line.len() + 1;
    }
    // The line break before the first block line only separated the two.
    let lines = &text[..blocks_from.min(text.len())];
    let lines = if blocks_from < text.len() {
        lines.strip_suffix('\n').unwrap_or(lines)
    } else {
        lines
    };
    rows[row].text.insert_str(at, lines);
    let mut cursor = (row, at + lines.len());

    let blocks = parse(text.get(blocks_from..).unwrap_or(""));
    if blocks.is_empty() {
        return cursor;
    }
    let depth = rows[row].depth;
    let mut to = subtree_end(rows, row);
    // Pasted into an empty block: the first pasted block takes its place,
    // and is that block from then on.
    let mut taken = None;
    if rows[row].text.is_empty() && to == row + 1 {
        taken = Some(rows.remove(row).id);
        to = row;
    }
    for block in blocks {
        let mut new = Row::new(depth + block.depth, block.content);
        new.id = taken.take().unwrap_or(new.id);
        cursor = (to, new.text.len());
        rows.insert(to, new);
        to += 1;
    }
    tidy(rows);
    cursor
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<Row> {
        rows_from_blocks(parse(text))
    }

    fn text(rows: &[Row]) -> String {
        lv_core::render(&blocks_from_rows(rows))
    }

    fn ids(rows: &[Row]) -> Vec<Uuid> {
        rows.iter().map(|row| row.id).collect()
    }

    #[test]
    fn stored_text_and_rows() {
        let empty = rows("");
        assert_eq!(empty.len(), 1);
        assert_eq!((empty[0].depth, empty[0].text.as_str()), (0, ""));
        let page = "- a\n  second line\n  - b\n- c";
        assert_eq!(text(&rows(page)), page);
        // Empty blocks at the end are not stored; one in the middle is.
        let mut with_empty = rows("- a\n- \n- b");
        open_below(&mut with_empty, 2);
        assert_eq!(text(&with_empty), "- a\n- \n- b");
    }

    /// What happens to a block's id in every edit (docs/concepts.md, "Block
    /// identity").
    #[test]
    fn a_block_keeps_its_id() {
        let mut page = rows("- a\n- b\n  - c");
        let [a, b, c] = ids(&page)[..] else { panic!() };
        // Tab and Shift+Tab.
        assert!(indent(&mut page, 1) && outdent(&mut page, 1));
        assert_eq!(ids(&page), [a, b, c]);
        // Enter: the old block keeps its own.
        open_below(&mut page, 0);
        let new = page[1].id;
        assert!(![a, b, c].contains(&new));
        assert_eq!(ids(&page), [a, new, b, c]);
        // A join: the upper one stays.
        join_up(&mut page, 1);
        assert_eq!(ids(&page), [a, b, c]);
        // A typed `- `: the first part keeps it.
        page[0].text = "a\n-x".into();
        marker(&mut page, 0, 3);
        assert_eq!((page[0].id, page[2].id), (a, b));
        // Pasted blocks are new, except the one that takes the place of an
        // empty block.
        let mut page = rows("- a\n- ");
        let [a, empty] = ids(&page)[..] else { panic!() };
        paste(&mut page, 1, 0, "- x\n- y");
        assert_eq!(ids(&page)[..2], [a, empty]);
        assert!(![a, empty].contains(&page[2].id));

        // A row whose text holds a block marker is stored as two blocks. Only
        // the first is the row's block.
        page[0].text = "a\n- z".into();
        let stored = blocks_from_rows(&page[..1]);
        assert_eq!((stored[0].id, stored[1].id), (Some(a), None));
        let reopened = rows_from_blocks(stored.clone());
        assert!(same_blocks(&stored, &blocks_from_rows(&reopened)));
        assert!(!same_blocks(&stored, &blocks_from_rows(&page[1..])));
    }

    #[test]
    fn long_lines_break_after_a_space() {
        let cut = |text: &str, width| -> Vec<String> {
            let lines = screen_lines(text, width, true);
            lines.into_iter().map(|l| text[l].to_string()).collect()
        };
        assert_eq!(cut("one two three", 8), ["one two ", "three"]);
        assert_eq!(cut("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(cut("ab\n\ncd", 8), ["ab", "", "cd"]);
        assert_eq!(cut("日本語", 4), ["日本", "語"]);
        assert_eq!(cut("", 4), [""]);
        assert_eq!(screen_lines("one two three", 8, false).len(), 1);
        assert_eq!(screen_lines("x", 0, true).len(), 1, "no width at all");
    }

    #[test]
    fn positions_on_screen_lines() {
        let text = "one two three\nx";
        let lines = screen_lines(text, 8, true);
        assert_eq!(lines, [0..8, 8..13, 14..15]);
        // The break belongs to the second line; the line end to its own line.
        assert_eq!((line_of(&lines, 7), line_of(&lines, 8)), (0, 1));
        assert_eq!((line_of(&lines, 13), line_of(&lines, 14)), (1, 2));
        assert_eq!(position_at(text, &lines, 1, 2), 10);
        assert_eq!(
            position_at(text, &lines, 0, 99),
            7,
            "stays on the broken line"
        );
        assert_eq!(position_at(text, &lines, 1, 99), 13);
        assert_eq!((before("aé", 3), after("aé", 1), after("a", 1)), (1, 3, 1));
        assert_eq!(text_line(text, 14), 14..15);
    }

    #[test]
    fn enter_opens_the_row_right_below() {
        let mut page = rows("- a\n  - child\n- b");
        // With children: the new block is the first child.
        assert_eq!(open_below(&mut page, 0), 1);
        assert_eq!((page[1].depth, page[1].text.as_str()), (1, ""));
        // Without: the next sibling.
        assert_eq!(open_below(&mut page, 3), 4);
        assert_eq!(page[4].depth, 0);
    }

    #[test]
    fn enter_in_an_empty_block_goes_up_a_level() {
        let depths = |rows: &[Row]| rows.iter().map(|r| r.depth).collect::<Vec<_>>();
        let mut page = rows("- a\n  - b\n    - c\n    - ");
        let id = page[3].id;
        // Up to the top level it is the same block. Then a new one.
        for depth in [1, 0] {
            assert_eq!(enter(&mut page, 3, 0), (3, 0));
            assert_eq!((page.len(), page[3].id, page[3].depth), (4, id, depth));
        }
        assert_eq!(enter(&mut page, 3, 0), (4, 0));
        assert_eq!(depths(&page), [0, 1, 2, 0, 0]);

        // With a sibling after it, it stays, and so does the sibling.
        let mut page = rows("- a\n  - \n  - b");
        assert_eq!(enter(&mut page, 1, 0), (2, 0));
        assert_eq!(depths(&page), [0, 1, 1, 1]);
        // A block after it that is not a sibling doesn't matter.
        let mut page = rows("- a\n  - b\n    - \n  - c");
        assert_eq!(enter(&mut page, 2, 0), (2, 0));
        assert_eq!(depths(&page), [0, 1, 1, 1]);
        // Its children go along.
        let mut page = rows("- a\n  - \n    - b\n- c");
        assert_eq!(enter(&mut page, 1, 0), (1, 0));
        assert_eq!(depths(&page), [0, 0, 1, 0]);
        // White space is no text. Text is.
        page[2].text = " \n".into();
        assert_eq!((enter(&mut page, 2, 1), page[2].depth), ((2, 0), 0));
        let mut page = rows("- a\n  - b");
        assert_eq!(enter(&mut page, 1, 1), (2, 0));
        assert_eq!(depths(&page), [0, 1, 1]);
    }

    #[test]
    fn enter_breaks_a_block_in_two() {
        // In the text: the rest goes to the row below, a new block.
        let mut page = rows("- one two\n- b");
        let id = page[0].id;
        assert_eq!(enter(&mut page, 0, 4), (1, 0));
        assert_eq!(text(&page), "- one\n- two\n- b");
        assert_eq!(page[0].id, id);
        // With children: it is the first of them. A join takes it back.
        let mut page = rows("- ab\n  - c");
        assert_eq!(enter(&mut page, 0, 1), (1, 0));
        assert_eq!(text(&page), "- a\n  - b\n  - c");
        assert_eq!(join_up(&mut page, 1), Some(1));
        assert_eq!(text(&page), "- ab\n  - c");
        // At the start: an empty block above. The text keeps its block, its
        // children and the cursor.
        let mut page = rows("- a\n  - b\n    - c");
        let id = page[1].id;
        assert_eq!(enter(&mut page, 1, 0), (2, 0));
        assert_eq!((page[1].depth, page[1].text.as_str()), (1, ""));
        assert_eq!((page[2].id, page[2].depth, page[3].depth), (id, 1, 2));
        // A reference is not broken: the break is after it.
        let id = page[2].id;
        for link in [lv_core::block_ref_text(id), lv_core::file_ref_text(id)] {
            let mut page = rows(&format!("- see {link} first"));
            assert_eq!(enter(&mut page, 0, 10), (1, 0));
            assert_eq!(text(&page), format!("- see {link}\n-  first"));
        }
        // Between two lines, on either side of the break, the break goes.
        for at in [3, 4] {
            let mut page = rows("- one\n  two");
            assert_eq!(enter(&mut page, 0, at), (1, 0));
            assert_eq!(text(&page), "- one\n- two");
        }
    }

    #[test]
    fn joining_keeps_children() {
        let mut page = rows("- a\n  - b\n    - c\n  - d");
        // "b" joins its parent "a": b's child "c" becomes a's child.
        assert_eq!(join_up(&mut page, 1), Some(1));
        assert_eq!(text(&page), "- ab\n  - c\n  - d");
        assert_eq!(join_up(&mut page, 0), None);
    }

    #[test]
    fn indent_and_outdent_take_the_children_along() {
        let mut page = rows("- a\n- b\n  - c");
        assert!(indent(&mut page, 1));
        assert_eq!(text(&page), "- a\n  - b\n    - c");
        assert!(!indent(&mut page, 1), "already as deep as it can be");
        assert!(!indent(&mut page, 0));
        assert!(outdent(&mut page, 1));
        assert_eq!(text(&page), "- a\n- b\n  - c");
        assert!(!outdent(&mut page, 1));
    }

    #[test]
    fn a_typed_marker_starts_a_block() {
        // First line: the block is already a block.
        let mut page = rows("- -milk");
        assert_eq!(marker(&mut page, 0, 1), (0, 0));
        assert_eq!(text(&page), "- milk");
        // Later line: it and the lines after it become a new block.
        let mut page = rows("- one\n  -two\n  three\n- next");
        assert_eq!(marker(&mut page, 0, 5), (1, 0));
        assert_eq!(text(&page), "- one\n- two\n  three\n- next");
    }

    #[test]
    fn pasting_lines_and_blocks() {
        // Lines stay in the block.
        let mut page = rows("- ab");
        assert_eq!(paste(&mut page, 0, 1, "1\r\n2\n"), (0, 5));
        assert_eq!(page[0].text, "a1\n2\nb");
        // From the first `- ` line on, they are blocks below, children after.
        let mut page = rows("- top\n  - child\n- last");
        assert_eq!(paste(&mut page, 0, 3, " x\n- one\n  - two\nmore"), (3, 8));
        assert_eq!(
            text(&page),
            "- top x\n  - child\n- one\n  - two\n    more\n- last"
        );
        // Into an empty block: the pasted blocks take its place.
        let mut page = rows("- a\n  - ");
        assert_eq!(paste(&mut page, 1, 0, "- x\n- y"), (2, 1));
        assert_eq!(text(&page), "- a\n  - x\n  - y");
        // Part of an indented list: its blocks stay beside each other.
        let mut page = rows("- a");
        paste(&mut page, 0, 1, "    - x\n    - y\n      - z");
        assert_eq!(text(&page), "- a\n- x\n- y\n  - z");
    }
}
