//! **Long jobs** (resolving a list, exporting a PDF): each one has an id and a cancel flag. The
//! frontend follows them through events.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Jobs {
    next: AtomicU32,
    flags: Mutex<HashMap<u32, Arc<AtomicBool>>>,
}

impl Jobs {
    /// Registers a job and returns its id and its cancel flag.
    pub fn register(&self) -> (u32, Arc<AtomicBool>) {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let b = Arc::new(AtomicBool::new(false));
        if let Ok(mut m) = self.flags.lock() {
            m.insert(id, b.clone());
        }
        (id, b)
    }

    /// Asks it to stop. Returns `false` if the job no longer exists.
    pub fn cancel(&self, id: u32) -> bool {
        self.flags
            .lock()
            .ok()
            .and_then(|m| m.get(&id).map(|b| b.store(true, Ordering::SeqCst)))
            .is_some()
    }

    pub fn unregister(&self, id: u32) {
        if let Ok(mut m) = self.flags.lock() {
            m.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_cancel_and_unregister() {
        let j = Jobs::default();
        let (a, flag_b) = j.register();
        let (b, _) = j.register();
        assert_ne!(a, b);
        assert!(j.cancel(a));
        assert!(flag_b.load(Ordering::SeqCst));
        j.unregister(a);
        assert!(!j.cancel(a));
    }
}
