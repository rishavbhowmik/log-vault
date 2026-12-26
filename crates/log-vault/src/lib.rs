//! The log-vault terminal app.
//!
//! - [`app`]: all UI state. `App::update(event)` changes it and returns
//!   [`backend::Effect`]s. No terminal and no I/O in there.
//! - [`backend`]: runs effects against the database, on a worker thread.
//! - [`bar`]: the bottom bar and the message box: what they say, and where.
//! - [`ui`]: draws the state.

pub mod app;
pub mod backend;
pub mod bar;
pub mod config;
pub mod editor;
pub mod history;
pub mod input;
pub mod links;
pub mod options;
pub mod outline;
pub mod search;
pub mod suggest;
pub mod ui;
