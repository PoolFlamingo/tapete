//! **Trabajos largos** (resolver una lista, exportar un PDF): cada uno tiene
//! un id y una bandera de cancelación. La pantalla los sigue por eventos.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Jobs {
    next: AtomicU32,
    flags: Mutex<HashMap<u32, Arc<AtomicBool>>>,
}

impl Jobs {
    /// Da de alta un trabajo y devuelve su id y su bandera de cancelación.
    pub fn register(&self) -> (u32, Arc<AtomicBool>) {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let b = Arc::new(AtomicBool::new(false));
        if let Ok(mut m) = self.flags.lock() {
            m.insert(id, b.clone());
        }
        (id, b)
    }

    /// Pide que se pare. Devuelve `false` si el trabajo ya no existe.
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
