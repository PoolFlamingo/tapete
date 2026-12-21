//! **The queue of combos to ask for.** One question at a time, the decks on screen first and the
//! library's afterwards; `combos://updated` says when something arrived (or could not be got), and
//! whoever is showing a bracket counts again with what is saved.
//!
//! A deck that could not be asked for is left alone for a while: counting again queues what is
//! missing, and without that it would go round for ever without a network.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;
use ts_rs::TS;

use super::client::{CombosClient, Source};
use super::Question;
use crate::error::{AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::combos::{self, Saved};

/// Between two questions: to our server (which admits thirty a minute) and to Commander Spellbook.
const PAUSE: Duration = Duration::from_millis(2100);
const PAUSE_SPELLBOOK: Duration = Duration::from_secs(3);
/// A deck that could not be asked for is not queued again by itself before this.
const LEAVE_ALONE: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CombosUpdated {
    /// Decks still queued.
    pub pending: u32,
    /// The last one could not be got.
    pub failed: bool,
}

#[derive(Debug, Clone)]
struct Entry {
    fingerprint: String,
    question: Question,
    /// The decks whose details have to be counted again.
    decks: HashSet<String>,
    in_background: bool,
}

#[derive(Default)]
struct Inner {
    waiting: VecDeque<Entry>,
    /// Waiting or being asked right now.
    queued: HashSet<String>,
    /// When it failed and whether it was in the background, where only our server is asked: that
    /// does not stop a screen, which may also ask Commander Spellbook.
    failed: HashMap<String, (Instant, bool)>,
    /// Being asked in the background while a screen has asked for it too.
    also_for_screen: HashSet<String>,
}

#[derive(Default)]
pub struct ComboQueue {
    inner: Mutex<Inner>,
    wake: Notify,
    started: AtomicBool,
    client: OnceLock<CombosClient>,
}

impl ComboQueue {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // A panic while holding it leaves nothing half done: the data is still valid.
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Queues a question. One already there is not repeated (but goes first if now it is for the
    /// screen); one that failed a moment ago, only if the person asks (`by_hand`).
    pub fn enqueue(
        &self,
        fingerprint: &str,
        question: Question,
        deck: Option<&str>,
        in_background: bool,
        by_hand: bool,
    ) {
        {
            let mut q = self.lock();
            if by_hand {
                q.failed.remove(fingerprint);
            }
            if q.failed.get(fingerprint).is_some_and(|(t, only_ours)| {
                t.elapsed() < LEAVE_ALONE && (in_background || !only_ours)
            }) {
                return;
            }
            let found = q.waiting.iter().position(|e| e.fingerprint == fingerprint);
            let mut entry = match found.and_then(|i| q.waiting.remove(i)) {
                Some(e) => e,
                // Being asked right now.
                None if q.queued.contains(fingerprint) => {
                    if !in_background {
                        q.also_for_screen.insert(fingerprint.to_string());
                    }
                    return;
                }
                None => Entry {
                    fingerprint: fingerprint.to_string(),
                    question,
                    decks: HashSet::new(),
                    in_background,
                },
            };
            entry.decks.extend(deck.map(str::to_string));
            entry.in_background &= in_background;
            q.queued.insert(fingerprint.to_string());
            if entry.in_background {
                q.waiting.push_back(entry);
            } else {
                q.waiting.push_front(entry);
            }
        }
        self.wake.notify_one();
    }

    pub fn is_pending(&self, fingerprint: &str) -> bool {
        self.lock().queued.contains(fingerprint)
    }

    pub fn len(&self) -> usize {
        self.lock().queued.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn next(&self) -> Option<Entry> {
        self.lock().waiting.pop_front()
    }

    fn done(&self, e: &Entry, failed: bool) {
        let mut q = self.lock();
        let for_screen = q.also_for_screen.remove(&e.fingerprint);
        if failed && e.in_background && for_screen {
            // It stays queued: now for the screen, which has one more place to ask.
            q.waiting.push_front(Entry {
                in_background: false,
                ..e.clone()
            });
            return;
        }
        q.queued.remove(&e.fingerprint);
        if failed {
            q.failed
                .insert(e.fingerprint.clone(), (Instant::now(), e.in_background));
        } else {
            q.failed.remove(&e.fingerprint);
        }
    }

    fn put_back(&self, e: Entry) {
        self.lock().waiting.push_front(e);
    }

    /// Nothing else waits (looking for combos was turned off).
    pub fn clear(&self) {
        let mut q = self.lock();
        q.waiting.clear();
        q.queued.clear();
        q.failed.clear();
        q.also_for_screen.clear();
    }

    fn client(&self) -> AppResult<&CombosClient> {
        if let Some(c) = self.client.get() {
            return Ok(c);
        }
        let c = CombosClient::create()?;
        Ok(self.client.get_or_init(|| c))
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
        let queue = &state.combos;
        let Some(entry) = queue.next() else {
            queue.wake.notified().await;
            continue;
        };
        let answer = match queue.client() {
            Ok(c) => c.ask(&entry.question, entry.in_background).await,
            Err(e) => Err(e),
        };
        let (failed, pause) = match answer {
            Ok(a) => {
                let saved = Saved {
                    combos: a.combos,
                    as_of: a.as_of,
                    fetched_at: crate::store::now_ms(),
                };
                let failed = match combos::save(&state.db, &entry.fingerprint, &saved) {
                    Ok(()) => false,
                    Err(e) => {
                        tracing::warn!(code = ?e.code, "combos not saved");
                        true
                    }
                };
                let pause = match a.source {
                    Source::Tapete => PAUSE,
                    Source::Spellbook => PAUSE_SPELLBOOK,
                };
                (failed, pause)
            }
            Err(e) if e.code == ErrorCode::RateLimited => {
                let wait = e
                    .params
                    .get("retryAfter")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(60);
                tracing::warn!(wait, "combos: too many questions, waiting");
                queue.put_back(entry);
                tokio::time::sleep(Duration::from_secs(wait)).await;
                continue;
            }
            Err(e) => {
                tracing::warn!(code = ?e.code, "combos not got");
                (true, PAUSE)
            }
        };
        queue.done(&entry, failed);
        if !failed {
            for d in &entry.decks {
                state.details.forget(d);
            }
        }
        let _ = app.emit(
            "combos://updated",
            CombosUpdated {
                pending: queue.len() as u32,
                failed,
            },
        );
        tokio::time::sleep(pause).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(q: &ComboQueue, id: &str, in_background: bool) {
        let question = Question {
            cards: vec![id.into()],
            commanders: Vec::new(),
        };
        q.enqueue(id, question, Some("deck"), in_background, false);
    }

    #[test]
    fn the_screen_first_and_never_twice() {
        let q = ComboQueue::default();
        add(&q, "a", true);
        add(&q, "b", true);
        add(&q, "b", false);
        add(&q, "a", true);
        assert_eq!(q.len(), 2);
        let first = q.next().unwrap();
        assert_eq!(
            (first.fingerprint.as_str(), first.in_background),
            ("b", false)
        );
        // While it is being asked, it is not queued again.
        add(&q, "b", false);
        assert_eq!(q.next().unwrap().fingerprint, "a");
        assert!(q.next().is_none());
        assert!(q.is_pending("b"));
        q.done(&first, false);
        assert!(!q.is_pending("b"));
    }

    #[test]
    fn what_fails_is_left_alone_until_asked_by_hand() {
        let q = ComboQueue::default();
        add(&q, "a", false);
        let e = q.next().unwrap();
        q.done(&e, true);
        add(&q, "a", false);
        assert!(q.is_empty());
        q.enqueue("a", e.question, None, false, true);
        assert_eq!(q.len(), 1);
        q.clear();
        assert!(q.is_empty() && q.next().is_none());
    }

    /// The library asks only our server: that it does not answer does not leave the statistics
    /// without Commander Spellbook.
    #[test]
    fn a_failure_in_the_background_does_not_stop_the_screen() {
        let q = ComboQueue::default();
        add(&q, "a", true);
        let e = q.next().unwrap();
        q.done(&e, true);
        add(&q, "a", true);
        assert!(q.is_empty(), "the library does not insist");
        add(&q, "a", false);
        assert!(!q.next().unwrap().in_background);

        // Also when the screen arrives while the library's question is under way.
        let q = ComboQueue::default();
        add(&q, "b", true);
        let e = q.next().unwrap();
        add(&q, "b", false);
        q.done(&e, true);
        assert!(q.is_pending("b"));
        let again = q.next().unwrap();
        assert!(!again.in_background && again.decks.contains("deck"));
        q.done(&again, true);
        assert!(!q.is_pending("b") && q.next().is_none());
    }
}
