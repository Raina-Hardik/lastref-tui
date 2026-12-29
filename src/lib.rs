//! Terminal UI for lastref, a read-only Btrfs snapshot space explorer.
//!
//! The library exposes pure application state, index loading helpers, and
//! Ratatui rendering so the screens can be tested without a real terminal.

pub mod app;
pub mod source;
pub mod views;
