//! ai-usagebar library — shared core for the Waybar widget and TUI binaries.
//!
//! The crate is organized by concern, not by binary:
//! - low-level primitives (`cache`, `countdown`, `pacing`, `pango`, `theme`)
//! - the vendor abstraction (`vendor`, `vendors::*`, `usage`)
//! - bin-specific composition (`widget`, `tui`) which lives next to its binary
//!
//! The binaries (`ai-usagebar`, `ai-usagebar-tui`, and on Windows/macOS
//! `ai-usagebar-tray`) are thin: they parse CLI args, instantiate vendors,
//! and hand off to a renderer in this crate.

pub mod account;
pub mod active;
pub mod anthropic;
pub mod anthropic_api;
pub mod antigravity;
pub mod balance;
pub mod bf16;
pub mod cache;
pub mod catalog;
pub mod claude_desktop;
pub mod cline;
pub mod commandcode;
pub mod config;
pub mod context;
pub mod copilot;
pub mod countdown;
pub mod cursor;
pub mod custom;
pub mod deepinfra;
pub mod deeprelay;
pub mod deepseek;
pub mod detect;
pub mod devin;
pub mod display;
pub mod droid;
pub mod error;
pub mod explabs;
pub mod fireworks;
pub mod format;
pub mod grok;
pub mod grokbot;
/// Source-scanning helpers for structural guard tests. Test-only.
#[cfg(test)]
pub(crate) mod guard;
mod history;
pub mod incident;
pub mod jwt;
pub mod keychain;
pub mod kilo;
pub mod kimi;
pub mod kiro;
pub mod lyceum;
pub mod martllm;
pub mod mcp;
pub(crate) mod mcp_csv;
pub mod minimax;
pub mod mistral;
pub mod modelstudio;
pub mod moonshot;
pub mod muse;
pub mod nodecode;
pub mod notify;
pub mod nous;
pub mod novita;
pub mod ollama;
pub mod openai;
pub mod opencode_go;
pub mod openkodo;
pub mod openrouter;
pub mod orcarouter;
pub mod outcome;
pub mod pacing;
pub mod pango;
pub mod process;
pub mod report;
pub mod safe_storage;
pub mod serde_helpers;
pub mod supergrok;
pub mod synthetic;
#[cfg(all(test, unix))]
pub(crate) mod test_support;
pub mod theme;
pub mod tooltip;
pub mod tray;
pub mod tui;
pub mod update;
pub mod usage;
pub mod vendor;
pub mod venice;
pub mod waybar;
pub mod widget;
pub mod zai;

pub use error::{AppError, Result};

pub mod recommendation;
