//! Readers for other apps' exports. Pure: text in, pages out. No I/O.
//!
//! Every reader gives the same [`Imported`] shape, which `lv-store` writes
//! into a new graph. One module per format.

mod dates;
pub mod logseq;

use std::fmt;

use lv_core::Block;

/// An export, ready to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// In file order, one per name.
    pub pages: Vec<ImportedPage>,
    /// Pages that had no name and were left out.
    pub skipped: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedPage {
    /// A valid page name; `YYYY-MM-DD` for journals.
    pub name: String,
    /// Exactly what the editor would store for this page's text.
    pub blocks: Vec<Block>,
}

/// Why a file can't be imported. The text is shown to the user as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    NotEdn(lv_edn::Error),
    DbGraph,
    NotLogseq,
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NotEdn(error) => write!(f, "Not EDN: {error}"),
            Self::DbGraph => f.write_str(
                "This is a Logseq DB-graph export. Only file-graph exports can be imported for now.",
            ),
            Self::NotLogseq => f.write_str("Not a Logseq EDN export"),
        }
    }
}

impl std::error::Error for ImportError {}
