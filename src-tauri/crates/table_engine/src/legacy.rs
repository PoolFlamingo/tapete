//! **Reading what 4.1 wrote.** Stored and exchanged data have English names since 4.1.2; the older
//! names are still read. Members and variants carry `#[serde(alias = "…")]`. The keys that say
//! which variant an object is (its tag, and its content if it has one) cannot have an alias in
//! serde, so the types that need it derive with `#[serde(remote = "Self")]` and
//! [`legacy_tags!`](crate::legacy_tags) renames those keys, of that one object, before reading it.
//! Nothing else in the data is touched.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// The object, with the old tag (the first pair of `keys`) and content keys under their new
/// names. Only data written before has no new tag.
pub fn retag<'de, D: Deserializer<'de>>(d: D, keys: &[(&str, &str)]) -> Result<Value, D::Error> {
    let mut value = Value::deserialize(d)?;
    if let (Value::Object(object), Some((_, tag))) = (&mut value, keys.first()) {
        if !object.contains_key(*tag) {
            for (old, new) in keys {
                if let Some(v) = object.remove(*old) {
                    object.insert((*new).to_string(), v);
                }
            }
        }
    }
    Ok(value)
}

/// `Serialize` and `Deserialize` for an enum derived with `#[serde(remote = "Self")]`: it writes as
/// derived and also reads the old `(old, new)` tag (first) and content keys.
#[macro_export]
macro_rules! legacy_tags {
    ($type:ty, [$(($old:literal, $new:literal)),+ $(,)?]) => {
        impl serde::Serialize for $type {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                <$type>::serialize(self, s)
            }
        }
        impl<'de> serde::Deserialize<'de> for $type {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let value = $crate::legacy::retag(d, &[$(($old, $new)),+])?;
                <$type>::deserialize(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};
    use serde_json::json;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(
        remote = "Self",
        tag = "type",
        content = "value",
        rename_all = "camelCase"
    )]
    enum Sample {
        #[serde(alias = "arriba")]
        Top,
        Note(String),
    }
    crate::legacy_tags!(Sample, [("tipo", "type"), ("valor", "value")]);

    #[test]
    fn writes_new_reads_both() {
        let new = json!({"type": "note", "value": "tipo"});
        let old = json!({"tipo": "note", "valor": "tipo"});
        let expected = Sample::Note("tipo".into());
        assert_eq!(serde_json::to_value(&expected).unwrap(), new);
        // What the person wrote is never touched, whatever it says.
        for v in [new, old] {
            assert_eq!(serde_json::from_value::<Sample>(v).unwrap(), expected);
        }
        let top: Sample = serde_json::from_value(json!({"tipo": "arriba"})).unwrap();
        assert_eq!(top, Sample::Top);
    }
}
