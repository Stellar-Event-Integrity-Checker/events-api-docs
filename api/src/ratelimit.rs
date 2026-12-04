//! A small per-IP rate limiter ("fixed window").
//!
//! Each client IP may make `limit` requests per `window` (e.g. 30 per
//! minute). The first request starts the window; when it ends, the count
//! starts again from zero. Simple, predictable, and enough to stop one client
//! from making this service hammer an RPC provider.
//!
//! Counts live in memory, so they reset on restart and are per instance.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Above this many tracked IPs, expired entries are cleaned up.
const CLEANUP_THRESHOLD: usize = 10_000;

/// Counts requests per IP address.
#[derive(Debug)]
pub struct RateLimiter {
    limit: u32,
    window: Duration,
    /// For each IP: when its current window started, and requests so far.
    windows: Mutex<HashMap<IpAddr, (Instant, u32)>>,
}

impl RateLimiter {
    /// Allow `limit` requests per `window` for each IP.
    pub fn new(limit: u32, window: Duration) -> Self {
        RateLimiter {
            limit,
            window,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Record a request from `ip` made at `now`.
    ///
    /// Returns `Ok(())` if it is allowed, or `Err(wait)` with how long the
    /// client must wait before its window resets. `now` is a parameter so
    /// tests can control time.
    pub fn check(&self, ip: IpAddr, now: Instant) -> Result<(), Duration> {
        // A poisoned lock only means another thread panicked mid-update;
        // the counts are still usable.
        let mut windows = self.windows.lock().unwrap_or_else(|e| e.into_inner());

        if windows.len() > CLEANUP_THRESHOLD {
            let window = self.window;
            windows.retain(|_, (started, _)| now.duration_since(*started) < window);
        }

        let entry = windows.entry(ip).or_insert((now, 0));
        let elapsed = now.duration_since(entry.0);
        if elapsed >= self.window {
            // The old window is over: start a new one.
            *entry = (now, 0);
        }
        if entry.1 >= self.limit {
            return Err(self.window - now.duration_since(entry.0));
        }
        entry.1 += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn allows_up_to_the_limit_then_refuses() {
        let limiter = RateLimiter::new(3, MINUTE);
        let start = Instant::now();
        for _ in 0..3 {
            assert_eq!(limiter.check(ip("1.2.3.4"), start), Ok(()));
        }
        let ten_seconds_later = start + Duration::from_secs(10);
        assert_eq!(
            limiter.check(ip("1.2.3.4"), ten_seconds_later),
            Err(Duration::from_secs(50))
        );
    }

    #[test]
    fn each_ip_has_its_own_count() {
        let limiter = RateLimiter::new(1, MINUTE);
        let now = Instant::now();
        assert_eq!(limiter.check(ip("1.2.3.4"), now), Ok(()));
        assert_eq!(limiter.check(ip("5.6.7.8"), now), Ok(()));
        assert!(limiter.check(ip("1.2.3.4"), now).is_err());
    }

    #[test]
    fn count_resets_when_the_window_ends() {
        let limiter = RateLimiter::new(1, MINUTE);
        let start = Instant::now();
        assert_eq!(limiter.check(ip("::1"), start), Ok(()));
        assert!(limiter
            .check(ip("::1"), start + Duration::from_secs(59))
            .is_err());
        assert_eq!(limiter.check(ip("::1"), start + MINUTE), Ok(()));
    }

    #[test]
    fn expired_entries_are_cleaned_up_when_many_ips_are_tracked() {
        let limiter = RateLimiter::new(1, MINUTE);
        let start = Instant::now();
        for n in 0..=CLEANUP_THRESHOLD as u32 {
            limiter.check(IpAddr::from(n.to_be_bytes()), start).unwrap();
        }
        // Two minutes later every old window has expired.
        limiter.check(ip("9.9.9.9"), start + 2 * MINUTE).unwrap();
        assert_eq!(limiter.windows.lock().unwrap().len(), 1);
    }
}
