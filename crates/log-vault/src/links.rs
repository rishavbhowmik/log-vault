//! The links in a block: which one is at a position, which ones the block
//! offers to open, and how block references are drawn. A reference `((id))`
//! is drawn as the first line of its target, in the columns the reference
//! itself takes. So the rows of a block are the same either way, and a place
//! on screen is a place in the stored text.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use lv_core::{Uuid, block_ref_text, block_refs, name_key, ref_spans, web_links};

use crate::outline::{char_width, screen_lines, width};

/// The most rows a link takes in the box of links.
pub const PREVIEW_ROWS: usize = 3;

/// The start of every block that is referred to on screen: enough lines for
/// the box, and one more to tell that there are more. An id that is not in
/// it has no block, or an empty one.
pub type Targets = HashMap<Uuid, String>;

/// What a link opens.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Link {
    Page(String),
    Block(Uuid),
    /// A web address.
    Web(String),
}

impl Link {
    /// Whether two links open the same thing.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        self.key() == other.key()
    }

    fn key(&self) -> Self {
        match self {
            Self::Page(name) => Self::Page(name_key(name)),
            other => other.clone(),
        }
    }

    /// What the box of links calls it.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Page(_) => "page",
            Self::Block(_) => "block",
            Self::Web(_) => "web",
        }
    }
}

/// The links of a block, in the order of the text, each with its place in it.
fn links(text: &str) -> Vec<(Range<usize>, Link)> {
    let pages = ref_spans(text)
        .into_iter()
        .map(|span| (span.range, Link::Page(span.name)));
    let blocks = block_refs(text)
        .into_iter()
        .map(|found| (found.range, Link::Block(found.id)));
    let web = web_links(text)
        .into_iter()
        .map(|range| (range.clone(), Link::Web(text[range].to_string())));
    let mut links: Vec<_> = pages.chain(blocks).chain(web).collect();
    links.sort_by_key(|(range, _)| range.start);
    links
}

/// The link the character at `at` is part of, if any.
#[must_use]
pub fn link_at(text: &str, at: usize) -> Option<Link> {
    let mut links = links(text).into_iter();
    links.find(|(range, _)| range.contains(&at)).map(|l| l.1)
}

/// The link at a text cursor, which stands between two characters: the link
/// that starts or goes on there, or else the one that ends there.
#[must_use]
pub fn link_near(text: &str, at: usize) -> Option<Link> {
    link_at(text, at).or_else(|| {
        let mut links = links(text).into_iter();
        links.find(|(range, _)| range.end == at).map(|l| l.1)
    })
}

/// The links a block offers to open: all of them, each target once.
#[must_use]
pub fn offered(text: &str) -> Vec<Link> {
    let mut seen = HashSet::new();
    links(text)
        .into_iter()
        .map(|(_, link)| link)
        .filter(|link| seen.insert(link.key()))
        .collect()
}

/// One row of the box of links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRow {
    /// The number of its link.
    pub link: usize,
    /// It is the first row of that link.
    pub first: bool,
    pub text: String,
}

/// The rows of the box of links, `room` columns wide: for each link up to
/// [`PREVIEW_ROWS`] rows of what it opens, ending in `…` if there is more.
#[must_use]
pub fn link_rows(links: &[Link], targets: &Targets, room: usize) -> Vec<LinkRow> {
    let mut rows = Vec::new();
    for (link, opens) in links.iter().enumerate() {
        let text = match opens {
            Link::Page(text) | Link::Web(text) => text.clone(),
            Link::Block(id) => match targets.get(id) {
                Some(text) => text.trim().to_string(),
                None => block_ref_text(*id),
            },
        };
        let parts = screen_lines(&text, room, true);
        let more = parts.len() > PREVIEW_ROWS;
        for (row, part) in parts.into_iter().take(PREVIEW_ROWS).enumerate() {
            let line = text[part].trim_end();
            let text = if more && row + 1 == PREVIEW_ROWS {
                format!("{}…", start_of(line, room.saturating_sub(1)))
            } else {
                line.to_string()
            };
            rows.push(LinkRow {
                link,
                first: row == 0,
                text,
            });
        }
    }
    rows
}

/// The rows to show when only `height` fit: the selected link whole, and as
/// many before it as there is room for.
#[must_use]
pub fn rows_in_view(rows: &[LinkRow], selected: usize, height: usize) -> Range<usize> {
    let start = rows.iter().position(|row| row.link == selected);
    let end = rows.iter().rposition(|row| row.link == selected);
    let (start, end) = (start.unwrap_or(0), end.map_or(0, |last| last + 1));
    let top = end.saturating_sub(height).min(start);
    top..(top + height).min(rows.len())
}

/// The start of `text`, at most `room` columns wide.
fn start_of(text: &str, room: usize) -> &str {
    let mut x = 0;
    let end = text.char_indices().find(|(_, c)| {
        x += char_width(*c);
        x > room
    });
    &text[..end.map_or(text.len(), |(at, _)| at)]
}

/// The line that stands for a block where there is room for one.
#[must_use]
pub fn first_line(text: &str) -> &str {
    text.trim().lines().next().unwrap_or_default().trim_end()
}

/// What a block reference shows: the first line of its target, in exactly
/// `room` columns. A short one is centred, a long one is cut with `…`.
fn label(target: &str, room: usize) -> String {
    let line = first_line(target);
    let text = if width(line) <= room {
        line.to_string()
    } else {
        format!("{}…", start_of(line, room.saturating_sub(1)))
    };
    let free = room.saturating_sub(width(&text));
    let left = free / 2;
    format!("{}{text}{}", " ".repeat(left), " ".repeat(free - left))
}

/// One row of a block as it is drawn. It is as wide as the stored text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub text: String,
    /// The parts that are block references, and whether each has a target.
    parts: Vec<(Range<usize>, bool)>,
}

impl Shown {
    /// The row as it is stored: how a block is drawn while it is edited.
    #[must_use]
    pub fn as_stored(text: &str) -> Self {
        Self {
            text: text.to_string(),
            parts: Vec::new(),
        }
    }

    /// The part `row` of a block's text, with what its block references
    /// show. One that has no target stays as written. In a narrow box a
    /// reference can be on two rows: each has its part of what is shown.
    #[must_use]
    pub fn new(text: &str, row: Range<usize>, targets: &Targets) -> Self {
        // Nearly every row: nothing to look for.
        if !text.contains("((") {
            return Self::as_stored(&text[row]);
        }
        let mut shown = Self::as_stored("");
        let mut done = row.start;
        for found in block_refs(text) {
            let part = found.range.start.max(row.start)..found.range.end.min(row.end);
            if part.is_empty() {
                continue;
            }
            shown.text.push_str(&text[done..part.start]);
            done = part.end;
            let start = shown.text.len();
            let target = targets.get(&found.id);
            if let Some(target) = target {
                // A reference has one column for each byte.
                let label = label(target, found.range.len());
                let columns = part.start - found.range.start..part.end - found.range.start;
                shown.text.push_str(&columns_of(&label, columns));
            } else {
                shown.text.push_str(&text[part]);
            }
            shown
                .parts
                .push((start..shown.text.len(), target.is_some()));
        }
        shown.text.push_str(&text[done..row.end]);
        shown
    }

    /// Whether the character at `at` is part of a block reference, and if
    /// so, whether that has a target.
    #[must_use]
    pub fn reference(&self, at: usize) -> Option<bool> {
        let part = self.parts.iter().find(|(range, _)| range.contains(&at));
        part.map(|(_, found)| *found)
    }
}

/// These columns of `text`. Half of a wide character becomes a space.
fn columns_of(text: &str, columns: Range<usize>) -> String {
    let mut out = String::new();
    let mut x = 0;
    for c in text.chars() {
        let place = x..x + char_width(c);
        x = place.end;
        if columns.start <= place.start && place.end <= columns.end {
            out.push(c);
        } else {
            let half = place.filter(|x| columns.contains(x)).count();
            out.push_str(&" ".repeat(half));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "6b15846e-7042-4fae-a3b3-ab01d6725f89";
    const B: &str = "00000000-0000-4000-8000-000000000001";

    fn id(text: &str) -> Uuid {
        Uuid::try_parse(text).unwrap()
    }

    #[test]
    fn a_reference_is_drawn_in_its_own_columns() {
        let long = "日本".repeat(30);
        let exact = "x".repeat(40);
        for (target, expected) in [
            ("milk", format!("{0}milk{0}", " ".repeat(18))),
            (
                " odd \nmore",
                format!("{}odd{}", " ".repeat(18), " ".repeat(19)),
            ),
            (&exact, exact.clone()),
            (&format!("{exact}y"), format!("{}…", &exact[1..])),
            // A wide character that would be cut in half leaves a column.
            (&long, format!("{}日… ", "日本".repeat(9))),
        ] {
            let targets = Targets::from([(id(A), target.to_string())]);
            let text = format!("é (({A})) z");
            let row = |row: Range<usize>| Shown::new(&text, row, &targets);
            let whole = row(0..text.len());
            assert_eq!(whole.text, format!("é {expected} z"));
            assert_eq!(whole.reference("é ".len()), Some(true));
            assert_eq!(
                (whole.reference(0), whole.reference(whole.text.len() - 1)),
                (None, None)
            );
            // Broken anywhere, both rows are as wide as the stored text.
            for at in 3..=text.len() {
                let (a, b) = (row(0..at), row(at..text.len()));
                assert_eq!(width(&a.text), width(&text[..at]), "{at}");
                assert_eq!(width(&b.text), width(&text[at..]), "{at}");
            }
        }
        // No target: as written. A target's own references are not filled in.
        let targets = Targets::from([(id(A), format!("(({B}))"))]);
        let text = format!("(({B}))(({A}))");
        let shown = Shown::new(&text, 0..text.len(), &targets);
        assert_eq!(shown.text, format!("(({B}))(({B}))"));
        assert_eq!(
            (shown.reference(39), shown.reference(40)),
            (Some(false), Some(true))
        );
    }

    #[test]
    fn the_links_of_a_block() {
        let page = |name: &str| Link::Page(name.into());
        let web = |url: &str| Link::Web(url.into());
        let text = format!("TODO [[Alice]] (({A})) #alice [x](https://x.org) (({A})) `#d`");
        assert_eq!(
            offered(&text),
            [
                page("TODO"),
                page("Alice"),
                Link::Block(id(A)),
                web("https://x.org")
            ]
        );
        assert_eq!(offered("nothing"), []);
        // A character is in one link or in none. A cursor right after a link
        // still counts, but the link that starts there comes first.
        let text = "[[b]][[c]] d";
        assert_eq!(link_at(text, 5), Some(page("c")));
        assert_eq!(
            (link_at(text, 10), link_near(text, 10)),
            (None, Some(page("c")))
        );
        assert_eq!(
            (link_near(text, 5), link_near(text, 11)),
            (Some(page("c")), None)
        );
    }

    #[test]
    fn the_box_shows_three_rows_of_a_block() {
        let targets = Targets::from([(id(A), "one two\nthree\nfour\nfive".to_string())]);
        let links = [
            Link::Page("P".into()),
            Link::Block(id(A)),
            Link::Block(id(B)),
        ];
        let rows = link_rows(&links, &targets, 40);
        let shown: Vec<_> = rows.iter().map(|r| (r.link, r.first, &*r.text)).collect();
        assert_eq!(
            shown,
            [
                (0, true, "P"),
                (1, true, "one two"),
                (1, false, "three"),
                (1, false, "four…"),
                (2, true, &*format!("(({B}))"))
            ]
        );
        // Long lines wrap, and `…` always fits.
        let rows = link_rows(&links[1..2], &targets, 5);
        let shown: Vec<_> = rows.iter().map(|r| &*r.text).collect();
        assert_eq!(shown, ["one", "two", "thre…"]);
        // Scrolled so that the selected link is whole.
        let rows = link_rows(&links, &targets, 40);
        assert_eq!(rows_in_view(&rows, 0, 3), 0..3);
        assert_eq!(rows_in_view(&rows, 1, 3), 1..4);
        assert_eq!(rows_in_view(&rows, 2, 3), 2..5);
        assert_eq!(rows_in_view(&rows, 1, 2), 1..3);
        assert_eq!(rows_in_view(&rows, 2, 9), 0..5);
    }
}
