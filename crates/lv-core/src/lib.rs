//! Domain logic: blocks, references, block diff. Pure — no I/O.

mod block;
mod diff;
mod refs;

pub use block::{Block, parse, render};
pub use diff::match_blocks;
pub use refs::{
    LinkForm, RefSpan, TypedLink, extract_refs, is_journal_name, is_valid_name, journal_date,
    map_refs, ref_spans, rewrite_refs, tag_text, typed_link,
};
