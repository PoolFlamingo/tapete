//! **The queue of prices on another printing.** No screen asks Scryfall for them itself: the
//! statistics, the game list prices and the library put the cards they need here and one worker
//! asks for them in the background, one search (18 cards, one currency) at a time with a pause
//! in between, far from Scryfall's limit. It goes on when the dialog that asked closes; what it
//! saves is told with `prices://updated` and whoever is showing prices counts again (without a
//! network, from what is saved).
//!
//! - **Priority**: the currency on screen first (`high`), the other one and the library's warm-up
//!   afterwards (`low`). A card asked for again with more priority moves up.
//! - **Only what is missing**: a price already saved is queued again only by «Update prices».
//! - **Never twice**: a card already queued is not queued again.
//! - **429**: the client has already stopped asking (`client::COOLDOWN`); the worker puts the
//!   search back at the front and waits a little longer than that.
//! - **No network**: the queue is emptied (it is filled again the next time prices are shown).

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{watch, Notify};
use ts_rs::TS;

use super::price_basis::{self, Currency, Pick, PER_SEARCH};
use crate::error::ErrorCode;
use crate::state::AppState;

/// A card to price: which printing, in which currency, and its oracle id.
pub type Key = (Pick, Currency, String);

/// Between one search of the worker and the next: the searches of the screens (adding a card,
/// linking…) go through in between, and the worker alone stays at one per second at most.
const PAUSE: Duration = Duration::from_millis(1200);
/// After a 429: a little longer than the client's pause.
const AFTER_LIMIT: Duration = Duration::from_secs(65);

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PricesUpdated {
    /// Cards still queued.
    pub pending: u32,
}

#[derive(Default)]
struct Inner {
    high: VecDeque<Key>,
    low: VecDeque<Key>,
    queued: HashSet<Key>,
}

pub struct PriceQueue {
    inner: Mutex<Inner>,
    wake: Notify,
    /// Bumped each time something leaves the queue (whoever waits looks again).
    progress: watch::Sender<u64>,
    started: AtomicBool,
}

impl Default for PriceQueue {
    fn default() -> Self {
        PriceQueue {
            inner: Mutex::new(Inner::default()),
            wake: Notify::new(),
            progress: watch::channel(0).0,
            started: AtomicBool::new(false),
        }
    }
}

impl PriceQueue {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // A panic while holding it leaves nothing half done: the data is still valid.
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Queues these cards; with `high`, before the rest (and those already queued with less
    /// priority move up). How many were not queued before.
    pub fn enqueue(&self, keys: impl IntoIterator<Item = Key>, high: bool) -> usize {
        let mut new = 0;
        {
            let mut q = self.lock();
            for k in keys {
                if q.queued.contains(&k) {
                    if high {
                        if let Some(i) = q.low.iter().position(|x| *x == k) {
                            q.low.remove(i);
                            q.high.push_back(k);
                        }
                    }
                    continue;
                }
                q.queued.insert(k.clone());
                if high {
                    q.high.push_back(k);
                } else {
                    q.low.push_back(k);
                }
                new += 1;
            }
        }
        self.wake.notify_one();
        new
    }

    pub fn pending(&self) -> usize {
        self.lock().queued.len()
    }

    pub fn is_pending(&self, k: &Key) -> bool {
        self.lock().queued.contains(k)
    }

    /// The next search: the first card of the highest queue and, from the same queue, those with
    /// the same printing and currency, up to `PER_SEARCH`. They stay `queued` until `done`.
    fn next_batch(&self) -> Option<Vec<Key>> {
        let mut q = self.lock();
        let from_high = !q.high.is_empty();
        let list = if from_high { &mut q.high } else { &mut q.low };
        let first = list.pop_front()?;
        let mut batch = vec![first.clone()];
        let mut i = 0;
        while i < list.len() && batch.len() < PER_SEARCH {
            if list[i].0 == first.0 && list[i].1 == first.1 {
                if let Some(k) = list.remove(i) {
                    batch.push(k);
                }
            } else {
                i += 1;
            }
        }
        Some(batch)
    }

    /// These cards are done (saved, or given up).
    fn done(&self, batch: &[Key]) {
        {
            let mut q = self.lock();
            for k in batch {
                q.queued.remove(k);
            }
        }
        self.progress.send_modify(|n| *n += 1);
    }

    /// Back to the front, to be asked for again.
    fn put_back(&self, batch: Vec<Key>) {
        let mut q = self.lock();
        for k in batch.into_iter().rev() {
            q.high.push_front(k);
        }
    }

    /// Empties the queue (no network).
    fn clear(&self) {
        {
            let mut q = self.lock();
            q.high.clear();
            q.low.clear();
            q.queued.clear();
        }
        self.progress.send_modify(|n| *n += 1);
    }

    /// Waits until none of `keys` is queued, or `limit` passes.
    pub async fn wait_for(&self, keys: &[Key], limit: Duration) {
        let mut rx = self.progress.subscribe();
        let _ = tokio::time::timeout(limit, async {
            while keys.iter().any(|k| self.is_pending(k)) {
                if rx.changed().await.is_err() {
                    break;
                }
            }
        })
        .await;
    }

    /// Starts the worker (only the first time).
    pub fn start(&self, app: &AppHandle) {
        if self.started.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move { worker(app).await });
    }
}

async fn worker(app: AppHandle) {
    loop {
        let state = app.state::<AppState>();
        let queue = &state.prices;
        let Some(batch) = queue.next_batch() else {
            queue.wake.notified().await;
            continue;
        };
        let (pick, currency) = (batch[0].0, batch[0].1);
        let ids: Vec<&str> = batch.iter().map(|k| k.2.as_str()).collect();
        match price_basis::fetch_batch(state.scryfall.as_ref(), &ids, pick, currency).await {
            Ok(found) => {
                if let Err(e) = price_basis::save(&state.db, pick, currency, &found) {
                    tracing::warn!(code = ?e.code, "printing prices not saved");
                }
                queue.done(&batch);
            }
            Err(e) if e.code == ErrorCode::RateLimited => {
                tracing::warn!("printing prices: Scryfall's limit, waiting");
                queue.put_back(batch);
                tokio::time::sleep(AFTER_LIMIT).await;
                continue;
            }
            Err(e) => {
                tracing::warn!(code = ?e.code, "printing prices not refreshed");
                queue.done(&batch);
                queue.clear();
            }
        }
        let _ = app.emit(
            "prices://updated",
            PricesUpdated {
                pending: queue.pending() as u32,
            },
        );
        tokio::time::sleep(PAUSE).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(pick: Pick, currency: Currency, i: usize) -> Key {
        (pick, currency, format!("id{i}"))
    }

    #[test]
    fn the_screen_currency_first_and_never_twice() {
        let q = PriceQueue::default();
        let low: Vec<Key> = (0..3)
            .map(|i| key(Pick::Cheapest, Currency::Usd, i))
            .collect();
        assert_eq!(q.enqueue(low.clone(), false), 3);
        let high: Vec<Key> = (0..2)
            .map(|i| key(Pick::Cheapest, Currency::Eur, i))
            .collect();
        assert_eq!(q.enqueue(high.clone(), true), 2);
        // Again: nothing new.
        assert_eq!(q.enqueue(high.clone(), true), 0);
        assert_eq!(q.pending(), 5);
        assert_eq!(q.next_batch(), Some(high.clone()));
        q.done(&high);
        assert_eq!(q.next_batch(), Some(low.clone()));
        q.done(&low);
        assert_eq!(q.pending(), 0);
        assert_eq!(q.next_batch(), None);
    }

    #[test]
    fn a_search_is_one_printing_one_currency_and_at_most_18_cards() {
        let q = PriceQueue::default();
        let mut keys: Vec<Key> = (0..20)
            .map(|i| key(Pick::Cheapest, Currency::Eur, i))
            .collect();
        keys.insert(3, key(Pick::Highest, Currency::Eur, 99));
        q.enqueue(keys, false);
        let b = q.next_batch().unwrap();
        assert_eq!(b.len(), PER_SEARCH);
        assert!(b.iter().all(|k| k.0 == Pick::Cheapest));
        let b2 = q.next_batch().unwrap();
        assert_eq!(b2, vec![key(Pick::Highest, Currency::Eur, 99)]);
        assert_eq!(q.next_batch().unwrap().len(), 2);
    }

    #[test]
    fn asked_again_with_priority_it_moves_up() {
        let q = PriceQueue::default();
        q.enqueue((0..3).map(|i| key(Pick::Cheapest, Currency::Usd, i)), false);
        q.enqueue([key(Pick::Cheapest, Currency::Usd, 2)], true);
        assert_eq!(
            q.next_batch(),
            Some(vec![key(Pick::Cheapest, Currency::Usd, 2)])
        );
    }

    #[tokio::test]
    async fn waiting_ends_when_they_leave_the_queue() {
        let q = std::sync::Arc::new(PriceQueue::default());
        let k = key(Pick::Cheapest, Currency::Eur, 1);
        q.enqueue([k.clone()], true);
        let q2 = q.clone();
        let worker = tokio::spawn(async move {
            let b = q2.next_batch().unwrap();
            q2.done(&b);
        });
        q.wait_for(std::slice::from_ref(&k), Duration::from_secs(5))
            .await;
        worker.await.unwrap();
        assert!(!q.is_pending(&k));
        // A rate limit puts it back at the front, still queued.
        let limited = key(Pick::Cheapest, Currency::Usd, 3);
        q.enqueue([limited.clone()], false);
        let b = q.next_batch().unwrap();
        q.enqueue([key(Pick::Cheapest, Currency::Eur, 2)], true);
        q.put_back(b);
        assert!(q.is_pending(&limited));
        assert_eq!(q.next_batch(), Some(vec![limited]));
    }
}
