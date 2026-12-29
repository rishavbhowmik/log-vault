//! The links in a block: which one is at a position, which ones the block
//! offers to open, and how references are drawn. A reference to a block,
//! `((id))`, is drawn as the first line of that block, and one to a file,
//! `((file:id))`, as its name, in the columns the reference itself takes. So
//! the rows of a block are the same either way. A link with its own text,
//! `[text]((…))`, is drawn as that text alone.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use lv_core::{Uuid, block_ref_text, block_refs, file_refs, name_key, ref_spans, web_links};

use crate::outline::{char_width, screen_lines, width};

/// The most rows a link takes in the box of links.
pub const PREVIEW_ROWS: usize = 3;

/// The start of every block that is referred to on screen: enough lines for
/// the box, and one more to tell that there are more. And the name of every
/// file. An id that is not in it has no block or file, or an empty block.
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

/// What a reference shows: the first line of its target, in exactly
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

/// A block's text as it is drawn while it is not edited: a link with its own
/// text, `[text]((…))`, is only that text. The rows of the block are the rows
/// of this. References without a text are still in it as written, so that
/// what they show doesn't move the rows: see [`Drawn::row`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn<'a> {
    pub text: Cow<'a, str>,
    links: Vec<DrawnLink>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DrawnLink {
    /// Where it is in the drawn text, and in the stored one.
    drawn: Range<usize>,
    stored: Range<usize>,
    /// Where its own text is in the stored one.
    label: Option<Range<usize>>,
    /// The block or the file. A page is always there.
    target: Option<Uuid>,
}

impl<'a> Drawn<'a> {
    #[must_use]
    pub fn new(stored: &'a str) -> Self {
        let mut drawn = Self {
            text: Cow::Borrowed(stored),
            links: Vec::new(),
        };
        // Nearly every block: nothing to look for.
        if !stored.contains("((") {
            return drawn;
        }
        let pages = ref_spans(stored).into_iter();
        let pages = pages.filter(|r| r.label.is_some());
        let pages = pages.map(|r| (r.range, r.label, None));
        let blocks = block_refs(stored).into_iter();
        let blocks = blocks.map(|r| (r.range, r.label, Some(r.id)));
        let files = file_refs(stored).into_iter();
        let files = files.map(|r| (r.range, r.label, Some(r.id)));
        let mut found: Vec<_> = pages.chain(blocks).chain(files).collect();
        found.sort_by_key(|(range, ..)| range.start);
        let mut text = String::new();
        let mut done = 0;
        for (range, label, target) in found {
            text.push_str(&stored[done..range.start]);
            done = range.end;
            let start = text.len();
            text.push_str(&stored[label.clone().unwrap_or(range.clone())]);
            drawn.links.push(DrawnLink {
                drawn: start..text.len(),
                stored: range,
                label,
                target,
            });
        }
        text.push_str(&stored[done..]);
        drawn.text = Cow::Owned(text);
        drawn
    }

    /// The place in the stored text of the character drawn at `at`.
    #[must_use]
    pub fn stored(&self, at: usize) -> usize {
        match self.links.iter().rfind(|link| link.drawn.start <= at) {
            None => at,
            Some(link) if at < link.drawn.end => {
                let start = link.label.as_ref().unwrap_or(&link.stored).start;
                start + (at - link.drawn.start)
            }
            Some(link) => link.stored.end + (at - link.drawn.end),
        }
    }

    /// The part `row` of the text, with what its block and file references
    /// show. One that has no target stays as written. In a narrow box a
    /// reference can be on two rows: each has its part of what is shown.
    #[must_use]
    pub fn row(&self, row: Range<usize>, targets: &Targets) -> Shown {
        let mut shown = Shown::as_stored("");
        let mut done = row.start;
        for link in &self.links {
            let whole = &link.drawn;
            let part = whole.start.max(row.start)..whole.end.min(row.end);
            if part.is_empty() {
                continue;
            }
            shown.text.push_str(&self.text[done..part.start]);
            done = part.end;
            let start = shown.text.len();
            let target = link.target.map(|id| targets.get(&id));
            if let (Some(Some(target)), None) = (target, &link.label) {
                // A reference has one column for each byte.
                let label = label(target, whole.len());
                let columns = part.start - whole.start..part.end - whole.start;
                shown.text.push_str(&columns_of(&label, columns));
            } else {
                shown.text.push_str(&self.text[part]);
            }
            let found = target.is_none_or(|target| target.is_some());
            shown.parts.push((start..shown.text.len(), found));
        }
        shown.text.push_str(&self.text[done..row.end]);
        shown
    }
}

/// One row of a block as it is on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub text: String,
    /// The parts that are references or links with their own text, and
    /// whether each has a target.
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

    /// Whether the character at `at` is part of such a link, and if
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
            let row = |row: Range<usize>| Drawn::new(&text).row(row, &targets);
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
        let shown = Drawn::new(&text).row(0..text.len(), &targets);
        assert_eq!(shown.text, format!("(({B}))(({B}))"));
        assert_eq!(
            (shown.reference(39), shown.reference(40)),
            (Some(false), Some(true))
        );
    }

    #[test]
    fn a_link_with_its_own_text_is_drawn_as_that() {
        let stored = format!("é [my é]((P)) (({A})) [b](({B})) z");
        let drawn = Drawn::new(&stored);
        assert_eq!(drawn.text, format!("é my é (({A})) b z"));
        // Every character drawn is that character in the stored text.
        for (at, c) in drawn.text.char_indices() {
            assert!(stored[drawn.stored(at)..].starts_with(c), "{at}");
        }
        assert_eq!(drawn.stored(drawn.text.len()), stored.len());
        let place = |text: &str| drawn.stored(drawn.text.find(text).unwrap());
        assert_eq!(link_at(&stored, place("my")), Some(Link::Page("P".into())));
        assert_eq!(link_at(&stored, place("b z")), Some(Link::Block(id(B))));

        let row = drawn.row(0..drawn.text.len(), &Targets::new());
        let found = |text: &str| row.reference(row.text.find(text).unwrap());
        assert_eq!(
            [found("my"), found("(("), found("b z"), found(" z")],
            [Some(true), Some(false), Some(false), None]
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
