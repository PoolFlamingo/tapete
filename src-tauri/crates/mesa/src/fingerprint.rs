//! **The game fingerprint**: quickly checking that two copies are equal (network,
//! replay, tests).
//!
//! SHA-256 of the game's JSON, in 16 hexadecimal characters. Everything in the game is
//! `BTreeMap` and `Vec` (never `HashMap`), so the JSON always comes out the same. The
//! `seq` does not count: undoing leaves the game the same as if it had not been done,
//! even though the event counter keeps going up.

use sha2::{Digest, Sha256};

use crate::model::Game;

pub fn fingerprint(p: &Game) -> String {
    let mut without_seq = p.clone();
    without_seq.seq = 0;
    let json = serde_json::to_vec(&without_seq).unwrap_or_default();
    let h = Sha256::digest(&json);
    h.iter().take(8).map(|b| format!("{b:02x}")).collect()
}
