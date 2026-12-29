//! The log-vault terminal app.
//!
//! - [`app`]: all UI state. `App::update(event)` changes it and returns
//!   [`desktop::Work`]. No terminal and no I/O in there.
//! - [`desktop`]: does that work, on a worker thread. The browser, the
//!   clipboard and the config file itself, the rest with [`backend`].
//! - [`backend`]: runs effects against the database.
//! - [`bar`]: the bottom bar and the message box: what they say, and where.
//! - [`ui`]: draws the state.

pub mod app;
pub mod backend;
pub mod bar;
pub mod config;
pub mod desktop;
pub mod editor;
pub mod files;
pub mod history;
pub mod input;
pub mod links;
pub mod options;
pub mod outline;
pub mod search;
pub mod suggest;
pub mod ui;
