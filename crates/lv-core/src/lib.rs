//! Domain logic: blocks, references, block diff. Pure — no I/O.

mod block;
mod diff;
mod refs;
mod task;

pub use block::{Block, parse, render};
pub use diff::match_blocks;
pub use refs::{
    LinkForm, RefSpan, TypedLink, extract_refs, is_journal_name, is_under, is_valid_name,
    journal_date, map_refs, moved, name_key, parent, ref_spans, rewrite_refs, tag_text, tree,
    typed_link,
};
pub use task::{STATES, next_state, state_index, state_of};
