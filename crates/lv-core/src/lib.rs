//! Domain logic: blocks, references, block diff. Pure — no I/O.

mod block;
mod diff;
mod refs;

pub use block::{Block, parse, render};
pub use diff::match_blocks;
pub use refs::{
    RefSpan, extract_refs, is_journal_name, is_valid_name, map_refs, ref_spans, rewrite_refs,
    tag_text,
};
