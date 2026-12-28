//! Offline Kryzz Evolution. Only bounded, typed checker operations may evaluate a task.
#![forbid(unsafe_code)]
mod boundary;
mod project;
pub use boundary::*;
pub use project::*;
pub mod apps;
pub mod cards;
pub mod engine;
pub mod evaluator;
pub mod gate;
pub mod learning;
pub mod providers;
pub mod references;
mod snapshot;
pub mod suite;
pub mod work;
