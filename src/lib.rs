//! Terminal UI for lastref, a read-only Btrfs snapshot space explorer.
//!
//! The library exposes pure application state, index loading helpers, format
//! and view-model logic, and Ratatui rendering so screens can be tested
//! without a real terminal.

pub mod app;
pub mod format;
pub mod model_view;
pub mod source;
pub mod views;
