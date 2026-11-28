//! Small, stable table ids.
//!
//! They are numbers and not uuids: they travel in every event and every view, and the
//! game fingerprint (`fingerprint.rs`) depends on them always sorting the same way.

use std::fmt;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

/// A seat at the table (0–9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[ts(export)]
pub struct PlayerId(pub u8);

/// A card in the game. Tokens and copies get a new one when created
/// (`Game::next_id`); it is never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[ts(export)]
pub struct CardId(pub u32);

/// A team (Phase G).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[ts(export)]
pub struct TeamId(pub u8);

/// They are written as a number, but also read from a text containing the number: as a
/// map key (`Game::cards`) inside a tagged enum (`Change::Restore`, network messages),
/// serde keeps the JSON in a buffer and the key arrives as text.
macro_rules! numeric_id {
    ($kind:ident, $n:ty) => {
        impl<'de> Deserialize<'de> for $kind {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct V;
                impl Visitor<'_> for V {
                    type Value = $kind;
                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str("a number")
                    }
                    fn visit_u64<E: de::Error>(self, v: u64) -> Result<$kind, E> {
                        <$n>::try_from(v).map($kind).map_err(E::custom)
                    }
                    fn visit_i64<E: de::Error>(self, v: i64) -> Result<$kind, E> {
                        <$n>::try_from(v).map($kind).map_err(E::custom)
                    }
                    fn visit_str<E: de::Error>(self, v: &str) -> Result<$kind, E> {
                        v.parse::<$n>().map($kind).map_err(E::custom)
                    }
                }
                d.deserialize_any(V)
            }
        }
    };
}

numeric_id!(PlayerId, u8);
numeric_id!(CardId, u32);
numeric_id!(TeamId, u8);

impl fmt::Display for PlayerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "j{}", self.0)
    }
}

impl fmt::Display for CardId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "c{}", self.0)
    }
}

impl fmt::Display for TeamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "e{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "tipo")]
    enum Labeled {
        Con {
            #[serde(rename = "cartas")]
            cards: BTreeMap<CardId, PlayerId>,
        },
    }

    #[test]
    fn from_a_map_key_inside_a_tagged_enum() {
        let e = Labeled::Con {
            cards: BTreeMap::from([(CardId(7), PlayerId(1))]),
        };
        let json = serde_json::to_string(&e).unwrap();
        assert_eq!(json, r#"{"tipo":"Con","cartas":{"7":1}}"#);
        assert_eq!(serde_json::from_str::<Labeled>(&json).unwrap(), e);
        assert!(serde_json::from_str::<PlayerId>("300").is_err());
        assert!(serde_json::from_str::<CardId>("-1").is_err());
    }
}
