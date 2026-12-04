//! End-to-end tests of the real server binary (`src/main.rs`).
//!
//! These start the compiled program as a child process, talk to it over a
//! real TCP connection and stop it with a signal, like Docker would.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Path of the compiled server, provided by Cargo for integration tests.
const SERVER: &str = env!("CARGO_BIN_EXE_events-api");

/// Ask the OS for a port nobody is using, then release it for the server.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Keep trying to connect until the server accepts, or give up after 10 s.
fn connect_when_ready(port: u16, server: &mut Child) -> TcpStream {
    let started = Instant::now();
    loop {
        if let Ok(stream) = TcpStream::connect(("127.0.0.1", port)) {
            return stream;
        }
        if let Some(status) = server.try_wait().unwrap() {
            panic!("server exited early with {status}");
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "server did not start"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(unix)]
#[test]
fn server_answers_health_and_stops_on_sigterm() {
    let port = free_port();
    let mut server = Command::new(SERVER)
        .env("HOST", "127.0.0.1")
        .env("PORT", port.to_string())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();

    // A minimal hand-written HTTP/1.1 request; `Connection: close` makes the
    // server close the socket after answering, so `read_to_string` finishes.
    let mut stream = connect_when_ready(port, &mut server);
    stream
        .write_all(b"GET /v1/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.contains(r#""status":"ok""#), "{response}");

    // Graceful shutdown: SIGTERM must make the server exit cleanly (code 0).
    let killed = Command::new("kill")
        .args(["-TERM", &server.id().to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    let status = server.wait().unwrap();
    assert!(status.success(), "server exited with {status}");
}

#[test]
fn bad_config_exits_with_a_clear_message() {
    let output = Command::new(SERVER).env("PORT", "eighty").output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("configuration error: PORT must be a number from 0 to 65535, got 'eighty'"),
        "{stderr}"
    );
}
