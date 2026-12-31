//! **How often a table job tells the screen how it goes.** With the images already made, a deck
//! is prepared in milliseconds: one notice per card were 400 in a row for four players, and the
//! screen spent seconds painting them, with everything that moves (the roulette) standing still.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The least between two notices.
const EVERY: Duration = Duration::from_millis(100);

pub struct Pace {
    start: Instant,
    /// When the last one was sent, in ms since `start`.
    last_ms: AtomicU64,
}

impl Pace {
    pub fn starting_now() -> Self {
        Pace {
            start: Instant::now(),
            last_ms: AtomicU64::new(0),
        }
    }

    /// Whether to tell this one: the last one always, the others at most every `EVERY`. Several
    /// threads may ask at once; only one of them gets the turn.
    pub fn is_due(&self, done: u32, total: u32) -> bool {
        self.is_due_at(self.start.elapsed().as_millis() as u64, done, total)
    }

    fn is_due_at(&self, now_ms: u64, done: u32, total: u32) -> bool {
        if done >= total {
            return true;
        }
        let last = self.last_ms.load(Ordering::Relaxed);
        now_ms.saturating_sub(last) >= EVERY.as_millis() as u64
            && self
                .last_ms
                .compare_exchange(last, now_ms, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deck_already_prepared_tells_only_the_end() {
        let p = Pace::starting_now();
        let told = (1..=100).filter(|n| p.is_due_at(5, *n, 100)).count();
        assert_eq!(told, 1);
    }

    #[test]
    fn a_slow_one_tells_ten_times_a_second() {
        let p = Pace::starting_now();
        // 100 cards, one every 20 ms: 2 s.
        let told = (1..=100u32)
            .filter(|n| p.is_due_at(u64::from(*n) * 20, *n, 100))
            .count();
        assert_eq!(told, 20);
    }
}
