//! stratadoc keeps per-directory context files for coding agents in step with
//! the code they describe. See README.md for an overview and docs/design.md for
//! the full design.

pub mod check;
pub mod cli;
pub mod config;
pub mod deps;
pub mod doc;
pub mod finding;
pub mod gate;
pub mod hook;
pub mod init;
pub mod layer;
pub mod lock;
pub mod resolve;
pub mod surface;
pub mod sync;
