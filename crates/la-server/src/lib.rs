//! Localhost-only HTTP/RPC server exposing `la-engine` to the web frontend.

pub use la_engine;
pub use la_model;

/// Default localhost bind address for the local development and preview server.
pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:4177";

/// Placeholder crate marker for Wave 1A workspace scaffolding.
pub const CRATE_NAME: &str = "la-server";
