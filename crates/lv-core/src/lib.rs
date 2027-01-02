//! Domain logic: blocks and references. Pure — no I/O.

mod block;
mod refs;
mod task;

pub use block::{Block, parse, render, stored_form};
pub use refs::{
    BlockRef, FileRef, LinkForm, RefSpan, TypedLink, block_ref_text, block_refs, extract_refs,
    file_ref_text, file_refs, is_journal_name, is_under, is_valid_name, journal_date, map_refs,
    moved, name_key, page_target_text, parent, ref_spans, rewrite_refs, tag_text, tree, typed_link,
    web_links, with_label,
};
pub use task::{STATES, next_state, state_index, state_of};
pub use uuid::Uuid;
