//! The `events-api` server binary: read config, start listening, serve.
//!
//! All routes live in the library (`lib.rs`); this file only wires the
//! process together, so there is very little here that can go wrong.

use std::net::SocketAddr;

use events_api::config::Config;
use events_api::{app, AppState};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    // Logs go to stdout. `RUST_LOG=debug` shows more; the default is `info`.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("configuration error: {message}");
            std::process::exit(1);
        }
    };

    let listener = match TcpListener::bind(config.bind_addr).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("cannot listen on {}: {error}", config.bind_addr);
            std::process::exit(1);
        }
    };
    tracing::info!("events-api listening on {}", config.bind_addr);

    // Serve until Ctrl-C or SIGTERM. In-flight requests are allowed to finish.
    let served = axum::serve(
        listener,
        // Connect info gives handlers the client's IP (for rate limiting).
        app(AppState::new(config)).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await;
    if let Err(error) = served {
        eprintln!("server error: {error}");
        std::process::exit(1);
    }
    tracing::info!("events-api stopped");
}

/// Wait until the process is asked to stop.
///
/// Ctrl-C sends SIGINT; Docker and most hosts send SIGTERM. We listen for
/// both so `docker stop` shuts the server down cleanly instead of killing it
/// after a timeout.
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("cannot listen for Ctrl-C");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("cannot listen for SIGTERM")
            .recv()
            .await;
    };
    // Windows has no SIGTERM: only Ctrl-C stops the server there.
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
