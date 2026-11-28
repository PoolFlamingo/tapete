//! Las búsquedas recientes, en memoria: repetir una (volver a abrir un
//! diálogo con el mismo nombre, la misma carta en varias listas…) no la pide
//! otra vez a Scryfall.
//!
//! Vida corta: lo que trae una búsqueda puede acabar guardado en la caché de
//! cartas con la fecha de ahora (la resolución de listas lo hace), y así sus
//! precios no parecen más nuevos de lo que son. Con tope de cartas según la
//! memoria del equipo, las más antiguas fuera primero.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

use tokio::time::Instant;

use super::models::ScryCard;

/// Lo que ocupa en memoria una carta de Scryfall, más o menos (medido: unos
/// 2,3 KB de texto más la estructura y lo que cuesta cada reserva).
const BYTES_PER_CARD: u64 = 4 * 1024;
/// La parte de la memoria del equipo que pueden ocupar: un 0,25 % (8 GB →
/// ~20 MB, 64 GB → ~160 MB).
const MEMORY_SHARE: u64 = 400;
/// Entre cuántas cartas (también si no se sabe la memoria: lo mínimo).
const MIN_CARDS: usize = 5_000;
const MAX_CARDS: usize = 50_000;

/// Cuántas cartas se recuerdan en este equipo.
pub fn cards_for_memory() -> usize {
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    cards_for(system.total_memory())
}

fn cards_for(memory: u64) -> usize {
    let cards = memory / MEMORY_SHARE / BYTES_PER_CARD;
    usize::try_from(cards)
        .unwrap_or(MAX_CARDS)
        .clamp(MIN_CARDS, MAX_CARDS)
}

pub struct SearchCache {
    entries: Mutex<VecDeque<CacheEntry>>,
    ttl: Duration,
    max_cards: usize,
}

struct CacheEntry {
    key: String,
    at: Instant,
    cards: Vec<ScryCard>,
}

impl SearchCache {
    pub fn new(ttl: Duration, max_cards: usize) -> SearchCache {
        SearchCache {
            entries: Mutex::new(VecDeque::new()),
            ttl,
            max_cards,
        }
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, VecDeque<CacheEntry>> {
        // Si otro hilo se cayó con el candado, lo guardado sigue valiendo.
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Lo guardado para esta búsqueda, si no ha caducado.
    pub fn read(&self, key: &str) -> Option<Vec<ScryCard>> {
        let mut entries = self.entries();
        let now = Instant::now();
        entries.retain(|e| now.duration_since(e.at) < self.ttl);
        entries
            .iter()
            .find(|e| e.key == key)
            .map(|e| e.cards.clone())
    }

    pub fn save(&self, key: String, cards: Vec<ScryCard>) {
        if cards.len() > self.max_cards {
            return;
        }
        let mut entries = self.entries();
        entries.retain(|e| e.key != key);
        let mut total: usize = entries.iter().map(|e| e.cards.len()).sum();
        while total + cards.len() > self.max_cards {
            match entries.pop_front() {
                Some(e) => total -= e.cards.len(),
                None => break,
            }
        }
        entries.push_back(CacheEntry {
            key,
            at: Instant::now(),
            cards,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(n: usize) -> Vec<ScryCard> {
        (0..n)
            .map(|i| ScryCard {
                id: i.to_string(),
                ..ScryCard::default()
            })
            .collect()
    }

    #[test]
    fn cap_depends_on_memory() {
        const GB: u64 = 1024 * 1024 * 1024;
        assert_eq!(cards_for(0), MIN_CARDS);
        assert_eq!(cards_for(8 * GB), 5_242);
        assert_eq!(cards_for(16 * GB), 10_485);
        assert_eq!(cards_for(64 * GB), 41_943);
        assert_eq!(cards_for(1024 * GB), MAX_CARDS);
    }

    #[tokio::test(start_paused = true)]
    async fn expires() {
        let b = SearchCache::new(Duration::from_secs(60), 100);
        b.save("waste".into(), cards(3));
        assert_eq!(b.read("waste").map(|c| c.len()), Some(3));
        assert!(b.read("wastes").is_none());
        tokio::time::advance(Duration::from_secs(61)).await;
        assert!(b.read("waste").is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn over_cap_drops_oldest() {
        let b = SearchCache::new(Duration::from_secs(60), 10);
        b.save("a".into(), cards(4));
        b.save("b".into(), cards(4));
        b.save("c".into(), cards(4));
        assert!(b.read("a").is_none());
        assert!(b.read("b").is_some());
        assert!(b.read("c").is_some());
        // Una que no cabe ni sola no se guarda (ni echa a las demás).
        b.save("d".into(), cards(11));
        assert!(b.read("d").is_none());
        assert!(b.read("c").is_some());
    }
}
