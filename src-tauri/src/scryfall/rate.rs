//! The Scryfall rate: 50–100 ms between requests to `api.scryfall.com` (~10 per second). A single
//! limiter for the whole app.

use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::Instant;

pub struct RateLimiter {
    last: Mutex<Option<Instant>>,
    spacing: Duration,
}

impl RateLimiter {
    pub fn new(spacing: Duration) -> RateLimiter {
        RateLimiter {
            last: Mutex::new(None),
            spacing,
        }
    }

    /// Waits as long as needed to respect the spacing from the previous one.
    pub async fn wait_turn(&self) {
        let mut last = self.last.lock().await;
        if let Some(t) = *last {
            let ready = t + self.spacing;
            let now = Instant::now();
            if ready > now {
                tokio::time::sleep(ready - now).await;
            }
        }
        *last = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn twenty_turns_take_at_least_nineteen_spacings() {
        let l = RateLimiter::new(Duration::from_millis(100));
        let start = Instant::now();
        for _ in 0..20 {
            l.wait_turn().await;
        }
        assert!(start.elapsed() >= Duration::from_millis(1900));
    }
}
