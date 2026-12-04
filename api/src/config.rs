//! Service configuration, read from environment variables.
//!
//! | Variable | Default   | Meaning                         |
//! |----------|-----------|---------------------------------|
//! | `HOST`   | `0.0.0.0` | IP address to listen on         |
//! | `PORT`   | `8080`    | TCP port to listen on           |
//! | `REQUEST_TIMEOUT_SECS` | `60` | Longest a check may run before it is stopped |
//! | `CORS_ALLOWED_ORIGINS` | none | Comma-separated origins allowed to call the API from a browser, or `*` |
//! | `RATE_LIMIT_PER_MINUTE` | `30` | `POST /v1/check` requests allowed per client IP per minute |
//! | `RPC_ALLOWLIST` | public testnet + mainnet RPCs (see [`DEFAULT_RPC_ALLOWLIST`]) | Comma-separated hosts `rpc_url` may point at |
//!
//! `0.0.0.0` means "every network interface", which is what a container
//! needs. Use `127.0.0.1` to accept local connections only.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

const DEFAULT_HOST: &str = "0.0.0.0";
const DEFAULT_PORT: &str = "8080";
const DEFAULT_REQUEST_TIMEOUT_SECS: &str = "60";
const DEFAULT_RATE_LIMIT_PER_MINUTE: &str = "30";

/// Hosts of the publicly accessible Stellar RPC endpoints listed in the
/// Stellar docs (developers.stellar.org, "RPC Providers"), testnet first.
pub const DEFAULT_RPC_ALLOWLIST: &[&str] = &[
    "soroban-testnet.stellar.org",
    "soroban-rpc.testnet.stellar.gateway.fm",
    "stellar-soroban-testnet-public.nodies.app",
    "soroban-rpc.mainnet.stellar.gateway.fm",
    "mainnet.sorobanrpc.com",
    "stellar-soroban-public.nodies.app",
    "rpc.lightsail.network",
];

/// Everything the server needs to start.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Address and port the HTTP server listens on.
    pub bind_addr: SocketAddr,
    /// Hosts that `rpc_url` in a check request may point at.
    pub rpc_allowlist: Vec<String>,
    /// How long one check may take before the client gets a 504.
    pub request_timeout: Duration,
    /// Browser origins allowed to call the API (e.g. the web app). Empty
    /// means no CORS headers: only same-origin pages and non-browser
    /// clients can use the API. `["*"]` allows every origin.
    pub cors_allowed_origins: Vec<String>,
    /// `POST /v1/check` requests each client IP may make per minute.
    pub rate_limit_per_minute: u32,
}

impl Config {
    /// Read the configuration from the real process environment.
    pub fn from_env() -> Result<Config, String> {
        Config::from_lookup(|name| std::env::var(name).ok())
    }

    /// Build the configuration from any "look up a variable" function.
    ///
    /// The server passes the real environment; tests pass a small closure,
    /// so they never have to change global environment variables.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Config, String> {
        let host_text = lookup("HOST").unwrap_or_else(|| DEFAULT_HOST.to_string());
        let port_text = lookup("PORT").unwrap_or_else(|| DEFAULT_PORT.to_string());

        let host: IpAddr = host_text
            .parse()
            .map_err(|_| format!("HOST must be an IP address, got '{host_text}'"))?;
        let port: u16 = port_text
            .parse()
            .map_err(|_| format!("PORT must be a number from 0 to 65535, got '{port_text}'"))?;

        let rpc_allowlist = match lookup("RPC_ALLOWLIST") {
            Some(text) => split_list(&text),
            None => DEFAULT_RPC_ALLOWLIST
                .iter()
                .map(|h| h.to_string())
                .collect(),
        };
        if rpc_allowlist.is_empty() {
            return Err("RPC_ALLOWLIST is set but lists no hosts".to_string());
        }

        let timeout_text = lookup("REQUEST_TIMEOUT_SECS")
            .unwrap_or_else(|| DEFAULT_REQUEST_TIMEOUT_SECS.to_string());
        let timeout_secs: u64 = match timeout_text.parse() {
            Ok(secs) if secs > 0 => secs,
            _ => {
                return Err(format!(
                    "REQUEST_TIMEOUT_SECS must be a whole number of seconds above 0, got '{timeout_text}'"
                ))
            }
        };

        let rate_text = lookup("RATE_LIMIT_PER_MINUTE")
            .unwrap_or_else(|| DEFAULT_RATE_LIMIT_PER_MINUTE.to_string());
        let rate_limit_per_minute: u32 = match rate_text.parse() {
            Ok(rate) if rate > 0 => rate,
            _ => {
                return Err(format!(
                    "RATE_LIMIT_PER_MINUTE must be a whole number above 0, got '{rate_text}'"
                ))
            }
        };

        Ok(Config {
            bind_addr: SocketAddr::new(host, port),
            rpc_allowlist,
            request_timeout: Duration::from_secs(timeout_secs),
            cors_allowed_origins: lookup("CORS_ALLOWED_ORIGINS")
                .map(|text| split_list(&text))
                .unwrap_or_default(),
            rate_limit_per_minute,
        })
    }
}

/// Split "a, b,,c" into ["a", "b", "c"]: trims spaces, drops empty items.
fn split_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lookup function that knows only the given (name, value) pairs.
    fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        }
    }

    #[test]
    fn defaults_listen_on_all_interfaces_port_8080() {
        let config = Config::from_lookup(vars(&[])).unwrap();
        assert_eq!(config.bind_addr, "0.0.0.0:8080".parse().unwrap());
    }

    #[test]
    fn host_and_port_can_be_set() {
        let config = Config::from_lookup(vars(&[("HOST", "127.0.0.1"), ("PORT", "3000")])).unwrap();
        assert_eq!(config.bind_addr, "127.0.0.1:3000".parse().unwrap());
    }

    #[test]
    fn bad_port_is_a_clear_error() {
        let error = Config::from_lookup(vars(&[("PORT", "eighty")])).unwrap_err();
        assert_eq!(error, "PORT must be a number from 0 to 65535, got 'eighty'");
        assert!(Config::from_lookup(vars(&[("PORT", "70000")])).is_err());
    }

    #[test]
    fn bad_host_is_a_clear_error() {
        let error = Config::from_lookup(vars(&[("HOST", "localhost")])).unwrap_err();
        assert_eq!(error, "HOST must be an IP address, got 'localhost'");
    }

    #[test]
    fn default_allowlist_has_testnet_and_mainnet() {
        let config = Config::from_lookup(vars(&[])).unwrap();
        assert!(config
            .rpc_allowlist
            .contains(&"soroban-testnet.stellar.org".to_string()));
        assert!(config
            .rpc_allowlist
            .contains(&"mainnet.sorobanrpc.com".to_string()));
    }

    #[test]
    fn allowlist_can_be_replaced() {
        let config = Config::from_lookup(vars(&[(
            "RPC_ALLOWLIST",
            " rpc.example.org , localhost:8000,",
        )]))
        .unwrap();
        assert_eq!(
            config.rpc_allowlist,
            vec!["rpc.example.org", "localhost:8000"]
        );
    }

    #[test]
    fn empty_allowlist_is_an_error() {
        let error = Config::from_lookup(vars(&[("RPC_ALLOWLIST", " , ")])).unwrap_err();
        assert_eq!(error, "RPC_ALLOWLIST is set but lists no hosts");
    }

    #[test]
    fn timeout_defaults_to_60_seconds_and_can_be_set() {
        assert_eq!(
            Config::from_lookup(vars(&[])).unwrap().request_timeout,
            Duration::from_secs(60)
        );
        let config = Config::from_lookup(vars(&[("REQUEST_TIMEOUT_SECS", "15")])).unwrap();
        assert_eq!(config.request_timeout, Duration::from_secs(15));
    }

    #[test]
    fn zero_or_bad_timeout_is_an_error() {
        assert!(Config::from_lookup(vars(&[("REQUEST_TIMEOUT_SECS", "0")])).is_err());
        assert!(Config::from_lookup(vars(&[("REQUEST_TIMEOUT_SECS", "soon")])).is_err());
    }

    #[test]
    fn cors_is_off_by_default_and_reads_a_list() {
        assert!(Config::from_lookup(vars(&[]))
            .unwrap()
            .cors_allowed_origins
            .is_empty());
        let config = Config::from_lookup(vars(&[(
            "CORS_ALLOWED_ORIGINS",
            "https://events-web.example, http://localhost:5173",
        )]))
        .unwrap();
        assert_eq!(
            config.cors_allowed_origins,
            vec!["https://events-web.example", "http://localhost:5173"]
        );
    }

    #[test]
    fn rate_limit_defaults_to_30_and_rejects_zero() {
        assert_eq!(
            Config::from_lookup(vars(&[]))
                .unwrap()
                .rate_limit_per_minute,
            30
        );
        let config = Config::from_lookup(vars(&[("RATE_LIMIT_PER_MINUTE", "5")])).unwrap();
        assert_eq!(config.rate_limit_per_minute, 5);
        assert!(Config::from_lookup(vars(&[("RATE_LIMIT_PER_MINUTE", "0")])).is_err());
    }
}
