//! Ids pequeños y estables de la mesa.
//!
//! Son números y no uuid: viajan en cada evento y en cada vista, y la huella
//! de la partida (`huella.rs`) depende de que se ordenen siempre igual.

use std::fmt;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

/// Un asiento de la mesa (0–9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[ts(export)]
pub struct PlayerId(pub u8);

/// Una carta de la partida. Las fichas y las copias reciben uno nuevo al
/// crearse (`Partida::siguiente_id`); nunca se reutiliza.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[ts(export)]
pub struct CardId(pub u32);

/// Un equipo (Fase G).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[ts(export)]
pub struct TeamId(pub u8);

/// Se escriben como número, pero se leen también de un texto con el número:
/// de clave de un mapa (`Partida::cartas`) dentro de un enum etiquetado
/// (`Cambio::Restaurar`, los mensajes de la red), serde guarda el JSON en un
/// búfer y la clave llega como texto.
macro_rules! numeric_id {
    ($tipo:ident, $n:ty) => {
        impl<'de> Deserialize<'de> for $tipo {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct V;
                impl Visitor<'_> for V {
                    type Value = $tipo;
                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str("un número")
                    }
                    fn visit_u64<E: de::Error>(self, v: u64) -> Result<$tipo, E> {
                        <$n>::try_from(v).map($tipo).map_err(E::custom)
                    }
                    fn visit_i64<E: de::Error>(self, v: i64) -> Result<$tipo, E> {
                        <$n>::try_from(v).map($tipo).map_err(E::custom)
                    }
                    fn visit_str<E: de::Error>(self, v: &str) -> Result<$tipo, E> {
                        v.parse::<$n>().map($tipo).map_err(E::custom)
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
