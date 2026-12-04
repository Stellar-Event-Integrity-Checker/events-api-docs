//! `events-api`: an HTTP service around the `events-core` library.
//!
//! The binary (`main.rs`) only reads configuration and starts the server.
//! Everything testable lives here, so tests can build the same router the
//! server uses and send requests to it without opening a network port.
//!
//! Modules:
//! - [`error`]: the `{code, message}` JSON error returned by every endpoint.

pub mod error;

use axum::Router;

/// Build the application router with every route the service offers.
pub fn app() -> Router {
    Router::new()
}
