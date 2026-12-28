//! Kryzz Evolution. Only bounded, typed checker operations may evaluate a task.
#![forbid(unsafe_code)]
mod boundary;
mod chat;
pub mod codex;
pub mod direct;
mod project;
pub use boundary::*;
pub use project::*;
pub mod apps;
pub mod cards;
pub mod companion;
pub mod container;
pub mod desktop;
pub mod engine;
pub mod evaluator;
pub mod exchange;
pub mod flow;
pub mod gate;
pub mod learning;
pub mod library;
pub mod providers;
pub mod references;
mod snapshot;
pub mod suite;
pub mod work;
pub mod workspace;
