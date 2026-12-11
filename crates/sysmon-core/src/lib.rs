//! The system monitor's domain, free of any UI: Samples and where they come
//! from, the History Window, Alert Rules, settings and number formats.
//! Vocabulary: `GLOSSARY.md` at the repository's root.

pub mod alerts;
pub mod autostart;
pub mod history;
pub mod interfaces;
pub mod sample;
pub mod settings;
pub mod source;
pub mod units;

pub use source::{KillError, kill_process};
